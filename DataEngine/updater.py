"""
Kur'an-ı Kerim Kök Atlası — Otomatik Güncelleme Modülü
─────────────────────────────────────────────
GitHub Release API üzerinden sürüm kontrolü,
kullanıcı verisi yedekleme ve MSI güncelleme.

Akış:
    1. Uygulama açılışında arka planda GitHub'dan son sürüm kontrol edilir
    2. Güncelleme varsa kullanıcıya toast bildirimi gösterilir
    3. Kullanıcı "Güncelle" derse:
        a) %APPDATA%/KuranKokAtlasi/backups/ altına ZIP yedek alınır
        b) MSI temp'e indirilir
        c) SHA-256 doğrulanır, msiexec doğrudan başlatılır
        d) Uygulama kapanır, MSI yeni sürümü kurar
"""

import os
import re
import sys
import json
import hashlib
import shutil
import zipfile
import datetime
import subprocess
import tempfile
import urllib.request

GITHUB_REPO = "hzkucuk/KuranKokAtlasi"
_LEGACY_REPO = "hzkucuk/SemantikGalaksi"   # depo yeniden adlandirildi; GitHub eski adi yonlendirir
GITHUB_API_URL = f"https://api.github.com/repos/{GITHUB_REPO}/releases/latest"
# Indirme yalniz bu depodaki surum eklerinden yapilir.
_DOWNLOAD_PREFIXES = tuple(f"https://github.com/{r}/releases/download/"
                           for r in (GITHUB_REPO, _LEGACY_REPO))
_MSI_NAME_RE = re.compile(r'^KuranKokAtlasi-\d+\.\d+\.\d+-(server|client)-win64\.msi$')
CHECKSUMS_ASSET = 'SHA256SUMS.txt'
_MAX_MSI_BYTES = 500 * 1024 * 1024


def _get_app_dir():
    """Uygulama kök dizini (kurulum dizini)"""
    if getattr(sys, 'frozen', False):
        return os.path.dirname(os.path.abspath(sys.executable))
    return os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def _get_user_data_dir():
    """Kullanıcı veri dizini: frozen modda %APPDATA%/KuranKokAtlasi,
    geliştirme modunda proje kökü."""
    if getattr(sys, 'frozen', False):
        import app_paths
        return app_paths.appdata_dir()
    return os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def _get_backup_dir():
    """Yedekleme dizini: %APPDATA%/KuranKokAtlasi/backups
    (MSI kaldırılsa bile yedekler korunur)"""
    d = os.path.join(_get_user_data_dir(), 'backups')
    os.makedirs(d, exist_ok=True)
    return d


def get_current_version():
    """VERSION dosyasından mevcut sürümü oku"""
    vf = os.path.join(_get_app_dir(), 'VERSION')
    if os.path.exists(vf):
        with open(vf, encoding='utf-8') as f:
            return f.read().strip()
    return "0.0.0"


def _parse_version(v):
    """Sürüm string'ini tuple'a çevir: '0.34.4' → (0, 34, 4)"""
    try:
        return tuple(int(x) for x in v.split('.'))
    except Exception:
        return (0, 0, 0)


def _fetch(url, timeout=30):
    req = urllib.request.Request(url, headers={'User-Agent': 'KuranKokAtlasi-Updater'})
    return urllib.request.urlopen(req, timeout=timeout)


def _parse_checksums(text):
    """'<sha256>  <dosya adi>' satirlarini sozluge cevirir."""
    sums = {}
    for line in text.splitlines():
        parts = line.strip().split()
        if len(parts) == 2 and re.fullmatch(r'[0-9a-fA-F]{64}', parts[0]):
            sums[parts[1].lstrip('*')] = parts[0].lower()
    return sums


