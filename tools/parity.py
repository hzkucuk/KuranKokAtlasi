"""v1 (Python) ve v2 (Rust) sunucularini ayni verilerle acar, ayni istekleri gonderir,
durum kodlarini ve JSON govdelerini (anahtar sirasi dahil) karsilastirir.

    cargo build -p kka-server && python3 tools/parity.py [--only desen]

Her iki sunucu da gecici klasorde, DataEngine/quran.db'nin kopyasiyla calisir.
"""
import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import types
import urllib.error
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'DataEngine'))
sys.modules.setdefault('webview', types.ModuleType('webview'))

PASSWORDS = {'admin': 'yonetici-parola-1', 'editor1': 'editor-parola-1', 'viewer1': 'izleyici-parola-1'}


def free_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def prepare(base, app):
    for name in ('datasets', 'notes', 'webview_data', 'Frontend/locales', 'logs'):
        os.makedirs(os.path.join(base, name), exist_ok=True)
    shutil.copy(os.path.join(ROOT, 'DataEngine', 'quran.db'), os.path.join(base, 'quran.db'))
    users = []
    for name, pw in PASSWORDS.items():
        salt, h = app._hash_pw(pw)
        users.append({'username': name, 'password': h, 'salt': salt,
                      'role': name.rstrip('1') if name != 'admin' else 'admin'})
    with open(os.path.join(base, 'webview_data', 'users.json'), 'w', encoding='utf-8') as f:
        json.dump(users, f, ensure_ascii=False, indent=2)


