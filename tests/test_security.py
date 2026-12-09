import os
import json
import hashlib

from conftest import call, login


# --- dosya adi denetimi -------------------------------------------------------

def test_safe_name_rejects_paths(app):
    for bad in ['../x.json', '..\\x.json', 'a/b.json', '/etc/passwd', '.hidden.json',
                'x.txt', '', 'a\x00.json', 'webview_data/users.json']:
        assert app._safe_name(bad) is None, bad
    assert app._safe_name('quran_data_düzenlenmiş.json') == 'quran_data_düzenlenmiş.json'


def test_safe_join_stays_inside(app, tmp_path):
    base = tmp_path / 'datasets'
    assert app._safe_join(str(base), 'ok.json') == str((base / 'ok.json').resolve())
    assert app._safe_join(str(base), '../users.json') is None


def test_download_traversal_blocked(server, app, tmp_path):
    (tmp_path / 'webview_data' / 'secret.json').write_text('{"s":1}')
    tok = login(server)['token']
    for path in ['/api/download/..%2Fwebview_data%2Fsecret.json',
                 '/api/download/%2E%2E%2Fwebview_data%2Fsecret.json',
                 '/api/dataset/..%2Fwebview_data%2Fsecret.json',
                 '/api/locale/..%2F..%2Fwebview_data%2Fsecret.json']:
        code, _ = call(server, 'GET', path, token=tok)
        assert code in (400, 404), path


def test_save_dataset_cannot_escape(server, app, tmp_path):
    # varsayilan parola degismeden admin yalniz okuyabilir
    first = login(server)
    assert first['mustChangePassword'] is True and first['role'] == 'viewer'
    code, _ = call(server, 'POST', '/api/auth/change-password',
                   {'oldPassword': 'admin123', 'newPassword': 'yeni-parola-123'}, token=first['token'])
    assert code == 200
    tok = first['token']
    code, _ = call(server, 'POST', '/api/dataset/..%2Fwebview_data%2Fusers.json', {'x': 1}, token=tok)
    assert code == 400
    code, _ = call(server, 'POST', '/api/dataset/ok.json', {'nodes': []}, token=tok)
    assert code == 200
    assert (tmp_path / 'datasets' / 'ok.json').exists()
    code, _ = call(server, 'POST', '/api/dataset-rename',
                   {'oldName': 'ok.json', 'newName': '../moved.json'}, token=tok)
    assert code == 400


# --- kimlik dogrulama --------------------------------------------------------

def test_login_error_does_not_leak_user_existence(server):
    login(server)  # varsayilan admin olussun
    c1, b1 = call(server, 'POST', '/api/auth/login', {'username': 'yok', 'password': 'x'})
    c2, b2 = call(server, 'POST', '/api/auth/login', {'username': 'admin', 'password': 'yanlis'})
    assert c1 == c2 == 401 and b1 == b2


def test_login_rate_limited(server):
    login(server)
    codes = [call(server, 'POST', '/api/auth/login', {'username': 'admin', 'password': 'x'})[0]
             for _ in range(6)]
    assert codes[:5] == [401] * 5 and codes[5] == 429


def test_legacy_sha256_hash_upgraded(app, server):
    salt = 'abc'
    legacy = hashlib.sha256((salt + 'eski-parola-1').encode()).hexdigest()
    app._save_users([{'username': 'eski', 'password': legacy, 'salt': salt, 'role': 'editor'}])
    body = login(server, 'eski', 'eski-parola-1')
    assert body['role'] == 'editor' and body['mustChangePassword'] is False
    stored = app._load_users()[0]['password']
    assert stored.startswith('scrypt$')
    login(server, 'eski', 'eski-parola-1')


def test_weak_new_password_rejected(server):
    tok = login(server)['token']
    code, _ = call(server, 'POST', '/api/auth/change-password',
                   {'oldPassword': 'admin123', 'newPassword': 'kisa'}, token=tok)
    assert code == 400


def test_session_expires(app, server):
    tok = login(server)['token']
    app._sessions[tok]['last_seen'] -= app.SESSION_TTL + 1
    code, _ = call(server, 'GET', '/api/auth/me', token=tok)
    assert code == 401


def test_no_wildcard_cors(server):
    import urllib.error
    import urllib.request
    try:
        urllib.request.urlopen(server + '/api/auth/me')
    except urllib.error.HTTPError as e:
        assert e.code == 401
        assert 'Access-Control-Allow-Origin' not in e.headers


def test_default_host_is_loopback(app, monkeypatch, tmp_path):
    monkeypatch.setattr(app, 'CONFIG_FILE', str(tmp_path / 'yok.json'))
    monkeypatch.delenv('SGX_HOST', raising=False)
    monkeypatch.setattr('sys.argv', ['x'])
    assert app._load_config()['host'] == '127.0.0.1'


def test_default_password_refused_from_network(app, server, monkeypatch):
    from conftest import call
    monkeypatch.setattr(app, '_is_loopback', lambda addr: False)
    code, body = call(server, 'POST', '/api/auth/login', {'username': 'admin', 'password': 'admin123'})
    assert code == 403


def test_bad_host_header_rejected(server):
    import http.client
    host, port = server.replace('http://', '').split(':')
    c = http.client.HTTPConnection(host, int(port), timeout=5)
    c.request('GET', '/api/auth/me', headers={'Host': 'evil.example:8080'})
    assert c.getresponse().status == 421


