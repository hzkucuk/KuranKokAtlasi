"""Test ortami: pywebview olmadan desktop_app'i ice aktarir, kullanici
verisini gecici klasorlere yonlendirir ve sunucuyu rastgele bir portta acar."""
import json
import os
import sys
import threading
import types
import urllib.error
import urllib.request

import pytest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'DataEngine'))
sys.modules.setdefault('webview', types.ModuleType('webview'))


@pytest.fixture
def app(tmp_path, monkeypatch):
    import desktop_app
    for name in ('datasets', 'notes', 'webview_data', 'Frontend/locales'):
        (tmp_path / name).mkdir(parents=True, exist_ok=True)
    monkeypatch.setattr(desktop_app, 'DATASETS_DIR', str(tmp_path / 'datasets'))
    monkeypatch.setattr(desktop_app, 'NOTES_DIR', str(tmp_path / 'notes'))
    monkeypatch.setattr(desktop_app, 'ROOT_DIR', str(tmp_path / 'Frontend'))
    monkeypatch.setattr(desktop_app, 'USERS_FILE', str(tmp_path / 'webview_data' / 'users.json'))
    monkeypatch.setattr(desktop_app, 'KEYS_FILE', str(tmp_path / 'webview_data' / '.api_keys'))
    desktop_app._sessions.clear()
    desktop_app._login_fails.clear()
    return desktop_app


@pytest.fixture
def server(app):
    httpd = app._ThreadingServer(('127.0.0.1', 0), app.ProjeHandler)
    t = threading.Thread(target=httpd.serve_forever, daemon=True)
    t.start()
    base = f'http://127.0.0.1:{httpd.server_address[1]}'
    yield base
    httpd.shutdown()
    httpd.server_close()


def call(base, method, path, data=None, token=None, raw_path=False):
    """(durum kodu, govde) dondurur; govde JSON ise sozluk."""
    headers = {'Content-Type': 'application/json'}
    if token:
        headers['Authorization'] = f'Bearer {token}'
    body = json.dumps(data).encode() if data is not None else None
    req = urllib.request.Request(base + path, data=body, method=method, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            code, raw = r.status, r.read()
    except urllib.error.HTTPError as e:
        code, raw = e.code, e.read()
    try:
        return code, json.loads(raw)
    except ValueError:
        return code, raw


def login(base, user='admin', pw='admin123'):
    code, body = call(base, 'POST', '/api/auth/login', {'username': user, 'password': pw})
    assert code == 200, body
    return body