def check_for_update(mode='server'):
    """GitHub'dan en son release'i kontrol et.

    mode: 'server' ya da 'client' — kurulu paketle ayni turdeki MSI secilir.

    Returns:
        dict: 'available' True/False, surum bilgileri, MSI adresi ve SHA-256 ozeti.
        Ozet dosyasi (SHA256SUMS.txt) yoksa guncelleme sunulmaz.
    """
    mode = 'client' if mode == 'client' else 'server'
    try:
        req = urllib.request.Request(GITHUB_API_URL, headers={
            'User-Agent': 'KuranKokAtlasi-Updater',
            'Accept': 'application/vnd.github.v3+json'
        })
        with urllib.request.urlopen(req, timeout=10) as resp:
            release = json.loads(resp.read().decode())

        latest = release.get('tag_name', '').lstrip('v')
        current = get_current_version()
        if _parse_version(latest) <= _parse_version(current):
            return {'available': False, 'current': current, 'latest': latest}

        assets = release.get('assets', [])
        msi = next((a for a in assets
                    if _MSI_NAME_RE.match(a.get('name', ''))
                    and f'-{mode}-' in a.get('name', '').lower()), None)
        sums_asset = next((a for a in assets if a.get('name') == CHECKSUMS_ASSET), None)
        if not msi or not sums_asset:
            return {'available': False, 'current': current, 'latest': latest,
                    'error': 'Surumde uygun MSI ya da SHA256SUMS.txt yok'}
        for a in (msi, sums_asset):
            if not a.get('browser_download_url', '').startswith(_DOWNLOAD_PREFIXES):
                return {'available': False, 'current': current, 'latest': latest,
                        'error': 'Beklenmeyen indirme adresi'}
        with _fetch(sums_asset['browser_download_url']) as resp:
            sums = _parse_checksums(resp.read(64 * 1024).decode('utf-8', 'replace'))
        sha256 = sums.get(msi['name'])
        if not sha256:
            return {'available': False, 'current': current, 'latest': latest,
                    'error': 'MSI icin SHA-256 ozeti bulunamadi'}
        return {
            'available': True,
            'current': current,
            'latest': latest,
            'msi_url': msi['browser_download_url'],
            'msi_name': msi['name'],
            'msi_size': msi.get('size', 0),
            'sha256': sha256,
        }
    except Exception as e:
        return {'available': False, 'error': str(e)}


def _zip_sqlite_snapshot(zf, db_path, arcname):
    """WAL modundaki veritabanini sqlite yedek API'siyle tutarli bir kopyaya
    alip ZIP'e yazar. Dosyayi dogrudan kopyalamak -wal icindeki son
    degisiklikleri kaybeder."""
    import sqlite3
    tmp_dir = tempfile.mkdtemp(prefix='sgx_bak_')
    snap = os.path.join(tmp_dir, 'quran.db')
    try:
        src = sqlite3.connect(db_path, timeout=10)
        try:
            dst = sqlite3.connect(snap)
            try:
                src.backup(dst)
            finally:
                dst.close()
        finally:
            src.close()
        zf.write(snap, arcname)
    finally:
        shutil.rmtree(tmp_dir, ignore_errors=True)