def start_python(base):
    import desktop_app as app
    import db as quran_db
    import db_schema
    dbp = os.path.join(base, 'quran.db')
    app.DATASETS_DIR = os.path.join(base, 'datasets')
    app.NOTES_DIR = os.path.join(base, 'notes')
    app.USERS_FILE = os.path.join(base, 'webview_data', 'users.json')
    app.KEYS_FILE = os.path.join(base, 'webview_data', '.api_keys')
    db_schema.DB_PATH = dbp
    quran_db.DB_PATH = dbp
    db_schema.get_connection.__defaults__ = (dbp,)
    quran_db._local = threading.local()
    quran_db._schema_ready = False
    app._HAS_DB = True
    if getattr(app, '_sync_mod', None) is not None:
        app._sync_mod.DB_PATH = dbp
    httpd = app._ThreadingServer(('127.0.0.1', 0), app.ProjeHandler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    return f'http://127.0.0.1:{httpd.server_address[1]}', httpd


def start_rust(base):
    exe = os.path.join(ROOT, 'target', 'debug', 'kka-server' + ('.exe' if os.name == 'nt' else ''))
    port = free_port()
    proc = subprocess.Popen([exe, '--data-dir', base, '--web-root', os.path.join(ROOT, 'Frontend'),
                             '--port', str(port)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    url = f'http://127.0.0.1:{port}'
    for _ in range(100):
        try:
            urllib.request.urlopen(url + '/api/info', timeout=1)
            return url, proc
        except Exception:
            time.sleep(0.1)
    proc.kill()
    raise SystemExit('Rust sunucusu acilmadi')


def call(base, method, path, data=None, token=None):
    headers = {'Content-Type': 'application/json'}
    if token:
        headers['Authorization'] = f'Bearer {token}'
    body = json.dumps(data, ensure_ascii=False).encode() if data is not None else None
    req = urllib.request.Request(base + path, data=body, method=method, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            code, raw = r.status, r.read()
    except urllib.error.HTTPError as e:
        code, raw = e.code, e.read()
    try:
        return code, json.loads(raw, object_pairs_hook=list)
    except ValueError:
        return code, None  # HTML ya da ham bayt: yalniz durum kodu karsilastirilir


# (yontem, yol, govde, kullanici). Kullanici None = oturumsuz.
CASES = [
    ('GET', '/api/db/data', None, None),
    ('GET', '/api/db/roots-dict', None, None),
    ('GET', '/api/db/locales', None, None),
    ('GET', '/api/db/locale/TR-tr', None, None),
    ('GET', '/api/db/locale/EN-en', None, None),
    ('GET', '/api/db/locale/XX-xx', None, None),
    ('GET', '/api/db/root-translations/en', None, None),
    ('GET', '/api/db/root-translations/zz', None, None),
    ('GET', '/api/auth/me', None, None),
    ('GET', '/api/auth/me', None, 'editor1'),
    ('GET', '/api/auth/users', None, 'editor1'),
    ('GET', '/api/auth/users', None, 'admin'),
    ('GET', '/api/db/stats', None, None),
    ('GET', '/api/db/stats', None, 'viewer1'),
    ('GET', '/api/db/audit', None, 'viewer1'),
    ('GET', '/api/db/integrity', None, 'editor1'),
    ('GET', '/api/db/integrity', None, 'admin'),
    ('GET', '/api/db/changelog', None, 'editor1'),
    ('GET', '/api/db/changelog?page=1&limit=20', None, 'admin'),
    ('GET', '/api/db/verses', None, 'viewer1'),
    ('GET', '/api/db/verses?page=3&limit=25&sort_by=meal&sort_dir=desc', None, 'viewer1'),
    ('GET', '/api/db/verses?search=rahm&limit=10', None, 'viewer1'),
    ('GET', '/api/db/verses?page=x', None, 'viewer1'),
    ('GET', '/api/db/roots-list?limit=30&sort_by=meaning_tr', None, 'viewer1'),
    ('GET', '/api/db/roots-list?search=%D9%83%D8%AA%D8%A8', None, 'viewer1'),
    ('GET', '/api/db/translations?lang=en&limit=15&page=2', None, 'viewer1'),
    ('GET', '/api/db/translations', None, 'viewer1'),
    ('GET', '/api/db/root/%D9%83%D8%AA%D8%A8', None, 'viewer1'),
    ('GET', '/api/db/root/yok', None, 'viewer1'),
    ('POST', '/api/auth/login', {'username': 'admin', 'password': 'yanlis'}, None),
    ('POST', '/api/auth/login', None, None),
    ('POST', '/api/auth/users', {'username': 'yeni', 'password': 'kisa'}, 'admin'),
    ('POST', '/api/auth/users', {'username': 'a/b', 'password': 'uzun-parola-1'}, 'admin'),
    ('POST', '/api/auth/users', {'username': 'yeni', 'password': 'uzun-parola-1', 'role': 'tanri'}, 'admin'),
    ('POST', '/api/auth/users', {'username': 'YENI', 'password': 'uzun-parola-1'}, 'admin'),
    ('PUT', '/api/auth/user/yeni', {'role': 'editor'}, 'admin'),
    ('GET', '/api/auth/users', None, 'admin'),
    ('DELETE', '/api/auth/user/admin', None, 'admin'),
    ('DELETE', '/api/auth/user/yeni', None, 'admin'),
    ('POST', '/api/auth/change-password', {'oldPassword': 'x', 'newPassword': 'yeni-parola-99'}, 'viewer1'),
    ('POST', '/api/auth/change-password', {'oldPassword': 'izleyici-parola-1', 'newPassword': 'admin123'}, 'viewer1'),
    # notlar
    ('GET', '/api/notes', None, 'editor1'),
    ('POST', '/api/notes', None, 'editor1'),
    ('POST', '/api/notes', [{'id': 'n1', 'title': 'Kök', 'updated': 1}, {'id': 'n2', 'title': 'b'}], 'editor1'),
    ('GET', '/api/notes', None, 'editor1'),
    ('DELETE', '/api/note/n1', None, 'editor1'),
    ('GET', '/api/notes', None, 'editor1'),
    ('GET', '/api/notes', None, 'viewer1'),
    # veri setleri
    ('GET', '/api/datasets', None, 'viewer1'),
    ('POST', '/api/dataset/deneme.json', {'nodes': [{'id': '1:1'}]}, 'viewer1'),
    ('POST', '/api/dataset/deneme.json', {'nodes': [{'id': '1:1'}]}, 'editor1'),
    ('POST', '/api/dataset/deneme.json', {'nodes': [{'id': '1:1'}, {'id': '1:2'}], 'x': 1}, 'editor1'),
    ('POST', '/api/dataset/k%C3%B6k%20listesi.json', {'nodes': []}, 'editor1'),
    ('POST', '/api/dataset/..%2Fusers.json', {'nodes': []}, 'editor1'),
    ('POST', '/api/dataset/x.txt', {'nodes': []}, 'editor1'),
    ('GET', '/api/dataset/deneme.json', None, 'viewer1'),
    ('GET', '/api/dataset/yok.json', None, 'viewer1'),
    ('GET', '/api/datasets', None, 'viewer1'),
    ('POST', '/api/dataset-rename', {'oldName': 'deneme.json', 'newName': 'yeni'}, 'viewer1'),
    ('POST', '/api/dataset-rename', {'oldName': 'deneme.json', 'newName': 'yeni'}, 'editor1'),
    ('POST', '/api/dataset-rename', {'oldName': 'deneme.json', 'newName': 'yeni'}, 'editor1'),
    ('POST', '/api/dataset-duplicate', {'sourceName': 'yeni.json', 'newName': 'kopya.json'}, 'editor1'),
    ('POST', '/api/dataset-duplicate', {'sourceName': 'yeni.json', 'newName': 'kopya.json'}, 'editor1'),
    ('GET', '/api/download/kopya.json', None, 'viewer1'),
    ('GET', '/api/download/kopya.json', None, None),
    ('DELETE', '/api/dataset/kopya.json', None, 'viewer1'),
    ('DELETE', '/api/dataset/kopya.json', None, 'editor1'),
    ('DELETE', '/api/dataset/hic-yok.json', None, 'editor1'),
    ('GET', '/api/datasets', None, 'viewer1'),
    ('GET', '/api/locales', None, 'viewer1'),
    ('GET', '/api/locale/yok.json', None, 'viewer1'),
    # DB duzenleyici
    ('PUT', '/api/db/verse/1:1', {'meal': 'yeni meal'}, 'viewer1'),
    ('PUT', '/api/db/verse/1:1', None, 'editor1'),
    ('PUT', '/api/db/verse/1:1', {'meal': 'yeni meal', 'dipnot': ''}, 'editor1'),
    ('PUT', '/api/db/verse/999:1', {'meal': 'x'}, 'editor1'),
    ('GET', '/api/db/verses?search=yeni%20meal', None, 'viewer1'),
    ('POST', '/api/db/root', {'root': 'زءز', 'meaning_tr': 'deneme'}, 'editor1'),
    ('POST', '/api/db/root', {'meaning_tr': 'x'}, 'admin'),
    ('POST', '/api/db/root', {'root': 'زءز', 'meaning_tr': 'deneme'}, 'admin'),
    ('POST', '/api/db/root', {'root': 'زءز', 'meaning_tr': 'deneme'}, 'admin'),
    ('PUT', '/api/db/root/%D8%B2%D8%A1%D8%B2', {'meaning_tr': 'degisti'}, 'admin'),
    ('PUT', '/api/db/root/%D8%B2%D8%A1%D8%B2', {'x': 1}, 'admin'),
    ('PUT', '/api/db/root/yok', {'meaning_tr': 'x'}, 'admin'),
    ('GET', '/api/db/root/%D8%B2%D8%A1%D8%B2', None, 'viewer1'),
    ('PUT', '/api/db/verse/1:1/roots', {'roots': ['زءز', '', 'yok']}, 'admin'),
    ('PUT', '/api/db/verse/1:1/roots', {'x': 1}, 'admin'),
    ('PUT', '/api/db/verse/1:1/roots', {'roots': ['زءز']}, 'editor1'),
    ('PUT', '/api/db/verse/1:1/roots', {'roots': ['زءز']}, 'admin'),
    ('DELETE', '/api/db/root/%D8%B2%D8%A1%D8%B2', None, 'admin'),
    ('GET', '/api/db/verses?search=yeni%20meal', None, 'viewer1'),
    ('GET', '/api/db/stats', None, 'viewer1'),
    ('GET', '/api/db/changelog?limit=30', None, 'admin'),
    ('GET', '/api/db/changelog?table=verses&search=meal', None, 'admin'),
    ('GET', '/api/db/audit', None, 'viewer1'),
    # sistem
    ('GET', '/api/online-users', None, 'viewer1'),
    ('GET', '/api/logs', None, 'editor1'),
    # sync (ag gerektirmeyenler)
    ('GET', '/api/sync/status', None, 'editor1'),
    ('GET', '/api/sync/status', None, 'admin'),
    ('GET', '/api/sync/backups', None, 'viewer1'),
    ('GET', '/api/sync/backups', None, 'admin'),
    ('GET', '/api/sync/parser-status', None, 'editor1'),
    ('GET', '/api/sync/parser-status', None, 'admin'),
    ('POST', '/api/sync/notify', None, 'editor1'),
    ('POST', '/api/sync/notify', None, 'admin'),
    ('POST', '/api/sync/notify', {'message': 'Merhaba', 'total_fixes': 3}, 'admin'),
    ('POST', '/api/sync/scan', {'sure_no': 1}, 'editor1'),
    ('POST', '/api/sync/scan', {'sure_no': 1}, 'admin'),  # gercek site (ag gerekir)
    ('POST', '/api/sync/scan', None, 'admin'),
    ('POST', '/api/sync/scan', {}, 'admin'),
    ('POST', '/api/sync/scan', {'x': 1}, 'admin'),
    ('POST', '/api/sync/scan', {'sure_no': 0}, 'admin'),
    ('POST', '/api/sync/scan', {'sure_no': 115}, 'admin'),
    ('POST', '/api/sync/scan', {'sure_no': 'abc'}, 'admin'),
    ('POST', '/api/sync/scan', {'sure_no': None}, 'admin'),
    ('POST', '/api/sync/fix', None, 'admin'),
    ('POST', '/api/sync/fix', {'sure_no': -3}, 'admin'),
    ('POST', '/api/sync/fix', {'sure_no': 'x'}, 'admin'),
    ('POST', '/api/sync/ai-key', {'api_key': 'x'}, 'viewer1'),
    ('POST', '/api/sync/ai-key', None, 'admin'),
    ('POST', '/api/sync/ai-key', {'api_key': ''}, 'admin'),
    ('POST', '/api/sync/ai-key-test', {'api_key': 'x'}, 'editor1'),
    ('POST', '/api/sync/ai-key-test', None, 'admin'),
    ('POST', '/api/sync/ai-key-test', {'model': 'm'}, 'admin'),
    ('GET', '/api/info', None, None),
]

# Zamana/makineye bagli alanlar: yalniz varligi karsilastirilir.
IGNORE = {'timestamp', 'modifiedAt', 'modified', 'date', 'connected_at', 'logDir', 'changed_at', 'port', 'wsPort', 'url', 'db_path', 'db_size', 'size'}


def diff(a, b, path='$'):
    if type(a) is not type(b):
        return f'{path}: tur {type(a).__name__} != {type(b).__name__}'
    if isinstance(a, list):
        if len(a) == len(b) and a and all(isinstance(x, tuple) and len(x) == 2 and isinstance(x[0], str) for x in a + b):
            for (ka, va), (kb, vb) in zip(a, b):
                if ka != kb:
                    return f'{path}: anahtar {ka!r} != {kb!r}'
                if ka in IGNORE:
                    continue
                d = diff(va, vb, f'{path}.{ka}')
                if d:
                    return d
            return None
        if len(a) != len(b):
            return f'{path}: uzunluk {len(a)} != {len(b)}'
        for i, (x, y) in enumerate(zip(a, b)):
            d = diff(x, y, f'{path}[{i}]')
            if d:
                return d
        return None
    if isinstance(a, tuple):
        return diff(list(a), list(b), path)
    if a != b:
        return f'{path}: {str(a)[:80]!r} != {str(b)[:80]!r}'
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--only', default='')
    args = ap.parse_args()
    tmp = tempfile.mkdtemp(prefix='kka-parity-')
    import desktop_app
    pa, ra = os.path.join(tmp, 'py'), os.path.join(tmp, 'rs')
    prepare(pa, desktop_app)
    os.makedirs(ra)
    for item in os.listdir(pa):
        src = os.path.join(pa, item)
        (shutil.copytree if os.path.isdir(src) else shutil.copy)(src, os.path.join(ra, item))
    py_url, httpd = start_python(pa)
    rs_url, proc = start_rust(ra)
    fails = 0
    try:
        tokens = {}
        for side, url in (('py', py_url), ('rs', rs_url)):
            for user, pw in PASSWORDS.items():
                code, body = call(url, 'POST', '/api/auth/login', {'username': user, 'password': pw})
                assert code == 200, (side, user, body)
                tokens[side, user] = dict(body)['token']
        for method, path, data, user in CASES:
            if args.only and args.only not in path:
                continue
            res = []
            for side, url in (('py', py_url), ('rs', rs_url)):
                tok = tokens.get((side, user)) if user else None
                res.append(call(url, method, path, data, tok))
            (pc, pb), (rc, rb) = res
            d = f'durum {pc} != {rc}' if pc != rc else diff(pb, rb)
            label = f'{method} {path} [{user or "-"}]'
            if d:
                fails += 1
                print(f'FARK  {label}: {d}')
            else:
                print(f'ayni  {label}')
    finally:
        proc.kill()
        httpd.shutdown()
        shutil.rmtree(tmp, ignore_errors=True)
    print(f'\n{len(CASES)} durum, {fails} fark')
    sys.exit(1 if fails else 0)


if __name__ == '__main__':
    main()
