import webview
import threading
import os
import sys
import http.server
import socketserver
import time
import json
import base64
import urllib.parse
import socket
import gzip
import hashlib
import re
import unicodedata
import hmac
import secrets
import struct
import datetime
import shutil

try:
    import updater
except ImportError:
    updater = None

try:
    from logger import log_system, log_auth, log_crud, read_logs, LOG_DIR
except ImportError:
    # Fallback: logger yoksa sessiz kal
    class _NullLog:
        def info(self, *a, **kw): pass
        def warning(self, *a, **kw): pass
        def error(self, *a, **kw): pass
        def debug(self, *a, **kw): pass
        def critical(self, *a, **kw): pass
    log_system = log_auth = log_crud = _NullLog()
    read_logs = lambda **kw: []
    LOG_DIR = ''

try:
    import db as quran_db
    _HAS_DB = True
except ImportError:
    quran_db = None
    _HAS_DB = False

try:
    import sync_check as _sync_mod
    _HAS_SYNC = True
except ImportError:
    _sync_mod = None
    _HAS_SYNC = False

try:
    from ai_parser import AIParser, get_parser_status as _ai_parser_status
    _HAS_AI_PARSER = True
except ImportError:
    _HAS_AI_PARSER = False
    _ai_parser_status = None

# --- AYARLAR ---
def _get_base_dir():
    """PyInstaller veya cx_Freeze ile paketlenmiş ya da normal çalışmaya göre kök dizini belirler."""
    if getattr(sys, 'frozen', False):
        if hasattr(sys, '_MEIPASS'):
            # PyInstaller: bundle edilen dosyalar _MEIPASS altında
            return sys._MEIPASS
        # cx_Freeze: dosyalar EXE'nin yanında
        return os.path.dirname(os.path.abspath(sys.executable))
    # Geliştirme modu: DataEngine klasörünün üst dizini (proje kökü)
    return os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def _get_user_data_dir():
    """Kullanıcı verilerinin (notes, datasets, keys, config) saklanacağı yazılabilir dizin.
    Frozen modda %APPDATA%/KuranKokAtlasi kullanılır — MSI kaldırılsa bile veriler korunur."""
    if getattr(sys, 'frozen', False):
        import app_paths
        return app_paths.appdata_dir()
    return os.path.dirname(os.path.abspath(__file__))


BASE_DIR = _get_base_dir()
USER_DATA_DIR = _get_user_data_dir()

CURRENT_DIR = os.path.dirname(os.path.abspath(__file__)) if not getattr(sys, 'frozen', False) else USER_DATA_DIR
ROOT_DIR = os.path.join(BASE_DIR, 'Frontend')
WEBVIEW_DATA_DIR = os.path.join(USER_DATA_DIR, 'webview_data')
KEYS_FILE = os.path.join(USER_DATA_DIR, 'webview_data', '.api_keys')
DATASETS_DIR = os.path.join(USER_DATA_DIR, 'datasets')
NOTES_DIR = os.path.join(USER_DATA_DIR, 'notes')
CONFIG_FILE = os.path.join(USER_DATA_DIR, 'config.json')


def _migrate_old_data():
    """Eski kurulum dizinindeki (ör. C:\\SemantikGalaksi) kullanıcı verilerini
    kullanıcı veri klasörüne taşır. Sadece frozen modda ve
    hedefte dosya yoksa kopyalar — mevcut veriyi ezmez."""
    if not getattr(sys, 'frozen', False):
        return
    import shutil
    old_base = os.path.dirname(os.path.abspath(sys.executable))
    if os.path.normcase(old_base) == os.path.normcase(USER_DATA_DIR):
        return
    migrations = [
        (os.path.join(old_base, 'notes'), NOTES_DIR),
        (os.path.join(old_base, 'webview_data'), WEBVIEW_DATA_DIR),
        (os.path.join(old_base, 'Frontend', 'datasets'), DATASETS_DIR),
        (os.path.join(old_base, 'config.json'), CONFIG_FILE),
        (os.path.join(old_base, 'quran.db'), os.path.join(USER_DATA_DIR, 'quran.db')),
    ]
    for src, dst in migrations:
        if not os.path.exists(src):
            continue
        if os.path.isdir(src):
            os.makedirs(dst, exist_ok=True)
            for fname in os.listdir(src):
                s = os.path.join(src, fname)
                d = os.path.join(dst, fname)
                if os.path.isfile(s) and not os.path.exists(d):
                    shutil.copy2(s, d)
        elif os.path.isfile(src) and not os.path.exists(dst):
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copy2(src, dst)


_migrate_old_data()


def _load_config():
    """config.json > env var > CLI arg > otomatik port bulma"""
    cfg = {
        # Varsayilan yalniz bu bilgisayar. Yerel agdaki terminallere acmak icin
        # config.json'da "host": "0.0.0.0" yazilir.
        'port': 8080, 'host': '127.0.0.1', 'auto_port': True,
        'mode': 'server',
        'server_ip': '127.0.0.1', 'server_port': 8080, 'server_ws_port': 8081
    }
    if os.path.exists(CONFIG_FILE):
        try:
            with open(CONFIG_FILE, 'r', encoding='utf-8') as f:
                cfg.update(json.load(f))
        except Exception:
            pass
    env_port = os.environ.get('SGX_PORT')
    if env_port:
        try:
            cfg['port'] = int(env_port)
        except ValueError:
            pass
    env_host = os.environ.get('SGX_HOST')
    if env_host:
        cfg['host'] = env_host
    args = sys.argv[1:]
    for i, a in enumerate(args):
        if a == '--port' and i + 1 < len(args):
            try:
                cfg['port'] = int(args[i + 1])
            except ValueError:
                pass
        elif a == '--host' and i + 1 < len(args):
            cfg['host'] = args[i + 1]
        elif a == '--mode' and i + 1 < len(args):
            cfg['mode'] = args[i + 1]
    return cfg


def _find_free_port(host, start_port, max_tries=20):
    """Belirtilen porttan başlayarak boş port arar"""
    for offset in range(max_tries):
        port = start_port + offset
        try:
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                s.bind((host, port))
                return port
        except OSError:
            continue
    return start_port


_config = _load_config()
PORT = _config['port']
HOST = _config['host']
AUTO_PORT = _config.get('auto_port', True)
WS_PORT = _config.get('ws_port', PORT + 1)
RUN_MODE = _config.get('mode', 'server')
SERVER_IP = _config.get('server_ip', '127.0.0.1')
SERVER_PORT = _config.get('server_port', 8080)
SERVER_WS_PORT = _config.get('server_ws_port', 8081)

log_system.info('Yapilandirma yuklendi', mode=RUN_MODE, port=PORT, host=HOST, ws_port=WS_PORT)


def _ensure_dir():
    os.makedirs(os.path.dirname(KEYS_FILE), exist_ok=True)


def _mask_key(key):
    """API key'i loglar ve hata mesajlari icin maskeler."""
    if not key or len(key) < 12:
        return '****'
    return key[:4] + '****' + key[-4:]


def _load_keys():
    _ensure_dir()
    if not os.path.exists(KEYS_FILE):
        return []
    try:
        with open(KEYS_FILE, 'r', encoding='utf-8') as f:
            return json.loads(base64.b64decode(f.read()).decode('utf-8'))
    except Exception:
        return []


def _save_keys(keys):
    _ensure_dir()
    # Dosyayi yalniz sahibi okuyabilsin (Windows'ta kullanici profili zaten kisisel).
    fd = os.open(KEYS_FILE, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, 'w', encoding='utf-8') as f:
        f.write(base64.b64encode(json.dumps(keys).encode('utf-8')).decode('utf-8'))
    try:
        os.chmod(KEYS_FILE, 0o600)
    except OSError:
        pass


def _load_env_api_key():
    """DataEngine/.env dosyasindan API_KEY degerini okur."""
    env_path = os.path.join(CURRENT_DIR, '.env')
    if not os.path.exists(env_path):
        return None
    try:
        with open(env_path, 'r', encoding='utf-8') as f:
            for line in f:
                line = line.strip()
                if line.startswith('API_KEY=') and not line.startswith('#'):
                    return line.split('=', 1)[1].strip()
    except Exception:
        pass
    return None


def _sync_env_key_to_stores(window):
    """Eger .env'de API_KEY varsa hem .api_keys dosyasina hem JS KeyManager'a ekler."""
    env_key = _load_env_api_key()
    if not env_key:
        return
    keys = _load_keys()
    if not any(k['key'] == env_key for k in keys):
        keys.append({'key': env_key, 'status': 'pending'})
        _save_keys(keys)
    try:
        safe_key_json = json.dumps(env_key)
        window.evaluate_js(
            f"if(typeof KeyManager!=='undefined')KeyManager.addKey({safe_key_json});"
        )
    except Exception:
        pass


_pending_update = {}
_pending_update_lock = threading.Lock()


def _set_pending_update(info):
    with _pending_update_lock:
        _pending_update.clear()
        if info and info.get('available') and info.get('sha256'):
            _pending_update.update(info)


def _get_pending_update():
    with _pending_update_lock:
        return dict(_pending_update) if _pending_update else None


class ApiKeyBridge:
    """pywebview JS-Python koprusu. Anahtar okuyan/yazan yontem yoktur:
    istemci modunda pencere uzak (duz HTTP) bir sayfa yukler, kopru ona
    gizli bilgi vermemeli."""

    def save_file(self, content, filename):
        """Native OS 'Farkli Kaydet' diyalogu ile dosya indirme"""
        try:
            if filename.endswith('.csv'):
                file_types = ('CSV Dosyalari (*.csv)',)
            elif filename.endswith('.json'):
                file_types = ('JSON Dosyalari (*.json)',)
            else:
                file_types = ('Tum Dosyalar (*.*)',)
            result = self._window.create_file_dialog(
                webview.SAVE_DIALOG,
                save_filename=filename,
                file_types=file_types
            )
            if result:
                filepath = result if isinstance(result, str) else result[0]
                with open(filepath, 'w', encoding='utf-8') as f:
                    f.write(content)
                return True
        except Exception:
            pass
        return False

    def stop_besmele(self):
        """Besmele sesini durdur (JS bridge'den çağrılır)"""
        try:
            import winsound
            winsound.PlaySound(None, winsound.SND_PURGE)
        except Exception:
            pass

    def list_locales(self):
        """locales/ klasoründeki JSON dil dosyalarini listele (i18n auto-discover icin)"""
        try:
            locales_dir = os.path.join(ROOT_DIR, 'locales')
            if not os.path.isdir(locales_dir):
                return []
            return [f for f in os.listdir(locales_dir) if f.endswith('.json') and not f.startswith('roots_')]
        except Exception:
            return []

    def save_lang_pref(self, code):
        """Secili dil kodunu dosyaya yaz (besmele icin)"""
        if not isinstance(code, str) or not re.fullmatch(r'[A-Za-z]{2}-[A-Za-z]{2}', code):
            return
        try:
            pref_path = os.path.join(ROOT_DIR, 'locales', '.last_lang')
            os.makedirs(os.path.dirname(pref_path), exist_ok=True)
            with open(pref_path, 'w', encoding='utf-8') as f:
                f.write(code)
        except Exception:
            pass

    def check_update(self):
        """GitHub'dan güncelleme kontrolü"""
        if not updater:
            return {'available': False, 'error': 'Updater not available'}
        info = updater.check_for_update(RUN_MODE)
        _set_pending_update(info)
        return {k: v for k, v in info.items() if k != 'msi_url'}

    def do_update(self, *_ignored):
        """Yedek al → MSI indir → doğrula → yükleyici başlat → uygulamayı kapat.
        Sayfadan adres alinmaz: yalniz Python tarafinin buldugu ve dogruladigi
        guncelleme kurulur."""
        if not updater:
            return {'error': 'Updater not available'}
        info = _get_pending_update()
        if not info:
            return {'error': 'Bekleyen güncelleme yok'}
        try:
            updater.download_and_install(info)
            os._exit(0)
        except Exception as e:
            log_system.error('Guncelleme basarisiz', error=str(e))
            return {'error': str(e)}

    def create_backup(self):
        """Manuel yedekleme"""
        if not updater:
            return {'error': 'Updater not available'}
        try:
            path = updater.create_backup()
            return {'path': path}
        except Exception as e:
            return {'error': str(e)}


