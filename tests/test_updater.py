import pytest

import updater

GOOD = 'https://github.com/hzkucuk/SemantikGalaksi/releases/download/v1.5.1/SemantikGalaksi-1.5.1-server-win64.msi'


def test_parse_checksums():
    h = 'a' * 64
    sums = updater._parse_checksums(f'{h}  SemantikGalaksi-1.5.1-server-win64.msi\nbozuk satir\n')
    assert sums == {'SemantikGalaksi-1.5.1-server-win64.msi': h}


@pytest.mark.parametrize('url,name,sha', [
    ('https://evil.example/x.msi', 'SemantikGalaksi-1.5.1-server-win64.msi', 'a' * 64),
    (GOOD, '..\\..\\evil.msi', 'a' * 64),
    (GOOD, 'SemantikGalaksi-1.5.1-server-win64.msi" & calc & ".msi', 'a' * 64),
    (GOOD, 'SemantikGalaksi-1.5.1-server-win64.msi', ''),
])
def test_install_rejects_untrusted_input(url, name, sha, monkeypatch):
    monkeypatch.setattr(updater, 'create_backup', lambda: pytest.fail('yedek alinmamali'))
    with pytest.raises(ValueError):
        updater.download_and_install({'msi_url': url, 'msi_name': name, 'sha256': sha})


def test_bridge_ignores_page_supplied_url(app, monkeypatch):
    calls = []
    monkeypatch.setattr(app.updater, 'download_and_install', lambda info: calls.append(info))
    app._set_pending_update({})
    r = app.ApiKeyBridge().do_update('https://evil.example/x.msi', 'x.msi')
    assert r == {'error': 'Bekleyen güncelleme yok'} and not calls
