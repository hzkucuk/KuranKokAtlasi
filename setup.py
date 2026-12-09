# -*- coding: utf-8 -*-
"""
Kur'an-ı Kerim Kök Atlası — MSI Installer Build Script
===============================================
Kullanım:
    python setup.py bdist_msi

Bu script cx_Freeze kullanarak Windows MSI installer paketi oluşturur.
Python runtime, tüm bağımlılıklar ve Frontend dosyaları pakete dahil edilir.

Gereksinimler:
    pip install cx_Freeze
"""

import os
import sys
from cx_Freeze import setup, Executable

# ── Proje kök dizini ──────────────────────────────────────────────────
ROOT_DIR = os.path.dirname(os.path.abspath(__file__))
FRONTEND_DIR = os.path.join(ROOT_DIR, "Frontend")
DATAENGINE_DIR = os.path.join(ROOT_DIR, "DataEngine")

# ── Versiyon (tek kaynak: VERSION dosyası) ────────────────────────────
with open(os.path.join(ROOT_DIR, "VERSION"), encoding="utf-8") as _vf:
    APP_VERSION = _vf.read().strip()

# ── Build modu: server (varsayılan) veya client ──────────────────────
BUILD_MODE = os.environ.get("SG_BUILD_MODE", "server").lower()
IS_CLIENT = BUILD_MODE == "client"

# ── Frontend dosyalarını topla ────────────────────────────────────────
include_files = []

# Client modunda JSON veri dosyaları hariç tutulur (sunucudan alınır)
_client_exclude = {"quran_data.json", "quran_roots.json"}

# Frontend kök dosyaları
frontend_root_files = [
    "index.html", "quran_data.json", "quran_roots.json",
    "milkyway.jpg", "three.min.js", "OrbitControls.js",
    "tailwind.min.js", "besmele.wav",
]
for f in frontend_root_files:
    if IS_CLIENT and f in _client_exclude:
        continue
    src = os.path.join(FRONTEND_DIR, f)
    if os.path.exists(src):
        include_files.append((src, os.path.join("Frontend", f)))

# Frontend/js/ modülleri (20 dosya)
js_dir = os.path.join(FRONTEND_DIR, "js")
if os.path.isdir(js_dir):
    for f in os.listdir(js_dir):
        if f.endswith(".js"):
            include_files.append(
                (os.path.join(js_dir, f), os.path.join("Frontend", "js", f))
            )

# Frontend/vendor/ (yerel three.js eklentileri; alt klasorlerle birlikte)
vendor_dir = os.path.join(FRONTEND_DIR, "vendor")
for root, _dirs, files in os.walk(vendor_dir):
    for f in files:
        src = os.path.join(root, f)
        rel = os.path.relpath(src, FRONTEND_DIR)
        include_files.append((src, os.path.join("Frontend", rel)))

# Frontend/datasets/ dizini (boş bile olsa oluştur)
datasets_dir = os.path.join(FRONTEND_DIR, "datasets")
if os.path.isdir(datasets_dir):
    for f in os.listdir(datasets_dir):
        src = os.path.join(datasets_dir, f)
        if os.path.isfile(src):
            include_files.append(
                (src, os.path.join("Frontend", "datasets", f))
            )

# Frontend/locales/ dizini (i18n dil dosyaları)
locales_dir = os.path.join(FRONTEND_DIR, "locales")
if os.path.isdir(locales_dir):
    for f in os.listdir(locales_dir):
        src = os.path.join(locales_dir, f)
        if os.path.isfile(src):
            include_files.append(
                (src, os.path.join("Frontend", "locales", f))
            )

# Config dosyası
config_src = os.path.join(DATAENGINE_DIR, "config.json")
if os.path.exists(config_src):
    include_files.append((config_src, "config.json"))

# VERSION dosyası (auto-update sürüm karşılaştırması için)
version_src = os.path.join(ROOT_DIR, "VERSION")
if os.path.exists(version_src):
    include_files.append((version_src, "VERSION"))

# Veritabanı dosyası — sadece server modunda dahil et
if not IS_CLIENT:
    db_src = os.path.join(DATAENGINE_DIR, "quran.db")
    if os.path.exists(db_src):
        include_files.append((db_src, "quran.db"))

# Uygulama ikonu
icon_src = os.path.join(ROOT_DIR, "app_icon.ico")
if os.path.exists(icon_src):
    include_files.append((icon_src, "app_icon.ico"))

# AI Parser yardimci dosyalari (self-healing sync icin)
_ai_data_files = ["site_config.json", "quran-morphology.txt"]
for f in _ai_data_files:
    src = os.path.join(DATAENGINE_DIR, f)
    if os.path.exists(src):
        include_files.append((src, f))