_local_ip_cache = {}


def get_local_ip():
    """LAN IP adresini bul (60 sn onbellekli)"""
    cached = _local_ip_cache.get('ip')
    if cached and time.time() - _local_ip_cache.get('t', 0) < 60:
        return cached
    ip = _detect_local_ip()
    _local_ip_cache.update(ip=ip, t=time.time())
    return ip


def _detect_local_ip():
    try:
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.connect(("8.8.8.8", 80))
        ip = s.getsockname()[0]
        s.close()
        return ip
    except Exception:
        return "127.0.0.1"


USERS_FILE = os.path.join(CURRENT_DIR, 'webview_data', 'users.json')
_sessions = {}

# Korumali dosyalar — sadece admin duzenleyebilir
PROTECTED_DATASETS = set()
PROTECTED_LOCALES = set()

# Değişiklik geçmişi limiti (dosya başına)
MAX_HISTORY_ENTRIES = 50


DEFAULT_ADMIN_PASSWORD = 'admin123'


_LOOPBACK = {'127.0.0.1', '::1', '::ffff:127.0.0.1'}


def _is_loopback(addr):
    return addr in _LOOPBACK


def _allowed_hosts():
    """Host basligi icin kabul edilen adlar (DNS rebinding'e karsi)."""
    hosts = {'127.0.0.1', 'localhost', '[::1]', SERVER_IP, get_local_ip(),
             socket.gethostname(), socket.gethostname() + '.local'}
    if HOST not in ('0.0.0.0', '::', ''):
        hosts.add(HOST)
    hosts.update(h.strip().lower() for h in _config.get('allowed_hosts', []) if isinstance(h, str))
    return {h.lower() for h in hosts if h}


def _host_allowed(host_header):
    if not host_header:
        return False
    host = host_header.strip().lower()
    if host.startswith('['):
        host = host[:host.find(']') + 1]
    else:
        host = host.rsplit(':', 1)[0]
    return host in _allowed_hosts()


def _must_change_password(user):
    """Kullanici ilk kurulumdaki varsayilan parolayi hala kullaniyor mu?"""
    if user.get('must_change'):
        return True
    return _verify_pw(DEFAULT_ADMIN_PASSWORD, user)


_SCRYPT_N, _SCRYPT_R, _SCRYPT_P = 2 ** 14, 8, 1


def _hash_pw(pw, salt=None):
    """Parolayi scrypt ile ozetler. (salt, 'scrypt$N$r$p$hex') dondurur."""
    if not salt:
        salt = secrets.token_hex(16)
    dk = hashlib.scrypt(pw.encode('utf-8'), salt=salt.encode('utf-8'),
                        n=_SCRYPT_N, r=_SCRYPT_R, p=_SCRYPT_P, dklen=32)
    return salt, f'scrypt${_SCRYPT_N}${_SCRYPT_R}${_SCRYPT_P}${dk.hex()}'


def _verify_pw(pw, user):
    """Parolayi kayitli ozetle sabit surede karsilastirir.
    Eski surumlerin tek tur SHA-256 ozetini de tanir."""
    stored = user.get('password', '')
    salt = user.get('salt', '')
    if not stored or not salt:
        return False
    if stored.startswith('scrypt$'):
        try:
            _, n, r, p_, hexdk = stored.split('$')
            dk = hashlib.scrypt(pw.encode('utf-8'), salt=salt.encode('utf-8'),
                                n=int(n), r=int(r), p=int(p_), dklen=len(hexdk) // 2)
        except (ValueError, MemoryError):
            return False
        return hmac.compare_digest(dk.hex(), hexdk)
    legacy = hashlib.sha256((salt + pw).encode()).hexdigest()
    return hmac.compare_digest(legacy, stored)


def _is_legacy_hash(user):
    return not user.get('password', '').startswith('scrypt$')


def _load_users():
    _ensure_dir()
    if not os.path.exists(USERS_FILE):
        s, h = _hash_pw(DEFAULT_ADMIN_PASSWORD)
        users = [{'username': 'admin', 'password': h, 'salt': s, 'role': 'admin',
                  'must_change': True}]
        _save_users(users)
        return users
    try:
        with open(USERS_FILE, 'r', encoding='utf-8') as f:
            return json.load(f)
    except Exception:
        return []


def _save_users(users):
    _ensure_dir()
    tmp = USERS_FILE + '.tmp'
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, 'w', encoding='utf-8') as f:
        json.dump(users, f, ensure_ascii=False, indent=2)
    os.replace(tmp, USERS_FILE)


SESSION_TTL = 12 * 3600          # oturum, son kullanimdan 12 saat sonra duser
_LOGIN_MAX_FAILS = 5
_LOGIN_WINDOW = 15 * 60          # 15 dakikada 5 hatali deneme -> 15 dakika bekleme
_login_fails = {}
_auth_lock = threading.Lock()
_login_slots = threading.BoundedSemaphore(4)   # ayni anda en fazla 4 scrypt
_DUMMY_USER = {'salt': '0' * 32,
               'password': 'scrypt$16384$8$1$' + '0' * 64}


def _login_blocked(ip, username):
    now = time.time()
    with _auth_lock:
        # Suresi gecen kayitlari ve oturumlari temizle (sozluk sinirsiz buyumesin).
        for key in list(_login_fails):
            kept = [t for t in _login_fails[key] if now - t < _LOGIN_WINDOW]
            if kept:
                _login_fails[key] = kept
            else:
                del _login_fails[key]
        for tok in [t for t, s in list(_sessions.items())
                    if now - s.get('last_seen', now) > SESSION_TTL]:
            _sessions.pop(tok, None)
        per_user = len(_login_fails.get((ip, username.lower()), []))
        per_ip = sum(len(v) for (i, _), v in _login_fails.items() if i == ip)
        return per_user >= _LOGIN_MAX_FAILS or per_ip >= _LOGIN_MAX_FAILS * 4


def _login_failed(ip, username):
    with _auth_lock:
        _login_fails.setdefault((ip, username.lower()), []).append(time.time())


def _login_succeeded(ip, username):
    with _auth_lock:
        _login_fails.pop((ip, username.lower()), None)


def _lookup_session(token):
    """Belirtecin oturumunu dondurur; suresi dolmussa siler."""
    if not token:
        return None
    session = _sessions.get(token)
    if not session:
        return None
    now = time.time()
    if now - session.get('last_seen', now) > SESSION_TTL:
        _sessions.pop(token, None)
        return None
    session['last_seen'] = now
    return session


def _get_session(headers):
    auth = headers.get('Authorization', '')
    if not auth.startswith('Bearer '):
        return None
    return _lookup_session(auth[7:])


_SAFE_NAME_CHARS = set('-_. ()')
_WIN_RESERVED = {'CON', 'PRN', 'AUX', 'NUL'} | {f'COM{i}' for i in range(1, 10)} | {f'LPT{i}' for i in range(1, 10)}


def _safe_name(name, ext='.json'):
    """Istemciden gelen dosya adini dogrular: yalnizca duz dosya adi, klasor yok.
    Gecerliyse adi, degilse None dondurur."""
    if not isinstance(name, str):
        return None
    name = unicodedata.normalize('NFC', name.strip())
    if not name or len(name) > 200 or name.startswith('.'):
        return None
    if '/' in name or '\\' in name or '\x00' in name or '..' in name:
        return None
    if ext and not name.lower().endswith(ext):
        return None
    if not all(ch.isalnum() or ch in _SAFE_NAME_CHARS for ch in name):
        return None
    if name.split('.')[0].upper() in _WIN_RESERVED:
        return None
    return name


def _safe_join(base_dir, name, ext='.json'):
    """base_dir icindeki dosyanin yolunu dondurur; ad gecersizse ya da
    sonuc klasorun disina cikiyorsa None dondurur."""
    name = _safe_name(name, ext)
    if not name:
        return None
    base_real = os.path.realpath(base_dir)
    path = os.path.realpath(os.path.join(base_real, name))
    if os.path.dirname(path) != base_real:
        return None
    return path