def create_backup():
    """Kullanıcı verilerini ZIP olarak yedekle.

    Yedeklenen öğeler:
        - webview_data/  (API keys, localStorage, auth)  [%APPDATA%]
        - notes/         (kullanıcı notları)              [%APPDATA%]
        - datasets/      (kullanıcı düzenlenmiş JSON'lar) [%APPDATA%]
        - config.json    (yapılandırma)                   [%APPDATA%]
        - VERSION        (referans)                       [kurulum dizini]

    En fazla 5 yedek tutulur, eskiler silinir.
    Returns: ZIP dosya yolu
    """
    app_dir = _get_app_dir()
    user_data_dir = _get_user_data_dir()
    backup_dir = _get_backup_dir()
    ts = datetime.datetime.now().strftime('%Y%m%d_%H%M%S')
    ver = get_current_version()
    zip_path = os.path.join(backup_dir, f'SGX_v{ver}_{ts}.zip')

    # Kullanıcı verileri %APPDATA%/KuranKokAtlasi altında
    user_items = ['webview_data', 'notes', 'config.json', 'datasets', 'locales', 'quran.db']
    # VERSION uygulama kök dizininde kalır
    app_items = ['VERSION']

    with zipfile.ZipFile(zip_path, 'w', zipfile.ZIP_DEFLATED) as zf:
        # Kullanıcı verileri (%APPDATA%)
        for item in user_items:
            fp = os.path.join(user_data_dir, item)
            if item == 'quran.db' and os.path.isfile(fp):
                _zip_sqlite_snapshot(zf, fp, item)
            elif os.path.isfile(fp):
                zf.write(fp, item)
            elif os.path.isdir(fp):
                for root, _, files in os.walk(fp):
                    for f in files:
                        full = os.path.join(root, f)
                        zf.write(full, os.path.relpath(full, user_data_dir))
        # Uygulama dosyaları (kurulum dizini)
        for item in app_items:
            fp = os.path.join(app_dir, item)
            if os.path.isfile(fp):
                zf.write(fp, item)

    # Eski yedekleri temizle (en fazla 5)
    backups = sorted(
        [f for f in os.listdir(backup_dir) if f.endswith('.zip')]
    )
    while len(backups) > 5:
        try:
            os.remove(os.path.join(backup_dir, backups.pop(0)))
        except Exception:
            break

    return zip_path


def download_and_install(info):
    """check_for_update() sonucundaki MSI'i indirir, dogrular ve kurar.

    1. Kullanici verisi ZIP olarak yedeklenir
    2. MSI gecici klasore indirilir
    3. SHA-256 ozeti surumdeki SHA256SUMS.txt ile karsilastirilir; uymazsa silinir
    4. Batch script ile yukleyici baslatilir

    Yalniz bu modulun kendi urettigi bilgiyle cagrilir; adres ve ad yeniden denetlenir.
    Returns: dict (backup yolu, msi yolu)
    Raises: Exception indirme, dogrulama veya yedekleme hatalarinda
    """
    msi_url = info.get('msi_url', '')
    msi_name = info.get('msi_name', '')
    expected = (info.get('sha256') or '').lower()
    if not msi_url.startswith(_DOWNLOAD_PREFIXES) or not _MSI_NAME_RE.match(msi_name):
        raise ValueError('Gecersiz guncelleme kaynagi')
    if not re.fullmatch(r'[0-9a-f]{64}', expected):
        raise ValueError('Gecersiz SHA-256 ozeti')

    # 1. Yedek al
    backup_path = create_backup()

    # 2. MSI indir (ayri bir gecici klasore)
    tmp = tempfile.mkdtemp(prefix='sgx_update_')
    msi_path = os.path.join(tmp, msi_name)
    digest = hashlib.sha256()
    total = 0
    with _fetch(msi_url, timeout=120) as resp, open(msi_path, 'wb') as out:
        while True:
            chunk = resp.read(1024 * 1024)
            if not chunk:
                break
            total += len(chunk)
            if total > _MAX_MSI_BYTES:
                raise ValueError('MSI beklenenden buyuk')
            digest.update(chunk)
            out.write(chunk)

    # 3. Dogrula
    if digest.hexdigest() != expected:
        shutil.rmtree(tmp, ignore_errors=True)
        raise ValueError('MSI SHA-256 ozeti uyusmuyor, kurulum iptal edildi')

    # 4. Yukleyiciyi dogrudan baslat (ara .bat yok: cmd, Turkce karakterli
    #    profil yollarini OEM kod sayfasinda bozuyordu). Uygulama hemen
    #    kapanir; msiexec dosyalar serbest kalinca kurulumu surdurur.
    flags = getattr(subprocess, 'DETACHED_PROCESS', 0) | getattr(subprocess, 'CREATE_NEW_PROCESS_GROUP', 0)
    subprocess.Popen(['msiexec', '/i', msi_path, '/passive', '/norestart'],
                     creationflags=flags, close_fds=True)

    return {'backup': backup_path, 'msi': msi_path}
