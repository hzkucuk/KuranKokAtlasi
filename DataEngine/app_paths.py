"""Kur'an-ı Kerim Kök Atlası — kullanici veri klasoru.

Kurulu (frozen) uygulama verisini %APPDATA%/KuranKokAtlasi altinda tutar.
Eski adla (%APPDATA%/SemantikGalaksi) kurulmus bir surumden gelen kullanicinin
klasoru ilk acilista yeni ada tasinir; tasinamazsa eski klasor kullanilmaya
devam eder, veri kaybolmaz.
"""
import os
import sys
import threading

APP_DIR_NAME = 'KuranKokAtlasi'
LEGACY_DIR_NAME = 'SemantikGalaksi'

_lock = threading.Lock()
_cached = None


def is_frozen():
    return bool(getattr(sys, 'frozen', False))


def appdata_dir():
    """Frozen modda kullanicinin yazilabilir veri klasoru (olusturulmus olarak)."""
    global _cached
    with _lock:
        if _cached:
            return _cached
        base = os.environ.get('APPDATA', os.path.expanduser('~'))
        new = os.path.join(base, APP_DIR_NAME)
        old = os.path.join(base, LEGACY_DIR_NAME)
        if not os.path.exists(new) and os.path.isdir(old):
            try:
                os.rename(old, new)
            except OSError:
                new = old   # baska bir surec kullaniyor olabilir: eskisiyle devam
        os.makedirs(new, exist_ok=True)
        _cached = new
        return new