# --- WebSocket Sunucusu (raw implementation) ---
class WebSocketServer:
    GUID = '258EAFA5-E914-47DA-95CA-C5AB0DC85B11'

    def __init__(self):
        self._clients = []
        self._lock = threading.Lock()
        self._running = False

    def start(self, host, port):
        srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        if os.name != 'nt':
            srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            srv.bind((host, port))
            srv.listen(20)
            self._running = True
            log_system.info('WebSocket sunucusu baslatildi', address=f'ws://{host}:{port}')
            while True:
                conn, addr = srv.accept()
                threading.Thread(target=self._handle, args=(conn, addr), daemon=True).start()
        except OSError:
            log_system.error('WebSocket portu kullanilamadi', port=port)

    def _recv_all(self, sock, n):
        buf = b''
        while len(buf) < n:
            chunk = sock.recv(n - len(buf))
            if not chunk:
                raise ConnectionError
            buf += chunk
        return buf

    def _handle(self, conn, addr=None):
        session = None
        client_ip = addr[0] if addr else 'bilinmiyor'
        try:
            data = conn.recv(4096).decode('utf-8', errors='ignore')
            if 'upgrade: websocket' not in data.lower():
                conn.close()
                return
            first_line = data.split('\r\n')[0]
            path = first_line.split(' ')[1] if ' ' in first_line else '/'
            parsed = urllib.parse.urlparse(path)
            params = urllib.parse.parse_qs(parsed.query)
            token = params.get('token', [None])[0]
            session = _lookup_session(token) if token else None
            if not session:
                conn.send(b'HTTP/1.1 401 Unauthorized\r\n\r\n')
                conn.close()
                return
            hostname = client_ip
            try:
                hostname = socket.getfqdn(client_ip)
            except Exception:
                pass
            ws_key = None
            for line in data.split('\r\n'):
                if line.lower().startswith('sec-websocket-key:'):
                    ws_key = line.split(':', 1)[1].strip()
                    break
            if not ws_key:
                conn.close()
                return
            accept = base64.b64encode(
                hashlib.sha1((ws_key + self.GUID).encode()).digest()
            ).decode()
            handshake = (
                'HTTP/1.1 101 Switching Protocols\r\n'
                'Upgrade: websocket\r\n'
                'Connection: Upgrade\r\n'
                f'Sec-WebSocket-Accept: {accept}\r\n\r\n'
            )
            conn.send(handshake.encode())
            with self._lock:
                self._clients.append({
                    'sock': conn,
                    'session': session,
                    'ip': client_ip,
                    'hostname': hostname,
                    'connected_at': datetime.datetime.now().isoformat()
                })
            log_system.info('WebSocket baglantisi', user=session['username'], ip=client_ip, hostname=hostname)
            self.broadcast(json.dumps({
                'type': 'user_joined',
                'username': session['username'],
                'online': self.online_users()
            }), exclude=conn)
            while True:
                frame = self._read_frame(conn)
                if frame is None:
                    break
        except Exception:
            pass
        finally:
            with self._lock:
                self._clients = [c for c in self._clients if c['sock'] != conn]
            if session:
                log_system.info('WebSocket baglanti kesildi', user=session['username'])
                self.broadcast(json.dumps({
                    'type': 'user_left',
                    'username': session['username'],
                    'online': self.online_users()
                }))
            try:
                conn.close()
            except Exception:
                pass

    def _read_frame(self, sock):
        header = self._recv_all(sock, 2)
        opcode = header[0] & 0x0F
        is_masked = bool(header[1] & 0x80)
        length = header[1] & 0x7F
        if opcode == 0x8:
            return None
        if length == 126:
            length = struct.unpack('>H', self._recv_all(sock, 2))[0]
        elif length == 127:
            length = struct.unpack('>Q', self._recv_all(sock, 8))[0]
        mask_key = self._recv_all(sock, 4) if is_masked else None
        payload = bytearray(self._recv_all(sock, length))
        if mask_key:
            for i in range(len(payload)):
                payload[i] ^= mask_key[i % 4]
        if opcode == 0x9:
            self._send_frame(sock, bytes(payload), 0xA)
            return self._read_frame(sock)
        return payload.decode('utf-8')

    def _send_frame(self, sock, data, opcode=0x1):
        if isinstance(data, str):
            data = data.encode('utf-8')
        frame = bytearray()
        frame.append(0x80 | opcode)
        length = len(data)
        if length < 126:
            frame.append(length)
        elif length < 65536:
            frame.append(126)
            frame.extend(struct.pack('>H', length))
        else:
            frame.append(127)
            frame.extend(struct.pack('>Q', length))
        frame.extend(data)
        sock.sendall(bytes(frame))

    def broadcast(self, message, exclude=None):
        if not self._running:
            return
        with self._lock:
            dead = []
            for c in self._clients:
                if c['sock'] == exclude:
                    continue
                try:
                    self._send_frame(c['sock'], message)
                except Exception:
                    dead.append(c)
            for d in dead:
                if d in self._clients:
                    self._clients.remove(d)

    def online_users(self):
        with self._lock:
            return list(set(
                c['session'].get('username', '')
                for c in self._clients if c.get('session')
            ))

    def online_users_detail(self):
        with self._lock:
            seen = {}
            for c in self._clients:
                s = c.get('session')
                if not s:
                    continue
                uname = s.get('username', '')
                if uname not in seen:
                    seen[uname] = {
                        'username': uname,
                        'ip': c.get('ip', 'bilinmiyor'),
                        'hostname': c.get('hostname', 'bilinmiyor'),
                        'connected_at': c.get('connected_at', '')
                    }
            return list(seen.values())


ws_server = WebSocketServer()