def test_password_change_revokes_other_sessions(server):
    from conftest import call, login
    a = login(server)['token']
    b = login(server)['token']
    code, _ = call(server, 'POST', '/api/auth/change-password',
                   {'oldPassword': 'admin123', 'newPassword': 'yeni-parola-123'}, token=a)
    assert code == 200
    assert call(server, 'GET', '/api/auth/me', token=b)[0] == 401
    me = call(server, 'GET', '/api/auth/me', token=a)[1]
    assert me['role'] == 'admin' and me['mustChangePassword'] is False


def test_windows_reserved_and_nfd_names(app):
    import unicodedata
    assert app._safe_name('CON.json') is None and app._safe_name('com1.json') is None
    nfd = unicodedata.normalize('NFD', 'düzenlenmiş.json')
    assert app._safe_name(nfd) == unicodedata.normalize('NFC', nfd)


def test_large_json_is_gzipped(app, server, monkeypatch, tmp_path):
    import gzip as _gz
    import json as _json
    import urllib.request
    # Gercek quran.db'ye dokunmamak icin gecici kopya kullanilir.
    import shutil
    import db as quran_db
    import db_schema
    tmp_db = str(tmp_path / 'quran.db')
    shutil.copy2(db_schema.DB_PATH, tmp_db)
    monkeypatch.setattr(db_schema, 'DB_PATH', tmp_db)
    monkeypatch.setattr(quran_db, 'DB_PATH', tmp_db)
    monkeypatch.setattr(db_schema.get_connection, '__defaults__', (tmp_db,))
    monkeypatch.setattr(quran_db, '_local', __import__('threading').local())
    monkeypatch.setattr(quran_db, '_schema_ready', False)
    monkeypatch.setattr(app, '_HAS_DB', True)
    tok = login(server)['token']
    req = urllib.request.Request(server + '/api/db/data',
                                 headers={'Authorization': f'Bearer {tok}', 'Accept-Encoding': 'gzip'})
    with urllib.request.urlopen(req, timeout=30) as r:
        assert r.headers.get('Content-Encoding') == 'gzip'
        data = _json.loads(_gz.decompress(r.read()))
    assert len(data['nodes']) == 6236


def test_unknown_routes_answer_404(server):
    tok = login(server)['token']
    for method in ('POST', 'PUT', 'DELETE'):
        code, _ = call(server, method, '/api/yok-boyle-bir-yol', {'a': 1}, token=tok)
        assert code == 404, method


def test_oversized_body_rejected(server):
    import http.client
    host, port = server.replace('http://', '').split(':')
    c = http.client.HTTPConnection(host, int(port), timeout=5)
    c.putrequest('POST', '/api/auth/login')
    c.putheader('Host', f'{host}:{port}')
    c.putheader('Content-Type', 'application/json')
    c.putheader('Content-Length', str(10 ** 10))
    c.endheaders()
    assert c.getresponse().status == 413


def test_cache_sees_other_connection_commits(tmp_path, monkeypatch):
    """Onbellek, baska bir baglantinin commit'ini PRAGMA data_version ile gormeli."""
    import shutil, sqlite3, threading
    import db as quran_db
    import db_schema
    src = os.path.join(os.path.dirname(__file__), '..', 'DataEngine', 'quran.db')
    dbp = tmp_path / 'quran.db'
    shutil.copy(src, dbp)
    monkeypatch.setattr(db_schema, 'DB_PATH', str(dbp))
    monkeypatch.setattr(quran_db, 'DB_PATH', str(dbp), raising=False)
    monkeypatch.setattr(quran_db, '_local', threading.local())
    monkeypatch.setattr(quran_db, '_schema_ready', False)
    monkeypatch.setattr(quran_db, '_watcher', None)
    monkeypatch.setattr(quran_db, '_full_cache', {})
    calls = []
    def builder(conn):
        calls.append(1)
        return len(calls)
    assert quran_db._cached('t', builder, None) == 1
    assert quran_db._cached('t', builder, None) == 1          # ayni durum: onbellekten
    other = sqlite3.connect(str(dbp))
    other.execute('CREATE TABLE IF NOT EXISTS _t(x)')
    other.execute('INSERT INTO _t VALUES (1)')
    other.commit()
    other.close()
    assert quran_db._cached('t', builder, None) == 2          # commit sonrasi yeniden


def test_vendored_font_served(server):
    """Amiri yerel kopyadan, dogru turle verilir (cevrimdisi Besmele)."""
    import urllib.request
    import desktop_app
    css = os.path.join(os.path.dirname(__file__), '..', 'Frontend', 'vendor', 'fonts', 'amiri', 'amiri.css')
    assert 'amiri-400-arabic.woff2' in open(css, encoding='utf-8').read()
    assert desktop_app.ProjeHandler.extensions_map['.woff2'] == 'font/woff2'


def test_info_without_session_enables_desktop_mode(server):
    """Arayuz /api/info'yu oturumsuz cagirir (data-store.js _checkServer); 200 donmezse
    masaustu modu kapanir: giris ekrani, editor, notlar ve veri yuklemesi calismaz."""
    import urllib.request
    with urllib.request.urlopen(server + '/api/info', timeout=5) as r:
        assert r.status == 200
        info = json.loads(r.read())
    assert set(info) >= {'ip', 'port', 'wsPort', 'url'}
    assert info['wsPort'] == info['port'] + 1
