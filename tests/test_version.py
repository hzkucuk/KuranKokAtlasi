"""Surum numarasi tek kaynaktan (VERSION) gelir; diger yerler ona uymali."""
import os
import re

ROOT = os.path.join(os.path.dirname(__file__), '..')


def _read(rel):
    with open(os.path.join(ROOT, rel), encoding='utf-8-sig') as f:
        return f.read()


def test_versions_match():
    v = _read('VERSION').strip()
    assert re.fullmatch(r'\d+\.\d+\.\d+', v)
    assert f"APP_VERSION = '{v}';" in _read('Frontend/js/state.js')
    assert f'-{v}-' in _read('README.md')[:2000]   # surum rozeti
    first = re.search(r'^## \[([\d.]+)\]', _read('CHANGELOG.md'), re.M)
    assert first and first.group(1) == v