class ProjeHandler(http.server.SimpleHTTPRequestHandler):
    timeout = 30   # takilan istemci bir is parcacigini sonsuza dek tutmasin
    # Windows kayit defterinde olmayabilir: yerel Amiri yazi tipi dogru turle gitsin
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      '.woff2': 'font/woff2'}

    def finish(self):
        try:
            super().finish()
        finally:
            if _HAS_DB:
                try:
                    quran_db.close_db()   # bu istegin is parcacigi baglantisi
                except Exception:
                    pass

    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=ROOT_DIR, **kwargs)

    def end_headers(self):
        self.send_header('Cache-Control', 'no-store, must-revalidate')
        self.send_header('Expires', '0')
        # CORS basligi yok: arayuz ayni kaynaktan sunuluyor, baska sitelerin
        # API'yi tarayicidan cagirmasina izin verilmez.
        self.send_header('X-Content-Type-Options', 'nosniff')
        super().end_headers()

    def parse_request(self):
        if not super().parse_request():
            return False
        if not _host_allowed(self.headers.get('Host', '')):
            log_system.warning('Gecersiz Host basligi reddedildi', host=self.headers.get('Host', ''),
                               ip=self.client_address[0])
            self.send_error(421, 'Misdirected Request')
            return False
        return True

    def do_OPTIONS(self):
        self.send_response(204)
        self.end_headers()

    def do_GET(self):
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path
        if path == '/api/auth/me':
            self._auth_me()
        elif path == '/api/auth/users':
            self._list_users()
        elif path == '/api/datasets':
            self._list_datasets()
        elif path == '/api/locales':
            self._list_locales_api()
        elif path.startswith('/api/locale/'):
            self._get_locale()
        elif path.startswith('/api/download/'):
            self._download_file()
        elif path.startswith('/api/dataset/'):
            self._get_dataset()
        elif path == '/api/online-users':
            self._online_users()
        elif path == '/api/notes':
            self._get_notes()
        elif path == '/api/info':
            self._server_info()
        elif path == '/api/logs':
            self._get_logs()
        elif path == '/api/db/integrity':
            self._check_integrity()
        elif path == '/api/db/audit':
            self._db_audit()
        elif path == '/api/db/stats':
            self._db_stats()
        elif path == '/api/db/changelog':
            self._db_changelog()
        elif path == '/api/db/export':
            self._db_export()
        elif path == '/api/db/data':
            self._db_full_data()
        elif path == '/api/db/roots-dict':
            self._db_full_roots()
        elif path == '/api/db/verses':
            self._db_list_verses()
        elif path == '/api/db/roots-list':
            self._db_list_roots()
        elif path == '/api/db/translations':
            self._db_list_translations()
        elif path.startswith('/api/db/root-translations/'):
            self._db_root_translations()
        elif path == '/api/db/locales':
            self._db_list_locales()
        elif path.startswith('/api/db/locale/'):
            self._db_get_locale()
        elif path.startswith('/api/db/root/'):
            self._db_get_root_detail()
        elif path == '/api/sync/status':
            self._sync_status()
        elif path == '/api/sync/backups':
            self._sync_list_backups()
        elif path == '/api/sync/parser-status':
            self._sync_parser_status()
        elif path == '/api/db/overrides':
            self._db_list_overrides()
        else:
            super().do_GET()

    def do_POST(self):
        if self.path == '/api/auth/login':
            self._login()
        elif self.path == '/api/auth/logout':
            self._logout()
        elif self.path == '/api/auth/users':
            self._create_user()
        elif self.path == '/api/auth/change-password':
            self._change_password()
        elif self.path.startswith('/api/locale/'):
            self._save_locale()
        elif self.path == '/api/roots':
            self._save_roots()
        elif self.path == '/api/dataset-rename':
            self._rename_dataset()
        elif self.path == '/api/dataset-duplicate':
            self._duplicate_dataset()
        elif self.path.startswith('/api/dataset/'):
            self._save_dataset()
        elif self.path == '/api/notes':
            self._save_notes()
        elif self.path == '/api/db/root':
            self._db_add_root()
        elif self.path == '/api/sync/backup':
            self._sync_backup()
        elif self.path == '/api/sync/scan':
            self._sync_scan()
        elif self.path == '/api/sync/fix':
            self._sync_fix()
        elif self.path == '/api/sync/notify':
            self._sync_notify()
        elif self.path == '/api/sync/ai-key':
            self._sync_set_ai_key()
        elif self.path == '/api/sync/ai-key-test':
            self._sync_ai_key_test()
        elif self.path == '/api/db/override':
            self._db_set_override()
        else:
            self._json_response({'error': 'Bulunamadi'}, 404)

    def do_PUT(self):
        if self.path.startswith('/api/auth/user/'):
            self._update_user_role()
        elif self.path.startswith('/api/db/verse/') and self.path.endswith('/roots'):
            self._db_update_verse_roots()
        elif self.path.startswith('/api/db/verse/'):
            self._db_update_verse()
        elif self.path.startswith('/api/db/root/'):
            self._db_update_root()
        elif self.path.startswith('/api/db/locale/'):
            self._db_save_locale()
        else:
            self._json_response({'error': 'Bulunamadi'}, 404)

    def do_DELETE(self):
        if self.path.startswith('/api/auth/user/'):
            self._delete_user()
        elif self.path.startswith('/api/note/'):
            self._delete_note()
        elif self.path.startswith('/api/dataset/'):
            self._delete_dataset()
        elif self.path.startswith('/api/db/root/'):
            self._db_delete_root()
        else:
            self._json_response({'error': 'Bulunamadi'}, 404)

    MAX_BODY = 64 * 1024 * 1024   # en buyuk veri seti ~15 MB

    def _read_body(self):
        try:
            length = int(self.headers.get('Content-Length', 0))
        except ValueError:
            return None
        if not length or length < 0:
            return None
        if length > self.MAX_BODY:
            self.close_connection = True
            self._json_response({'error': 'İstek çok büyük'}, 413)
            self._body_rejected = True
            return None
        try:
            return json.loads(self.rfile.read(length))
        except Exception:
            return None

    def _json_response(self, data, code=200):
        if getattr(self, '_body_rejected', False) and code != 413:
            return   # 413 zaten gonderildi; cagiranin 400'u ikinci yanit olmasin
        body = json.dumps(data, ensure_ascii=False, separators=(',', ':')).encode('utf-8')
        gz = (len(body) > 32 * 1024 and
              'gzip' in self.headers.get('Accept-Encoding', '').lower())
        if gz:
            body = gzip.compress(body, compresslevel=5)
        self.send_response(code)
        self.send_header('Content-Type', 'application/json; charset=utf-8')
        if gz:
            self.send_header('Content-Encoding', 'gzip')
            self.send_header('Vary', 'Accept-Encoding')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    # --- Auth Endpoints ---
    def _login(self):
        body = self._read_body()
        if not body:
            self._json_response({'error': 'Geçersiz istek'}, 400)
            return
        username = body.get('username', '').strip()
        password = body.get('password', '')
        users = _load_users()
        ip = self.client_address[0]
        if _login_blocked(ip, username):
            log_auth.warning('Giris gecici olarak engellendi', user=username, ip=ip)
            self._json_response({'error': 'Çok fazla hatalı deneme. Biraz sonra tekrar deneyin.'}, 429)
            return
        user = next((u for u in users if u['username'].lower() == username.lower()), None)
        with _login_slots:
            ok = _verify_pw(password, user or _DUMMY_USER)  # bilinmeyen kullanicida da ayni sure
        if not user or not ok:
            _login_failed(ip, username)
            log_auth.warning('Basarisiz giris', user=username, ip=ip,
                             reason='kullanici yok' if not user else 'hatali sifre')
            # Kullanici var mi yok mu disari sizdirilmaz.
            self._json_response({'error': 'Kullanıcı adı ya da şifre hatalı'}, 401)
            return
        username = user['username']
        _login_succeeded(ip, username)
        if _must_change_password(user) and not _is_loopback(ip):
            log_auth.warning('Varsayilan parolayla uzaktan giris reddedildi', user=username, ip=ip)
            self._json_response({'error': 'Bu hesabın şifresi henüz değiştirilmedi. '
                                          'İlk girişi sunucu bilgisayarında yapın.'}, 403)
            return
        if _is_legacy_hash(user):
            user['salt'], user['password'] = _hash_pw(password)
            _save_users(users)
        token = secrets.token_hex(32)
        must_change = _must_change_password(user)
        _sessions[token] = {
            'username': username,
            # Varsayilan parola degismeden yalniz okuma yetkisi verilir.
            'role': 'viewer' if must_change else user['role'],
            'real_role': user['role'],
            'must_change': must_change,
            'last_seen': time.time(),
        }
        log_auth.info('Giris basarili', user=username, role=user['role'], ip=self.client_address[0],
                      must_change=must_change)
        self._json_response({'token': token, 'username': username,
                             'role': _sessions[token]['role'],
                             'mustChangePassword': must_change})

    def _logout(self):
        auth = self.headers.get('Authorization', '')
        if auth.startswith('Bearer '):
            session = _sessions.pop(auth[7:], None)
            if session:
                log_auth.info('Cikis yapildi', user=session.get('username', '?'))
        self._json_response({'ok': True})

    def _auth_me(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        self._json_response({'username': session['username'], 'role': session['role'],
                             'mustChangePassword': bool(session.get('must_change'))})

    def _list_users(self):
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        self._json_response([{'username': u['username'], 'role': u['role']} for u in _load_users()])

    def _create_user(self):
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        body = self._read_body()
        if not body:
            self._json_response({'error': 'Geçersiz istek'}, 400)
            return
        username = body.get('username', '').strip()
        password = body.get('password', '').strip()
        role = body.get('role', 'viewer')
        if not username or not password:
            self._json_response({'error': 'Kullanıcı adı ve şifre gerekli'}, 400)
            return
        if role not in ('admin', 'editor', 'viewer'):
            role = 'viewer'
        if not _safe_name(username, ext=None) or len(username) > 40 or username.endswith('.'):
            self._json_response({'error': 'Kullanıcı adı yalnız harf, rakam, - _ . içerebilir'}, 400)
            return
        if len(password) < 8:
            self._json_response({'error': 'Şifre en az 8 karakter olmalı'}, 400)
            return
        users = _load_users()
        if any(u['username'].lower() == username.lower() for u in users):
            self._json_response({'error': 'Bu kullanıcı zaten var'}, 409)
            return
        s, h = _hash_pw(password)
        users.append({'username': username, 'password': h, 'salt': s, 'role': role})
        _save_users(users)
        log_auth.info('Kullanici olusturuldu', user=username, role=role, by=session['username'])
        self._json_response({'ok': True, 'username': username, 'role': role})

    def _delete_user(self):
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        username = urllib.parse.unquote(self.path[len('/api/auth/user/'):])
        if username == session['username']:
            self._json_response({'error': 'Kendinizi silemezsiniz'}, 400)
            return
        users = [u for u in _load_users() if u['username'] != username]
        _save_users(users)
        for t in [t for t, s in _sessions.items() if s['username'] == username]:
            del _sessions[t]
        log_auth.info('Kullanici silindi', user=username, by=session['username'])
        self._json_response({'ok': True})

    def _update_user_role(self):
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        username = urllib.parse.unquote(self.path[len('/api/auth/user/'):])
        body = self._read_body()
        if getattr(self, '_body_rejected', False):
            return
        role = body.get('role', 'viewer') if body else 'viewer'
        if role not in ('admin', 'editor', 'viewer'):
            role = 'viewer'
        users = _load_users()
        for u in users:
            if u['username'] == username:
                u['role'] = role
        _save_users(users)
        for s in _sessions.values():
            if s['username'] == username:
                s['real_role'] = role
                s['role'] = 'viewer' if s.get('must_change') else role
        log_auth.info('Rol degistirildi', user=username, role=role, by=session['username'])
        self._json_response({'ok': True})

    def _change_password(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        body = self._read_body()
        if not body:
            self._json_response({'error': 'Geçersiz istek'}, 400)
            return
        old_pw = body.get('oldPassword', '')
        new_pw = body.get('newPassword', '')
        if not new_pw:
            self._json_response({'error': 'Yeni şifre gerekli'}, 400)
            return
        users = _load_users()
        user = next((u for u in users if u['username'] == session['username']), None)
        if not user:
            self._json_response({'error': 'Kullanıcı bulunamadı'}, 404)
            return
        if not _verify_pw(old_pw, user):
            self._json_response({'error': 'Mevcut şifre hatalı'}, 401)
            return
        if session.get('must_change') and not _is_loopback(self.client_address[0]):
            self._json_response({'error': 'Varsayılan şifre yalnız sunucu bilgisayarında değiştirilebilir'}, 403)
            return
        if len(new_pw) < 8 or new_pw == DEFAULT_ADMIN_PASSWORD:
            self._json_response({'error': 'Yeni şifre en az 8 karakter olmalı ve varsayılan şifre olamaz'}, 400)
            return
        s, h = _hash_pw(new_pw)
        user['salt'] = s
        user['password'] = h
        user.pop('must_change', None)
        _save_users(users)
        current = self.headers.get('Authorization', '')[7:]
        for tok in [t for t, sess in _sessions.items()
                    if sess['username'] == user['username'] and t != current]:
            _sessions.pop(tok, None)  # oteki oturumlar kapanir
        if current in _sessions:
            _sessions[current]['must_change'] = False
            _sessions[current]['role'] = user['role']
            _sessions[current]['real_role'] = user['role']
        log_auth.info('Sifre degistirildi', user=session['username'])
        self._json_response({'ok': True})

    # --- Notes Endpoints ---
    def _get_notes(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        username = session['username']
        os.makedirs(NOTES_DIR, exist_ok=True)
        notes_file = _safe_join(NOTES_DIR, f'{username}.json')
        if not notes_file:
            self._json_response({'error': 'Gecersiz kullanici'}, 400)
            return
        if not os.path.exists(notes_file):
            self._json_response([])
            return
        try:
            with open(notes_file, 'r', encoding='utf-8') as f:
                notes = json.load(f)
            self._json_response(notes)
        except Exception:
            self._json_response([])

    def _save_notes(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        body = self._read_body()
        if body is None:
            self._json_response({'error': 'Geçersiz veri'}, 400)
            return
        username = session['username']
        os.makedirs(NOTES_DIR, exist_ok=True)
        notes_file = _safe_join(NOTES_DIR, f'{username}.json')
        if not notes_file:
            self._json_response({'error': 'Gecersiz kullanici'}, 400)
            return
        try:
            with open(notes_file, 'w', encoding='utf-8') as f:
                json.dump(body, f, ensure_ascii=False, indent=2)
            log_crud.info('Notlar kaydedildi', user=username)
            self._json_response({'ok': True})
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _delete_note(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        note_id = urllib.parse.unquote(self.path[len('/api/note/'):])
        username = session['username']
        notes_file = _safe_join(NOTES_DIR, f'{username}.json')
        if not notes_file:
            self._json_response({'error': 'Gecersiz kullanici'}, 400)
            return
        if not os.path.exists(notes_file):
            self._json_response({'ok': True})
            return
        try:
            with open(notes_file, 'r', encoding='utf-8') as f:
                notes = json.load(f)
            notes = [n for n in notes if n.get('id') != note_id]
            with open(notes_file, 'w', encoding='utf-8') as f:
                json.dump(notes, f, ensure_ascii=False, indent=2)
            log_crud.info('Not silindi', user=username, note_id=note_id)
            self._json_response({'ok': True})
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    # --- Roots Endpoint (bulk) ---
    def _save_roots(self):
        """Kok sozlugu toplu kaydetme — sadece admin."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] != 'admin':
            self._json_response({'error': 'Kok sozlugu sadece admin tarafindan duzenlenebilir'}, 403)
            return
        data = self._read_body()
        if data is None or not isinstance(data, dict):
            self._json_response({'error': 'Gecersiz JSON'}, 400)
            return
        username = session['username']
        try:
            added, updated, removed = quran_db.save_roots_bulk(data, user=username)
            log_crud.info('Kok sozlugu kaydedildi (SQLite)',
                          user=username, added=added, updated=updated, removed=removed)
            self._json_response({'ok': True, 'added': added, 'updated': updated, 'removed': removed})
        except Exception as e:
            log_crud.error('Kok sozlugu kaydetme hatasi', user=username, error=str(e))
            self._json_response({'error': str(e)}, 500)

    # --- Locale Endpoints ---
    def _list_locales_api(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        locales_dir = os.path.join(ROOT_DIR, 'locales')
        result = []
        if os.path.isdir(locales_dir):
            for f in sorted(os.listdir(locales_dir)):
                if not f.endswith('.json') or f.startswith('roots_'):
                    continue
                path = os.path.join(locales_dir, f)
                try:
                    stat = os.stat(path)
                    result.append({
                        'name': f,
                        'sizeKB': round(stat.st_size / 1024, 1),
                        'date': time.strftime('%d.%m.%Y %H:%M', time.localtime(stat.st_mtime))
                    })
                except Exception:
                    pass
        self._json_response(result)

    def _get_locale(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        name = urllib.parse.unquote(self.path[len('/api/locale/'):])
        path = _safe_join(os.path.join(ROOT_DIR, 'locales'), name)
        if not path:
            self._json_response({'error': 'Gecersiz dosya adi'}, 400)
            return
        if not os.path.exists(path):
            self._json_response({'error': 'Bulunamadi'}, 404)
            return
        with open(path, 'r', encoding='utf-8') as f:
            self._json_response(json.load(f))

    def _save_locale(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] == 'viewer':
            self._json_response({'error': 'Duzenleme yetkiniz yok'}, 403)
            return
        name = urllib.parse.unquote(self.path[len('/api/locale/'):])
        if not _safe_name(name):
            self._json_response({'error': 'Gecersiz dosya adi'}, 400)
            return
        if name in PROTECTED_LOCALES and session['role'] != 'admin':
            self._json_response({'error': 'Bu locale dosyasi korumali'}, 403)
            return
        data = self._read_body()
        if data is None:
            self._json_response({'error': 'Gecersiz JSON'}, 400)
            return
        username = session['username']
        # roots_{lang}.json ise SQLite'a yonlendir
        if name.startswith('roots_') and name.endswith('.json') and _HAS_DB:
            lang = name.replace('roots_', '').replace('.json', '')
            try:
                added, updated = quran_db.save_root_translations(lang, data, user=username)
                log_crud.info('Locale kok cevirisi kaydedildi (SQLite)',
                              user=username, lang=lang, added=added, updated=updated)
                self._json_response({'ok': True, 'name': name, 'added': added, 'updated': updated})
            except Exception as e:
                log_crud.error('Locale kok cevirisi kaydetme hatasi', user=username, error=str(e))
                self._json_response({'error': str(e)}, 500)
            return
        # Normal locale dosyasi (TR-tr.json, EN-en.json vb.)
        locales_dir = os.path.join(ROOT_DIR, 'locales')
        os.makedirs(locales_dir, exist_ok=True)
        path = _safe_join(locales_dir, name)
        if not path:
            self._json_response({'error': 'Gecersiz dosya adi'}, 400)
            return
        with open(path, 'w', encoding='utf-8') as f:
            json.dump(data, f, ensure_ascii=False, indent=2)
        log_crud.info('Locale kaydedildi', user=username, target=name)
        self._json_response({'ok': True, 'name': name})

    # --- Dataset Endpoints ---
    def _list_datasets(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        os.makedirs(DATASETS_DIR, exist_ok=True)
        result = []
        for f in sorted(os.listdir(DATASETS_DIR)):
            if not f.endswith('.json'):
                continue
            path = os.path.join(DATASETS_DIR, f)
            try:
                stat = os.stat(path)
                size_bytes = stat.st_size
                with open(path, 'r', encoding='utf-8') as fp:
                    data = json.load(fp)
                result.append({
                    'name': f,
                    'nodeCount': len(data.get('nodes', [])),
                    'modified': stat.st_mtime,
                    'date': time.strftime('%d.%m.%Y %H:%M', time.localtime(stat.st_mtime)),
                    'modifiedBy': data.get('_meta', {}).get('modifiedBy', ''),
                    'sizeKB': round(size_bytes / 1024, 1)
                })
            except Exception:
                pass
        self._json_response(result)

    def _get_dataset(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        name = urllib.parse.unquote(self.path[len('/api/dataset/'):])
        # Korumali dosyalar ROOT_DIR'de, diger datasetler DATASETS_DIR'de
        path = _safe_join(ROOT_DIR if name in PROTECTED_DATASETS else DATASETS_DIR, name)
        if not path:
            self._json_response({'error': 'Gecersiz dosya adi'}, 400)
            return
        if not os.path.exists(path):
            self._json_response({'error': 'Bulunamadi'}, 404)
            return
        with open(path, 'r', encoding='utf-8') as f:
            self._json_response(json.load(f))

    def _save_dataset(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] == 'viewer':
            self._json_response({'error': 'Düzenleme yetkiniz yok'}, 403)
            return
        name = urllib.parse.unquote(self.path[len('/api/dataset/'):])
        if name in PROTECTED_DATASETS and session['role'] != 'admin':
            self._json_response({'error': 'Bu dosya korumali, sadece admin duzenleyebilir'}, 403)
            return
        data = self._read_body()
        if data is None:
            self._json_response({'error': 'Geçersiz JSON'}, 400)
            return
        if '_meta' not in data:
            data['_meta'] = {}
        # --- Degisiklik gecmisi ---
        if name in PROTECTED_DATASETS:
            path = _safe_join(ROOT_DIR, name)
        else:
            os.makedirs(DATASETS_DIR, exist_ok=True)
            path = _safe_join(DATASETS_DIR, name)
        if not path:
            self._json_response({'error': 'Gecersiz dosya adi'}, 400)
            return
        old_summary = None
        if os.path.exists(path):
            try:
                with open(path, 'r', encoding='utf-8') as f:
                    old_data = json.load(f)
                old_nodes = len(old_data.get('nodes', [])) if isinstance(old_data, dict) else 0
                new_nodes = len(data.get('nodes', [])) if isinstance(data, dict) else 0
                old_keys = len(old_data) if isinstance(old_data, dict) else 0
                new_keys = len(data) if isinstance(data, dict) else 0
                old_summary = {
                    'nodeCount': old_nodes,
                    'keyCount': old_keys,
                    'sizeBytes': os.path.getsize(path)
                }
                new_summary = {
                    'nodeCount': new_nodes,
                    'keyCount': new_keys
                }
            except Exception:
                old_summary = None
        history_entry = {
            'user': session['username'],
            'timestamp': time.strftime('%Y-%m-%dT%H:%M:%S'),
            'action': 'update' if old_summary else 'create'
        }
        if old_summary:
            history_entry['before'] = old_summary
            history_entry['after'] = new_summary
        if '_history' not in data['_meta']:
            data['_meta']['_history'] = []
        data['_meta']['_history'].insert(0, history_entry)
        data['_meta']['_history'] = data['_meta']['_history'][:MAX_HISTORY_ENTRIES]
        data['_meta']['modifiedBy'] = session['username']
        data['_meta']['modifiedAt'] = time.strftime('%Y-%m-%dT%H:%M:%S')
        with open(path, 'w', encoding='utf-8') as f:
            json.dump(data, f, ensure_ascii=False, indent=2)
        log_crud.info('Dataset kaydedildi', user=session['username'], target=name)
        self._json_response({'ok': True, 'name': name})
        ws_server.broadcast(json.dumps({
            'type': 'dataset_saved', 'name': name,
            'username': session['username']
        }))

    def _delete_dataset(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] == 'viewer':
            self._json_response({'error': 'Silme yetkiniz yok'}, 403)
            return
        name = urllib.parse.unquote(self.path[len('/api/dataset/'):])
        if name in PROTECTED_DATASETS:
            self._json_response({'error': 'Bu dosya korumali, silinemez'}, 403)
            return
        path = _safe_join(DATASETS_DIR, name)
        if not path:
            self._json_response({'error': 'Gecersiz dosya adi'}, 400)
            return
        if os.path.exists(path):
            os.remove(path)
        log_crud.info('Dataset silindi', user=session['username'], target=name)
        self._json_response({'ok': True})
        ws_server.broadcast(json.dumps({
            'type': 'dataset_deleted', 'name': name,
            'username': session['username']
        }))

    # --- Download Endpoint ---
    def _download_file(self):
        parsed = urllib.parse.urlparse(self.path)
        params = urllib.parse.parse_qs(parsed.query)
        token = params.get('token', [None])[0]
        session = _lookup_session(token) if token else _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        name = urllib.parse.unquote(parsed.path[len('/api/download/'):])
        filepath = _safe_join(DATASETS_DIR, name)
        if not filepath:
            self._json_response({'error': 'Gecersiz dosya adi'}, 400)
            return
        if not os.path.exists(filepath):
            self._json_response({'error': 'Bulunamadı'}, 404)
            return
        with open(filepath, 'rb') as f:
            content = f.read()
        self.send_response(200)
        self.send_header('Content-Type', 'application/octet-stream')
        self.send_header('Content-Disposition', f'attachment; filename="{name}"')
        self.send_header('Content-Length', str(len(content)))
        self.end_headers()
        self.wfile.write(content)

    # --- Rename / Duplicate ---
    def _rename_dataset(self):
        session = _get_session(self.headers)
        if not session or session['role'] == 'viewer':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        body = self._read_body()
        if not body:
            self._json_response({'error': 'Geçersiz istek'}, 400)
            return
        old_name = body.get('oldName', '')
        new_name = body.get('newName', '')
        if old_name in PROTECTED_DATASETS:
            self._json_response({'error': 'Bu dosya korumali, yeniden adlandirilamaz'}, 403)
            return
        if not old_name or not new_name:
            self._json_response({'error': 'İsim gerekli'}, 400)
            return
        if not new_name.endswith('.json'):
            new_name += '.json'
        old_path = _safe_join(DATASETS_DIR, old_name)
        new_path = _safe_join(DATASETS_DIR, new_name)
        if not old_path or not new_path:
            self._json_response({'error': 'Gecersiz dosya adi'}, 400)
            return
        if not os.path.exists(old_path):
            self._json_response({'error': 'Kaynak bulunamadı'}, 404)
            return
        if os.path.exists(new_path):
            self._json_response({'error': 'Bu isimde dosya zaten var'}, 409)
            return
        os.rename(old_path, new_path)
        log_crud.info('Dataset yeniden adlandirildi', user=session['username'], old=old_name, new=new_name)
        self._json_response({'ok': True, 'name': new_name})
        ws_server.broadcast(json.dumps({
            'type': 'dataset_renamed', 'oldName': old_name,
            'newName': new_name, 'username': session['username']
        }))

    def _duplicate_dataset(self):
        session = _get_session(self.headers)
        if not session or session['role'] == 'viewer':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        body = self._read_body()
        if not body:
            self._json_response({'error': 'Geçersiz istek'}, 400)
            return
        source = body.get('sourceName', '')
        new_name = body.get('newName', '')
        if new_name and (new_name if new_name.endswith('.json') else new_name + '.json') in PROTECTED_DATASETS:
            self._json_response({'error': 'Korumali dosya adi kullanilamaz'}, 403)
            return
        if not source or not new_name:
            self._json_response({'error': 'İsim gerekli'}, 400)
            return
        if not new_name.endswith('.json'):
            new_name += '.json'
        src_path = _safe_join(DATASETS_DIR, source)
        dst_path = _safe_join(DATASETS_DIR, new_name)
        if not src_path or not dst_path:
            self._json_response({'error': 'Gecersiz dosya adi'}, 400)
            return
        if not os.path.exists(src_path):
            self._json_response({'error': 'Kaynak bulunamadı'}, 404)
            return
        if os.path.exists(dst_path):
            self._json_response({'error': 'Bu isimde dosya zaten var'}, 409)
            return
        import shutil
        shutil.copy2(src_path, dst_path)
        log_crud.info('Dataset kopyalandi', user=session['username'], source=source, target=new_name)
        self._json_response({'ok': True, 'name': new_name})
        ws_server.broadcast(json.dumps({
            'type': 'dataset_duplicated', 'sourceName': source,
            'newName': new_name, 'username': session['username']
        }))

    def _online_users(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        current_user = session.get('username', '')
        current_ip = self.client_address[0] if self.client_address else 'bilinmiyor'
        details = ws_server.online_users_detail()
        usernames = [d['username'] for d in details]
        if current_user and current_user not in usernames:
            details.append({
                'username': current_user,
                'ip': current_ip,
                'hostname': current_ip,
                'connected_at': datetime.datetime.now().isoformat()
            })
        self._json_response({
            'users': [d['username'] for d in details],
            'details': details
        })

    def _server_info(self):
        # Oturumsuz: arayuz masaustu modunu bu yanitla anlar (data-store.js _checkServer),
        # henuz giris yapilmamisken cagrilir. Yalniz adres/port doner; Host izin listesi
        # baska sitelerin okumasini engeller.
        self._json_response({
            'ip': get_local_ip(),
            'port': PORT,
            'wsPort': WS_PORT,
            'url': f'http://{get_local_ip()}:{PORT}'
        })

    def _get_logs(self):
        """Admin icin log okuma endpoint'i.
        Query params: category=system|auth|crud|all, limit=200, level=INFO|WARNING|ERROR"""
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        parsed = urllib.parse.urlparse(self.path)
        params = urllib.parse.parse_qs(parsed.query)
        category = params.get('category', ['all'])[0]
        limit = int(params.get('limit', ['200'])[0])
        level = params.get('level', [None])[0]
        entries = read_logs(category=category, limit=limit, level=level)
        self._json_response({'entries': entries, 'total': len(entries), 'logDir': LOG_DIR})

    # --- Database Integrity & Stats Endpoints ---
    def _check_integrity(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] != 'admin':
            self._json_response({'error': 'Sadece admin butunluk kontrolu yapabilir'}, 403)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            report = quran_db.check_integrity()
            log_system.info('Butunluk kontrolu yapildi', user=session['username'],
                            healthy=report.get('healthy', False))
            self._json_response(report)
        except Exception as e:
            log_system.error('Butunluk kontrolu hatasi', error=str(e))
            self._json_response({'error': str(e)}, 500)

    def _db_audit(self):
        """Kapsamli veri denetim raporu."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            report = quran_db.data_audit()
            self._json_response(report)
        except Exception as e:
            log_system.error('Veri denetim hatasi', error=str(e))
            self._json_response({'error': str(e)}, 500)

    def _db_stats(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            stats = quran_db.get_stats()
            self._json_response(stats)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_changelog(self):
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] != 'admin':
            self._json_response({'error': 'Sadece admin degisiklik gecmisini gorebilir'}, 403)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            parsed = urllib.parse.urlparse(self.path)
            params = urllib.parse.parse_qs(parsed.query)
            table_name = params.get('table', [None])[0]
            if table_name == '':
                table_name = None
            page = int(params.get('page', [1])[0])
            limit = int(params.get('limit', [50])[0])
            search = params.get('search', [''])[0]
            result = quran_db.get_change_log(table_name=table_name, limit=limit, page=page, search=search)
            self._json_response(result)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_export(self):
        """SQLite'tan tum JSON dosyalarini yeniden olusturur (admin)."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] != 'admin':
            self._json_response({'error': 'Sadece admin JSON export yapabilir'}, 403)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            results = quran_db.export_all()
            log_system.info('JSON export tamamlandi', user=session['username'],
                            quran_data=results.get('quran_data', 0),
                            quran_roots=results.get('quran_roots', 0))
            self._json_response({'ok': True, 'exported': results})
        except Exception as e:
            log_system.error('JSON export hatasi', error=str(e))
            self._json_response({'error': str(e)}, 500)

    # --- Database Grid API Endpoints ---

    def _db_full_data(self):
        """Frontend 3D viz icin tam veri (quran_data.json yerine)."""
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            data = quran_db.get_full_data()
            self._json_response(data)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_full_roots(self):
        """Frontend rootDictionary icin tam veri (quran_roots.json yerine)."""
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            data = quran_db.get_full_roots()
            self._json_response(data)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_root_translations(self):
        """Belirli bir dil icin kok cevirilerini dondurur (roots_{lang}.json yerine)."""
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            lang = urllib.parse.unquote(self.path.split('/api/db/root-translations/')[-1])
            if not lang:
                self._json_response({'error': 'Dil kodu gerekli'}, 400)
                return
            data = quran_db.get_root_translations(lang)
            self._json_response(data)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_list_locales(self):
        """Mevcut UI dil listesini dondurur."""
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            data = quran_db.list_ui_languages()
            self._json_response(data)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_get_locale(self):
        """Belirli bir dil icin UI cevirilerini dondurur."""
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            lang = urllib.parse.unquote(self.path.split('/api/db/locale/')[-1])
            data = quran_db.get_ui_locale(lang)
            if data is None:
                self._json_response({'error': 'Dil bulunamadi'}, 404)
                return
            self._json_response(data)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_save_locale(self):
        """UI cevirilerini kaydeder — sadece admin."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] != 'admin':
            self._json_response({'error': 'Sadece admin duzenleyebilir'}, 403)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            lang = urllib.parse.unquote(self.path.split('/api/db/locale/')[-1])
            data = self._read_body()
            if not data or not isinstance(data, dict):
                self._json_response({'error': 'Gecersiz JSON'}, 400)
                return
            count = quran_db.save_ui_locale(lang, data, user=session['username'])
            self._json_response({'ok': True, 'lang': lang, 'count': count})
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_list_verses(self):
        """Sayfalamali ayet listesi (editor grid)."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            parsed = urllib.parse.urlparse(self.path)
            params = urllib.parse.parse_qs(parsed.query)
            page = int(params.get('page', [1])[0])
            limit = int(params.get('limit', [50])[0])
            search = params.get('search', [''])[0]
            sort_by = params.get('sort_by', [''])[0]
            sort_dir = params.get('sort_dir', ['asc'])[0]
            result = quran_db.list_verses(page=page, limit=limit, search=search, sort_by=sort_by, sort_dir=sort_dir)
            self._json_response(result)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_list_roots(self):
        """Sayfalamali kok listesi (editor grid)."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            parsed = urllib.parse.urlparse(self.path)
            params = urllib.parse.parse_qs(parsed.query)
            page = int(params.get('page', [1])[0])
            limit = int(params.get('limit', [50])[0])
            search = params.get('search', [''])[0]
            sort_by = params.get('sort_by', [''])[0]
            sort_dir = params.get('sort_dir', ['asc'])[0]
            result = quran_db.list_roots(page=page, limit=limit, search=search, sort_by=sort_by, sort_dir=sort_dir)
            self._json_response(result)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_list_translations(self):
        """Sayfalamali ceviri listesi (editor grid)."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            parsed = urllib.parse.urlparse(self.path)
            params = urllib.parse.parse_qs(parsed.query)
            page = int(params.get('page', [1])[0])
            limit = int(params.get('limit', [50])[0])
            search = params.get('search', [''])[0]
            lang = params.get('lang', [None])[0]
            result = quran_db.list_translations(lang=lang, page=page, limit=limit, search=search)
            self._json_response(result)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_get_root_detail(self):
        """Tek bir kokun detayi."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            root_key = urllib.parse.unquote(self.path.split('/api/db/root/')[-1])
            result = quran_db.get_root_detail(root_key)
            if result is None:
                self._json_response({'error': 'Kok bulunamadi'}, 404)
                return
            self._json_response(result)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_update_verse(self):
        """Ayet meal/dipnot guncelleme (admin/editor)."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] == 'viewer':
            self._json_response({'error': 'Viewer rolunde duzenleme yapilamaz'}, 403)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        body = self._read_body()
        if not body:
            self._json_response({'error': 'Gecersiz istek'}, 400)
            return
        try:
            verse_id = urllib.parse.unquote(self.path.split('/api/db/verse/')[-1])
            ok = quran_db.update_verse(
                verse_id,
                meal=body.get('meal'),
                dipnot=body.get('dipnot'),
                tefsir_popup=body.get('tefsir_popup'),
                user=session['username']
            )
            if not ok:
                self._json_response({'error': 'Ayet bulunamadi veya degisiklik yok'}, 404)
                return
            log_crud.info('Ayet guncellendi', verse_id=verse_id, user=session['username'])
            self._json_response({'ok': True, 'verse_id': verse_id})
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_update_verse_roots(self):
        """Ayet koklerini guncelleme (admin only)."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] != 'admin':
            self._json_response({'error': 'Sadece admin ayet koklerini duzenleyebilir'}, 403)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        body = self._read_body()
        if not body or 'roots' not in body:
            self._json_response({'error': 'roots alani gerekli'}, 400)
            return
        try:
            # /api/db/verse/1:1/roots -> verse_id = 1:1
            path_part = self.path.replace('/api/db/verse/', '').replace('/roots', '')
            verse_id = urllib.parse.unquote(path_part)
            quran_db.update_verse_roots(verse_id, body['roots'], user=session['username'])
            log_crud.info('Ayet kokleri guncellendi', verse_id=verse_id, user=session['username'],
                          root_count=len(body['roots']))
            self._json_response({'ok': True, 'verse_id': verse_id})
        except ValueError as e:
            self._json_response({'error': str(e)}, 400)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_update_root(self):
        """Kok bilgisi guncelleme (admin only)."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] != 'admin':
            self._json_response({'error': 'Sadece admin kok duzenleyebilir'}, 403)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        body = self._read_body()
        if not body:
            self._json_response({'error': 'Gecersiz istek'}, 400)
            return
        try:
            root_key = urllib.parse.unquote(self.path.split('/api/db/root/')[-1])
            ok = quran_db.update_root(
                root_key,
                meaning_tr=body.get('meaning_tr'),
                meaning_ar=body.get('meaning_ar'),
                pronunciation=body.get('pronunciation'),
                user=session['username']
            )
            if not ok:
                self._json_response({'error': 'Kok bulunamadi veya degisiklik yok'}, 404)
                return
            log_crud.info('Kok guncellendi', root=root_key, user=session['username'])
            self._json_response({'ok': True, 'root': root_key})
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_add_root(self):
        """Yeni kok ekleme (admin only)."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] != 'admin':
            self._json_response({'error': 'Sadece admin kok ekleyebilir'}, 403)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        body = self._read_body()
        if not body or 'root' not in body:
            self._json_response({'error': 'root alani gerekli'}, 400)
            return
        try:
            quran_db.add_root(
                body['root'],
                meaning_tr=body.get('meaning_tr', ''),
                meaning_ar=body.get('meaning_ar', ''),
                pronunciation=body.get('pronunciation', ''),
                user=session['username']
            )
            log_crud.info('Yeni kok eklendi', root=body['root'], user=session['username'])
            self._json_response({'ok': True, 'root': body['root']}, 201)
        except ValueError as e:
            self._json_response({'error': str(e)}, 409)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _db_delete_root(self):
        """Kok silme (admin only, FK kontrollu)."""
        session = _get_session(self.headers)
        if not session:
            self._json_response({'error': 'Yetkisiz'}, 401)
            return
        if session['role'] != 'admin':
            self._json_response({'error': 'Sadece admin kok silebilir'}, 403)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            root_key = urllib.parse.unquote(self.path.split('/api/db/root/')[-1])
            quran_db.delete_root(root_key, user=session['username'])
            log_crud.info('Kok silindi', root=root_key, user=session['username'])
            self._json_response({'ok': True, 'root': root_key})
        except ValueError as e:
            self._json_response({'error': str(e)}, 400)
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    # --- Sync Management API Endpoints ---

    def _sync_status(self):
        """Sync durumu: DB boyutu, son yedek, son sync zamani."""
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        if not _HAS_DB:
            self._json_response({'error': 'SQLite modulu yuklu degil'}, 503)
            return
        try:
            from db_schema import DB_PATH as _dbp
            db_size = os.path.getsize(_dbp) if os.path.exists(_dbp) else 0
            # Yedek dizini
            backup_dir = os.path.join(os.path.dirname(_dbp), 'backups')
            backups = []
            if os.path.isdir(backup_dir):
                for f in sorted(os.listdir(backup_dir), reverse=True):
                    if f.endswith('.db'):
                        fp = os.path.join(backup_dir, f)
                        backups.append({
                            'name': f,
                            'size': os.path.getsize(fp),
                            'date': datetime.datetime.fromtimestamp(
                                os.path.getmtime(fp)).isoformat()
                        })
            # DB istatistikleri
            stats = quran_db.get_stats() if hasattr(quran_db, 'get_stats') else {}
            self._json_response({
                'db_path': _dbp,
                'db_size': db_size,
                'backups': backups[:10],
                'stats': stats,
                'has_sync': _HAS_SYNC,
                'surah_count': 114,
            })
        except Exception as e:
            log_system.error('Sync status hatasi', error=str(e))
            self._json_response({'error': str(e)}, 500)

    def _sync_list_backups(self):
        """Tum yedekleri listele."""
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        try:
            from db_schema import DB_PATH as _dbp
            backup_dir = os.path.join(os.path.dirname(_dbp), 'backups')
            backups = []
            if os.path.isdir(backup_dir):
                for f in sorted(os.listdir(backup_dir), reverse=True):
                    if f.endswith('.db'):
                        fp = os.path.join(backup_dir, f)
                        backups.append({
                            'name': f,
                            'size': os.path.getsize(fp),
                            'date': datetime.datetime.fromtimestamp(
                                os.path.getmtime(fp)).isoformat()
                        })
            self._json_response({'backups': backups})
        except Exception as e:
            self._json_response({'error': str(e)}, 500)

    def _sync_backup(self):
        """DB yedegi olustur."""
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        try:
            from db_schema import DB_PATH as _dbp
            backup_dir = os.path.join(os.path.dirname(_dbp), 'backups')
            os.makedirs(backup_dir, exist_ok=True)
            ts = datetime.datetime.now().strftime('%Y%m%d_%H%M%S')
            backup_name = f'quran_backup_{ts}.db'
            backup_path = os.path.join(backup_dir, backup_name)
            if not _HAS_DB:
                raise RuntimeError('Veritabani modulu yuklu degil')
            quran_db.backup_db(backup_path)
            size = os.path.getsize(backup_path)
            log_system.info('DB yedegi olusturuldu', user=session['username'],
                            backup=backup_name, size=size)
            self._json_response({
                'ok': True,
                'backup': backup_name,
                'size': size,
                'date': datetime.datetime.now().isoformat()
            })
        except Exception as e:
            log_system.error('DB yedek hatasi', error=str(e))
            self._json_response({'error': str(e)}, 500)

    def _sync_scan(self):
        """Tek sure veya sure araligi icin site ile DB karsilastirmasi.
        POST body: {sure_no: int} veya {start: int, end: int}"""
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        if not _HAS_SYNC:
            self._json_response({'error': 'sync_check modulu yuklu degil'}, 503)
            return
        body = self._read_body()
        if not body:
            self._json_response({'error': 'sure_no gerekli'}, 400)
            return
        try:
            sure_no = int(body.get('sure_no', 0))
            if sure_no < 1 or sure_no > 114:
                self._json_response({'error': 'Gecersiz sure numarasi'}, 400)
                return
            slug = _sync_mod.SURAH_SLUGS.get(sure_no, '?')
            expected = _sync_mod.SURAH_VERSE_COUNTS.get(sure_no, 0)
            # Sayfayi siteden cek
            html = _sync_mod.fetch_surah_page(sure_no)
            if not html:
                self._json_response({
                    'sure_no': sure_no, 'slug': slug, 'expected': expected,
                    'status': 'error', 'error': 'Sayfa alinamadi',
                    'diffs': [], 'fixes': []
                })
                return
            site_verses = _sync_mod.parse_surah_page(html, sure_no)
            if site_verses is None:
                self._json_response({
                    'sure_no': sure_no, 'slug': slug, 'expected': expected,
                    'status': 'error', 'error': 'HTML parse hatasi',
                    'diffs': [], 'fixes': []
                })
                return
            db = _sync_mod.get_db()
            diffs, fixes, skipped = _sync_mod.compare_surah(db, sure_no, site_verses)
            db.close()
            # Fark turlerine gore grupla
            type_counts = {}
            for d in diffs:
                tp = d.get('type', 'DIGER')
                type_counts[tp] = type_counts.get(tp, 0) + 1
            # Parse metodu bilgisi
            parse_method = getattr(_sync_mod, '_last_parse_method', 'builtin')
            self._json_response({
                'sure_no': sure_no, 'slug': slug, 'expected': expected,
                'site_count': len(site_verses),
                'status': 'ok',
                'diff_count': len(diffs),
                'fix_count': len(fixes),
                'skipped_count': len(skipped),
                'type_counts': type_counts,
                'parse_method': parse_method,
                'diffs': diffs[:50],
                'fixes': [{'id': f['id'], 'fields': [k for k in f if k != 'id']}
                          for f in fixes],
                'skipped': skipped[:20],
            })
        except Exception as e:
            log_system.error('Sync scan hatasi', error=str(e))
            self._json_response({'error': str(e)}, 500)

    def _sync_fix(self):
        """Bulunan farkliliklari DB'ye uygula.
        POST body: {sure_no: int} — tek sure icin fix uygular."""
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        if not _HAS_SYNC:
            self._json_response({'error': 'sync_check modulu yuklu degil'}, 503)
            return
        body = self._read_body()
        if not body:
            self._json_response({'error': 'sure_no gerekli'}, 400)
            return
        try:
            sure_no = int(body.get('sure_no', 0))
            if sure_no < 1 or sure_no > 114:
                self._json_response({'error': 'Gecersiz sure numarasi'}, 400)
                return
            slug = _sync_mod.SURAH_SLUGS.get(sure_no, '?')
            # Sayfayi siteden cek ve karsilastir
            html = _sync_mod.fetch_surah_page(sure_no)
            if not html:
                self._json_response({'error': f'Sure {sure_no} sayfasi alinamadi'}, 502)
                return
            site_verses = _sync_mod.parse_surah_page(html, sure_no)
            if site_verses is None:
                self._json_response({'error': f'Sure {sure_no} parse hatasi'}, 502)
                return
            db = _sync_mod.get_db()
            diffs, fixes, skipped = _sync_mod.compare_surah(db, sure_no, site_verses)
            if not fixes:
                db.close()
                self._json_response({'ok': True, 'sure_no': sure_no, 'updated': 0,
                                      'skipped_count': len(skipped),
                                      'message': 'Duzeltilecek fark yok'})
                return
            updated = _sync_mod.apply_fixes(db, fixes)
            db.close()
            log_system.info('Sync fix uygulandi', user=session['username'],
                            sure_no=sure_no, slug=slug, updated=updated,
                            diffs=len(diffs), skipped=len(skipped))
            self._json_response({
                'ok': True, 'sure_no': sure_no, 'slug': slug,
                'updated': updated, 'diff_count': len(diffs),
                'skipped_count': len(skipped)
            })
        except Exception as e:
            log_system.error('Sync fix hatasi', error=str(e))
            self._json_response({'error': str(e)}, 500)

    def _db_list_overrides(self):
        """Tum local override'lari listele. GET /api/db/overrides"""
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        try:
            result = _db.get_all_overrides()
            self._json_response({'ok': True, 'overrides': result, 'total': len(result)})
        except Exception as e:
            log_system.error('Override listeleme hatasi', error=str(e))
            self._json_response({'error': str(e)}, 500)

    def _db_set_override(self):
        """Override set/clear. POST /api/db/override
        Body: {verse_id: str, field: str, action: 'set'|'clear'}"""
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        body = self._read_body()
        if not body:
            self._json_response({'error': 'Gecersiz istek'}, 400)
            return
        verse_id = body.get('verse_id', '')
        field = body.get('field', '')
        action = body.get('action', 'set')
        if not verse_id or not field:
            self._json_response({'error': 'verse_id ve field gerekli'}, 400)
            return
        if field not in ('ayet', 'meal', 'dipnot', 'tefsir_popup'):
            self._json_response({'error': 'Gecersiz alan: ' + field}, 400)
            return
        try:
            if action == 'clear':
                ok = _db.clear_local_override(verse_id, field, user=session['username'])
            else:
                ok = _db.set_local_override(verse_id, field, user=session['username'])
            if ok:
                log_system.info('Override ' + action, user=session['username'],
                                verse_id=verse_id, field=field)
                self._json_response({'ok': True, 'verse_id': verse_id, 'field': field, 'action': action})
            else:
                self._json_response({'error': 'Ayet bulunamadi'}, 404)
        except Exception as e:
            log_system.error('Override hatasi', error=str(e))
            self._json_response({'error': str(e)}, 500)

    def _sync_notify(self):
        """Sync tamamlandi bildirimini tum client'lara gonder."""
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        body = self._read_body() or {}
        if getattr(self, '_body_rejected', False):
            return
        message = body.get('message', 'Veritabani guncellendi')
        total_fixes = body.get('total_fixes', 0)
        try:
            ws_server.broadcast(json.dumps({
                'type': 'db_sync',
                'username': session['username'],
                'message': message,
                'total_fixes': total_fixes,
                'timestamp': datetime.datetime.now().isoformat()
            }))
            log_system.info('Sync bildirimi gonderildi', user=session['username'],
                            total_fixes=total_fixes)
            self._json_response({'ok': True, 'notified': len(ws_server.online_users())})
        except Exception as e:
            log_system.error('Sync bildirim hatasi', error=str(e))
            self._json_response({'error': str(e)}, 500)

    def _sync_set_ai_key(self):
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        body = self._read_body()
        if not body or not body.get('api_key'):
            self._json_response({'error': 'api_key gerekli'}, 400)
            return
        api_key = body['api_key']
        model = body.get('model', None)
        if _HAS_SYNC and hasattr(_sync_mod, 'set_ai_key'):
            _sync_mod.set_ai_key(api_key, model)
            log_system.info('Sync AI key ayarlandi', user=session['username'])
            self._json_response({'ok': True})
        else:
            self._json_response({'error': 'AI modulu yuklu degil'}, 503)

    def _sync_ai_key_test(self):
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        body = self._read_body()
        if not body or not body.get('api_key'):
            self._json_response({'error': 'api_key gerekli'}, 400)
            return
        if not _HAS_AI_PARSER:
            self._json_response({'error': 'ai_parser modulu yuklu degil'}, 503)
            return
        try:
            parser = AIParser(body['api_key'])
            result = parser.test_key()
            self._json_response(result)
        except Exception as e:
            err_msg = str(e)
            # API key'i hata mesajindan temizle
            if body.get('api_key'):
                err_msg = err_msg.replace(body['api_key'], _mask_key(body['api_key']))
            self._json_response({'ok': False, 'error': err_msg})

    def _sync_parser_status(self):
        session = _get_session(self.headers)
        if not session or session['role'] != 'admin':
            self._json_response({'error': 'Yetkisiz'}, 403)
            return
        if _HAS_AI_PARSER and _ai_parser_status:
            self._json_response(_ai_parser_status())
        else:
            self._json_response({'exists': False, 'ai_available': False})

    def log_message(self, format, *args):
        log_system.debug('HTTP', request=format % args if args else format)

class _ThreadingServer(socketserver.ThreadingMixIn, socketserver.TCPServer):
    daemon_threads = True


def _build_update_toast_js(info):
    """Güncelleme bildirimi için JS kodu oluştur"""
    data = json.dumps({
        'name': info.get('msi_name', 'update.msi'),
        'current': info['current'],
        'latest': info['latest'],
        'size': info.get('msi_size', 0)
    })
    return """(function() {
    var d = """ + data + """;
    window._sgxUpdate = d;
    var c = document.getElementById('toast-container');
    if (!c || document.getElementById('update-toast')) return;
    var t = document.createElement('div');
    t.id = 'update-toast';
    t.style.cssText = 'pointer-events:auto;background:rgba(0,15,30,0.97);border:1px solid #22c55e;border-radius:16px;padding:18px 22px;min-width:300px;backdrop-filter:blur(20px);box-shadow:0 20px 60px rgba(0,0,0,0.7);';
    var sizeMB = d.size > 0 ? ' \u00b7 ' + (d.size / 1024 / 1024).toFixed(1) + ' MB' : '';
    var h = document.createElement('div');
    h.style.cssText = 'display:flex;align-items:center;gap:10px;margin-bottom:12px;';
    h.innerHTML = '<span style="font-size:22px">\ud83d\ude80</span><div><div style="font-size:11px;font-weight:900;color:#22c55e;text-transform:uppercase;letter-spacing:0.12em">G\u00fcncelleme Mevcut</div><div style="font-size:10px;color:#64748b;margin-top:2px">v' + d.current + ' \u2192 v' + d.latest + sizeMB + '</div></div>';
    t.appendChild(h);
    var btns = document.createElement('div');
    btns.style.cssText = 'display:flex;gap:8px;';
    var ubtn = document.createElement('button');
    ubtn.textContent = 'G\u00fcncelle';
    ubtn.style.cssText = 'flex:1;padding:8px 12px;border-radius:10px;border:1px solid #22c55e;background:rgba(34,197,94,0.15);color:#22c55e;font-size:11px;font-weight:700;cursor:pointer;';
    ubtn.onclick = function() { ubtn.textContent = '\u23f3 \u0130ndiriliyor...'; ubtn.disabled = true; window.pywebview.api.do_update().then(function(r) { if (r && r.error) { ubtn.textContent = 'Hata: ' + r.error; } }); };
    btns.appendChild(ubtn);
    var dbtn = document.createElement('button');
    dbtn.textContent = 'Sonra';
    dbtn.style.cssText = 'padding:8px 12px;border-radius:10px;border:1px solid rgba(255,255,255,0.1);background:rgba(255,255,255,0.05);color:#64748b;font-size:11px;cursor:pointer;';
    dbtn.onclick = function() { t.remove(); };
    btns.appendChild(dbtn);
    t.appendChild(btns);
    c.appendChild(t);
})();"""


def _start_update_check(win):
    """Arka planda güncelleme kontrolü yap ve varsa toast göster"""
    if not updater or not getattr(sys, 'frozen', False):
        return

    def _check():
        time.sleep(5)
        try:
            info = updater.check_for_update(RUN_MODE)
            _set_pending_update(info)
            if info.get('available') and info.get('sha256'):
                win.evaluate_js(_build_update_toast_js(info))
        except Exception:
            pass

    threading.Thread(target=_check, daemon=True).start()


_server_ready = threading.Event()   # sunucu denemesi bitti (basarili ya da degil)
_server_ok = threading.Event()      # HTTP portu bu surece baglandi


def sunucuyu_baslat():
    """Arka planda sessiz bir sunucu başlatır"""
    global PORT, WS_PORT
    # SQLite veritabanini baslat
    if _HAS_DB:
        try:
            quran_db.get_db()
            log_system.info('SQLite veritabani baslatildi')
        except Exception as e:
            log_system.error('SQLite baslatilamadi, JSON fallback aktif', error=str(e))
    # Windows'ta SO_REUSEADDR baska bir surecin kullandigi portu da
    # paylastirir; orada kapali tutulur.
    _ThreadingServer.allow_reuse_address = os.name != 'nt'
    httpd = None
    candidates = range(PORT, PORT + 20) if AUTO_PORT else [PORT]
    for port in candidates:
        try:
            httpd = _ThreadingServer((HOST, port), ProjeHandler)
            PORT = port
            break
        except OSError:
            continue
    if httpd is None:
        log_system.error('HTTP port kullanimda', port=PORT)
        _server_ready.set()   # _server_ok bos kalir: pencere acilmaz
        return
    if AUTO_PORT:
        WS_PORT = _find_free_port(HOST, PORT + 1)
    ws_thread = threading.Thread(
        target=ws_server.start, args=(HOST, WS_PORT), daemon=True
    )
    ws_thread.start()
    _server_ok.set()
    _server_ready.set()
    try:
        with httpd:
            ip = get_local_ip()
            _load_users()
            log_system.info('HTTP sunucu baslatildi', url=f'http://127.0.0.1:{PORT}', network=f'http://{ip}:{PORT}')
            httpd.serve_forever()
    except OSError:
        log_system.error('HTTP port kullanimda', port=PORT)
    finally:
        if _HAS_DB:
            try:
                quran_db.close_db()
                log_system.info('SQLite veritabani kapatildi')
            except Exception:
                pass

if __name__ == '__main__':
    def _get_besmele_path():
        """Kullanicinin secili diline gore besmele WAV dosyasini belirle"""
        try:
            pref_path = os.path.join(ROOT_DIR, 'locales', '.last_lang')
            if os.path.exists(pref_path):
                with open(pref_path, 'r', encoding='utf-8') as f:
                    code = f.read().strip()
                if code and code != 'TR-tr':
                    lang = code.split('-')[0].lower()
                    lang_file = os.path.join(ROOT_DIR, 'locales', f'besmele_{lang}.wav')
                    if os.path.exists(lang_file):
                        return lang_file
        except Exception:
            pass
        return os.path.join(ROOT_DIR, 'besmele.wav')

    def _set_window_icon(win):
        """Win32 API ile pencere ikonunu ayarla"""
        try:
            import ctypes
            from ctypes import wintypes
            ico_path = os.path.join(BASE_DIR, 'app_icon.ico')
            if not os.path.exists(ico_path):
                return
            user32 = ctypes.windll.user32
            WM_SETICON = 0x0080
            ICON_SMALL = 0
            ICON_BIG = 1
            IMAGE_ICON = 1
            LR_LOADFROMFILE = 0x0010
            LR_DEFAULTSIZE = 0x0040
            hicon_big = user32.LoadImageW(0, ico_path, IMAGE_ICON, 0, 0, LR_LOADFROMFILE | LR_DEFAULTSIZE)
            hicon_small = user32.LoadImageW(0, ico_path, IMAGE_ICON, 16, 16, LR_LOADFROMFILE)
            hwnd = user32.FindWindowW(None, win.title)
            if hwnd:
                user32.SendMessageW(hwnd, WM_SETICON, ICON_BIG, hicon_big)
                user32.SendMessageW(hwnd, WM_SETICON, ICON_SMALL, hicon_small)
        except Exception:
            pass

    if RUN_MODE == 'client':
        # --- CLIENT MODU: Sunucu başlatılmaz, uzak sunucuya bağlanılır ---
        _target_url = f'http://{SERVER_IP}:{SERVER_PORT}/index.html'
        log_system.info('Client modu baslatildi', url=_target_url)

        def on_closing():
            return True

        try:
            api_bridge = ApiKeyBridge()
            window = webview.create_window(
                title="Kur'an-ı Kerim Kök Atlası (Terminal)",
                url=_target_url,
                maximized=True,
                background_color='#000000',
                resizable=True,
                text_select=False,
                js_api=api_bridge
            )
            api_bridge._window = window
            window.events.closing += on_closing

            _besmele_wav = _get_besmele_path()
            _besmele_state = {'played': False}

            def on_loaded():
                if _besmele_state['played']:
                    return
                _besmele_state['played'] = True
                _set_window_icon(window)
                if os.path.exists(_besmele_wav):
                    try:
                        import winsound
                        winsound.PlaySound(
                            _besmele_wav,
                            winsound.SND_FILENAME | winsound.SND_ASYNC
                        )
                    except Exception:
                        pass
                _start_update_check(window)

            window.events.loaded += on_loaded
            webview.start(debug=False, storage_path=WEBVIEW_DATA_DIR, private_mode=False)
        except Exception as e:
            log_system.error('Client pencere hatasi', error=str(e))
    else:
        # --- SERVER MODU: Sunucuyu başlat ve yerel pencereyi aç ---
        t = threading.Thread(target=sunucuyu_baslat)
        t.daemon = True
        t.start()

        # Sunucu portu baglayana kadar bekle (eskiden sabit 1 sn uyku vardi
        # ve PORT degismeden okunabiliyordu).
        if not _server_ready.wait(timeout=60):
            # Ilk acilista buyuk veritabani hazirlanirken gecikebilir; port hatasi degil
            _server_ready.wait(timeout=120)
        if not _server_ok.is_set():
            # Port alinamadi: o portta baska bir surec olabilir, pencere ona
            # (kopruyle birlikte) acilmamali.
            log_system.error('Sunucu baslatilamadi, pencere acilmiyor', port=PORT)
            try:
                import ctypes
                ctypes.windll.user32.MessageBoxW(
                    0, f"Port {PORT} kullanımda. config.json'da başka bir port seçin "
                       "ya da \"auto_port\": true yapın.", "Sunucu başlatılamadı", 0x10)
            except Exception:
                print(f'Sunucu baslatilamadi: port {PORT} kullanimda', file=sys.stderr)
            sys.exit(1)

        def on_closing():
            """Pencere kapanırken temizlik"""
            return True

        try:
            api_bridge = ApiKeyBridge()
            window = webview.create_window(
                title="Kur'an-ı Kerim Kök Atlası",
                url=f'http://127.0.0.1:{PORT}/index.html',
                maximized=True,
                background_color='#000000',
                resizable=True,
                text_select=False,
                js_api=api_bridge
            )
            api_bridge._window = window
            window.events.closing += on_closing

            _besmele_wav = _get_besmele_path()
            _besmele_state = {'played': False}

            def on_loaded():
                """Pencere yüklendikten sonra besmele sesini tetikle (tek sefer)"""
                if _besmele_state['played']:
                    return
                _besmele_state['played'] = True
                _set_window_icon(window)
                if os.path.exists(_besmele_wav):
                    try:
                        import winsound
                        winsound.PlaySound(
                            _besmele_wav,
                            winsound.SND_FILENAME | winsound.SND_ASYNC
                        )
                    except Exception:
                        pass
                _start_update_check(window)
                _sync_env_key_to_stores(window)

            window.events.loaded += on_loaded
            webview.start(debug=False, storage_path=WEBVIEW_DATA_DIR, private_mode=False)
        except Exception as e:
            log_system.error('Server pencere hatasi', error=str(e))