# ── Build seçenekleri ─────────────────────────────────────────────────
# cx_Freeze'in updater modülünü bulabilmesi için DataEngine'i path'e ekle
sys.path.insert(0, DATAENGINE_DIR)

build_exe_options = {
    "packages": [
        "webview", "webview.platforms.edgechromium",
        "clr_loader", "pythonnet",
        "requests", "bs4", "dotenv", "aiohttp",
        "json", "hashlib", "http.server", "socketserver",
        "threading", "struct", "base64", "uuid",
        "winsound", "ctypes",
    ],
    "includes": [
        "webview",
        "updater",
        "app_paths",
        "sync_check",
        "ai_parser",
        "importlib.util",
    ],
    "excludes": [
        "tkinter", "unittest", "email", "xml.etree",
        "pydoc_data", "distutils", "setuptools",
        "numpy", "PIL", "Pillow", "pygments", "IPython",
        "PyInstaller", "prompt_toolkit", "jedi", "parso",
        "matplotlib", "scipy", "pandas", "notebook",
        "jupyter", "ipykernel", "ipywidgets",
    ],
    "include_files": include_files,
    "include_msvcr": True,
}

# ── MSI kısayol tanımları ─────────────────────────────────────────────
# MSI shortcut tablosu: (kısayol_adı, dizin, hedef, açıklama)
shortcut_table = [
    (
        "DesktopShortcut",           # Shortcut ID
        "DesktopFolder",             # Directory
        "Kuran Kok Atlasi",          # Name (ASCII: MSI kod sayfasi 1252'de 'ı' yok)
        "TARGETDIR",                 # Component
        "[TARGETDIR]KuranKokAtlasi.exe",  # Target
        None,                        # Arguments
        "Kur'an-ı Kerim Kök Atlası — 3D Görselleştirme",  # Description
        None,                        # Hotkey
        None,                        # Icon
        None,                        # IconIndex
        None,                        # ShowCmd
        "TARGETDIR",                 # WkDir
    ),
    (
        "StartMenuShortcut",
        "StartMenuFolder",
        "Kuran Kok Atlasi",
        "TARGETDIR",
        "[TARGETDIR]KuranKokAtlasi.exe",
        None,
        "Kur'an-ı Kerim Kök Atlası — 3D Görselleştirme",
        None,
        None,
        None,
        None,
        "TARGETDIR",
    ),
]

# Start Menu klasörü için dizin tanımı
directory_table = [
    ("StartMenuFolder", "TARGETDIR", "."),
]

# MSI özel veri tabloları
msi_data = {
    "Shortcut": shortcut_table,
    "Directory": directory_table,
}

# ── MSI seçenekleri ───────────────────────────────────────────────────
_mode_label = "Client" if IS_CLIENT else "Server"
_upgrade_code = (
    "{B2C3D4E5-F6A7-8901-BCDE-F12345678901}" if IS_CLIENT
    else "{A1B2C3D4-E5F6-7890-ABCD-EF1234567890}"
)

bdist_msi_options = {
    "add_to_path": False,
    "data": msi_data,
    "environment_variables": [],
    "upgrade_code": _upgrade_code,
    "install_icon": os.path.join(ROOT_DIR, "app_icon.ico"),
    "all_users": True,
    "initial_target_dir": r"C:\KuranKokAtlasi",
    "summary_data": {
        "author": "KuranKokAtlasi",
        "comments": f"Kur'an-ı Kerim Kök Atlası — {_mode_label} Kurulumu",
        "keywords": "Kuran, Quran, 3D, kök analizi, kök atlası",
    },
}

# ── Executable tanımı ─────────────────────────────────────────────────
executables = [
    Executable(
        script=os.path.join("DataEngine", "desktop_app.py"),
        base="gui",                                 # Konsol penceresi gösterme
        target_name="KuranKokAtlasi.exe",
        shortcut_name="Kuran Kok Atlasi",
        shortcut_dir="StartMenuFolder",
        icon=os.path.join(ROOT_DIR, "app_icon.ico"),
    ),
]

# ── Setup ─────────────────────────────────────────────────────────────
setup(
    name="KuranKokAtlasi",
    version=APP_VERSION,
    description="Kur'an-ı Kerim Kök Atlası — 3D Görselleştirme",
    long_description=(
        "Kur'an-ı Kerim surelerini ve ayetlerini 3D uzay görselleştirmesi ile keşfedin. "
        "Kök bağlantıları, gerçek Samanyolu yıldız haritası, çok kullanıcılı, "
        "masaüstü + web destekli."
    ),
    author="KuranKokAtlasi",
    options={
        "build_exe": build_exe_options,
        "bdist_msi": bdist_msi_options,
    },
    executables=executables,
)
