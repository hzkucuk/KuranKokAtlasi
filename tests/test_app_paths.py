"""Eski adla kurulmus surumun veri klasoru yeni ada tasinmali, veri kaybolmamali."""
import importlib
import os


def _fresh(monkeypatch, tmp_path):
    import app_paths
    importlib.reload(app_paths)
    monkeypatch.setenv('APPDATA', str(tmp_path))
    return app_paths


def test_legacy_folder_is_renamed(monkeypatch, tmp_path):
    old = tmp_path / 'SemantikGalaksi'
    (old / 'notes').mkdir(parents=True)
    (old / 'notes' / 'admin.json').write_text('{"n":1}', encoding='utf-8')
    ap = _fresh(monkeypatch, tmp_path)
    d = ap.appdata_dir()
    assert d == str(tmp_path / 'KuranKokAtlasi')
    assert (tmp_path / 'KuranKokAtlasi' / 'notes' / 'admin.json').read_text(encoding='utf-8') == '{"n":1}'
    assert not old.exists()


def test_new_folder_wins_and_legacy_untouched(monkeypatch, tmp_path):
    (tmp_path / 'KuranKokAtlasi').mkdir()
    (tmp_path / 'SemantikGalaksi').mkdir()
    ap = _fresh(monkeypatch, tmp_path)
    assert ap.appdata_dir() == str(tmp_path / 'KuranKokAtlasi')
    assert (tmp_path / 'SemantikGalaksi').exists()


def test_rename_failure_keeps_legacy(monkeypatch, tmp_path):
    (tmp_path / 'SemantikGalaksi').mkdir()
    ap = _fresh(monkeypatch, tmp_path)
    def boom(*a):
        raise OSError('kullanimda')
    monkeypatch.setattr(os, 'rename', boom)
    assert ap.appdata_dir() == str(tmp_path / 'SemantikGalaksi')
