# -*- coding: utf-8 -*-
"""SemantikGalaksi -- AI-Powered Self-Healing Parser

Claude API kullanarak site yapisi degistiginde:
1. Sayfadan veriyi JSON olarak cikarir (ayet, meal, dipnot, tefsir)
2. Alan adi degistiyse yeni adresi bulmaya calisir

AI'in yazdigi kod hicbir zaman calistirilmaz: v1.5.1'de kod uretme ve
calistirma yolu (generated_parser.py) guvenlik nedeniyle kaldirildi.

Kullanim:
    from ai_parser import AIParser
    parser = AIParser(api_key="sk-ant-...")
    # Veri cikartma
    verses = parser.extract_verses(html, sure_no)
"""

import os
import sys
import json
import time
import re

try:
    import requests as _req
except ImportError:
    _req = None


# ---------------------------------------------------------------------------
# Yapilandirma
# ---------------------------------------------------------------------------
_DIR = os.path.dirname(os.path.abspath(sys.executable)) if getattr(sys, 'frozen', False) else os.path.dirname(os.path.abspath(__file__))
_BUNDLED_SITE_CONFIG = os.path.join(_DIR, 'site_config.json')
if getattr(sys, 'frozen', False):
    # Kurulum klasoru (Program Files) salt okunur: guncel kopya kullanici klasorunde tutulur.
    _USER_DIR = os.path.join(os.environ.get('APPDATA', os.path.expanduser('~')), 'SemantikGalaksi')
else:
    _USER_DIR = _DIR
SITE_CONFIG_PATH = os.path.join(_USER_DIR, 'site_config.json')

# Claude API
ANTHROPIC_API_URL = "https://api.anthropic.com/v1/messages"
DEFAULT_MODEL = "claude-sonnet-4-20250514"
MAX_TOKENS = 8192


def _load_site_config():
    """Bilinen site yapisini yukle."""
    path = SITE_CONFIG_PATH if os.path.exists(SITE_CONFIG_PATH) else _BUNDLED_SITE_CONFIG
    if os.path.exists(path):
        with open(path, 'r', encoding='utf-8') as f:
            return json.load(f)
    return {}


def _save_site_config(config):
    """Site yapisini kaydet."""
    os.makedirs(os.path.dirname(SITE_CONFIG_PATH), exist_ok=True)
    with open(SITE_CONFIG_PATH, 'w', encoding='utf-8') as f:
        json.dump(config, f, ensure_ascii=False, indent=2)


# ---------------------------------------------------------------------------
# Guvenlik -- Prompt Injection Temizleyici
# ---------------------------------------------------------------------------
_INJECTION_PATTERNS = [
    r'(?i)ignore\s+(all\s+)?previous\s+instructions',
    r'(?i)ignore\s+(all\s+)?above\s+instructions',
    r'(?i)disregard\s+(all\s+)?previous',
    r'(?i)forget\s+(all\s+)?previous',
    r'(?i)you\s+are\s+now\s+a',
    r'(?i)act\s+as\s+(a|an|if)',
    r'(?i)new\s+system\s*prompt',
    r'(?i)system\s*:\s*you',
    r'(?i)\[system\]',
    r'(?i)\[instruction\]',
    r'(?i)override\s+(system|safety|instructions)',
    r'(?i)jailbreak',
    r'(?i)DAN\s+mode',
    r'(?i)do\s+anything\s+now',
    r'(?i)pretend\s+you\s+are',
    r'(?i)respond\s+as\s+if',
    r'(?i)bypass\s+(filter|safety|restriction)',
]

def _sanitize_prompt_injection(text):
    """HTML icerigindeki prompt injection girisimlerini temizle."""
    for pat in _INJECTION_PATTERNS:
        text = re.sub(pat, '[BLOCKED]', text)
    return text


# ---------------------------------------------------------------------------
# Claude API Client
# ---------------------------------------------------------------------------
class AIParser:
    """Claude API ile self-healing HTML parser."""

    def __init__(self, api_key=None, model=None):
        self.api_key = api_key
        self.model = model or DEFAULT_MODEL
        self.site_config = _load_site_config()
        self._last_error = None

    def _scrub_key(self, text):
        """Hata mesajlarindan API key ve hassas bilgileri temizle."""
        if self.api_key and self.api_key in text:
            masked = self.api_key[:4] + '****' + self.api_key[-4:] if len(self.api_key) >= 12 else '****'
            text = text.replace(self.api_key, masked)
        # Genel API key pattern'lerini de temizle
        text = re.sub(r'sk-ant-[a-zA-Z0-9_-]{20,}', 'sk-ant-****', text)
        text = re.sub(r'AIzaSy[a-zA-Z0-9_-]{30,}', 'AIzaSy****', text)
        return text

    def _call_claude(self, system_prompt, user_prompt, max_tokens=None):
        """Claude API'yi cagir."""
        if not _req:
            raise ImportError("requests modulu gerekli")
        if not self.api_key:
            raise ValueError("Claude API key gerekli")

        headers = {
            "x-api-key": self.api_key,
            "anthropic-version": "2023-06-01",
            "content-type": "application/json",
        }
        payload = {
            "model": self.model,
            "max_tokens": max_tokens or MAX_TOKENS,
            "system": system_prompt,
            "messages": [{"role": "user", "content": user_prompt}],
        }
        try:
            resp = _req.post(ANTHROPIC_API_URL, headers=headers,
                             json=payload, timeout=120)
            if resp.status_code != 200:
                self._last_error = self._scrub_key(f"HTTP {resp.status_code}: {resp.text[:300]}")
                return None
            data = resp.json()
            # content[0].text
            content = data.get("content", [])
            if content and content[0].get("type") == "text":
                return content[0]["text"]
            self._last_error = "Bos yanit"
            return None
        except Exception as e:
            self._last_error = self._scrub_key(str(e))
            return None

    def test_key(self):
        """API key'in gecerli olup olmadigini test et."""
        if not _req or not self.api_key:
            return False, "API key veya requests modulu eksik"
        try:
            headers = {
                "x-api-key": self.api_key,
                "anthropic-version": "2023-06-01",
                "content-type": "application/json",
            }
            payload = {
                "model": self.model,
                "max_tokens": 32,
                "messages": [{"role": "user", "content": "Merhaba, test. Sadece 'OK' yaz."}],
            }
            resp = _req.post(ANTHROPIC_API_URL, headers=headers,
                             json=payload, timeout=30)
            if resp.status_code == 200:
                return True, "OK"
            err = resp.json().get("error", {}).get("message", f"HTTP {resp.status_code}")
            return False, self._scrub_key(err)
        except Exception as e:
            return False, self._scrub_key(str(e))

    # -------------------------------------------------------------------
    # 1) Veri Cikartma — HTML'den yapilandirilmis veri cikart
    # -------------------------------------------------------------------
    def extract_verses(self, html, sure_no):
        """Claude'a HTML gonderip yapilandirilmis ayet verisi cikart.
        Doner: {ayet_no: {ayet, meal, dipnot, has_tefsir}} veya None"""

        # HTML'i kisalt (cok buyuk olabilir)
        trimmed = self._trim_html(html, sure_no)

        system = """Sen bir Kuran ayeti veri cikartma uzmanisin.
Sana bir HTML sayfasi verilecek. Bu sayfa Sueleymaniye Vakfi meali sitesinden alinmistir.
Sayfada Arapca ayet metinleri, Turkce meal cevirileri, dipnotlar ve bazi ayetler icin tefsir bilgileri bulunur.

Gorev: Sayfadaki TUM ayetleri yapilandirilmis JSON olarak cikar.

Cikti formati (sadece JSON, baska bir sey yazma):
{
  "verses": {
    "1": {"ayet": "Arapca metin", "meal": "Turkce ceviri", "dipnot": "dipnot metni veya bos", "has_tefsir": true/false},
    "2": {"ayet": "...", "meal": "...", "dipnot": "...", "has_tefsir": false},
    ...
  }
}

Kurallar:
- ayet: Arapca metin (hareke dahil, oldugu gibi)
- meal: Turkce ceviri (dipnot oncesi kisim)
- dipnot: [*] veya [1*] gibi isaretlerle baslayan aciklama metni. Yoksa bos string.
- has_tefsir: Sayfa basliginda veya yapisinda bu ayet icin tefsir/aciklama olduguna dair isaret varsa true
- Besmele satirini atla (ayet numarasi olmayan ilk giris)
- Sure numarasi: """ + str(sure_no) + """
- SADECE JSON don, aciklama yazma"""

        user = f"Sure {sure_no} icin asagidaki HTML sayfasindan tum ayetleri cikar:\n\n{trimmed}"

        result = self._call_claude(system, user, max_tokens=MAX_TOKENS)
        if not result:
            return None

        # JSON parse
        try:
            # JSON blogu bul
            json_match = re.search(r'\{[\s\S]*\}', result)
            if json_match:
                data = json.loads(json_match.group())
                verses = data.get("verses", data)
                # String key -> int key
                return {int(k): v for k, v in verses.items()}
        except (json.JSONDecodeError, ValueError) as e:
            self._last_error = f"JSON parse hatasi: {e}"
        return None

    # -------------------------------------------------------------------
    # 2) Parser Kodu Uretme — Yeni site yapisina uygun parse kodu olustur
    # -------------------------------------------------------------------
    def discover_new_url(self, old_domain, sure_no=1, slug="Fatiha"):
        """Site adresi degistiyse Claude'a sor."""
        system = """Sen bir web arastirmaci ve URL tespit uzmanisin.
Sana eski bir web sitesi adresi ve sure bilgisi verilecek.
Sueleymaniye Vakfi Kuran meali sitesinin guncel adresini bul.

Cikti formati (sadece JSON):
{"domain": "https://yeni-adres.com", "url_pattern": "{domain}/path/{slug}.htm", "verified": true/false, "notes": "aciklama"}

Eger bulamazsan: {"domain": null, "verified": false, "notes": "sebep"}"""

        user = f"Eski site: {old_domain}\nSure slug: {slug}\nSure no: {sure_no}\n\nSueleymaniye Vakfi meali sitesinin guncel adresini bul."

        result = self._call_claude(system, user, max_tokens=1024)
        if not result:
            return None

        try:
            json_match = re.search(r'\{[\s\S]*?\}', result)
            if json_match:
                return json.loads(json_match.group())
        except (json.JSONDecodeError, ValueError):
            pass
        return None

    # -------------------------------------------------------------------
    # Yardimcilar
    # -------------------------------------------------------------------
    def _trim_html(self, html, sure_no):
        """HTML'i Claude icin kisalt ve prompt injection'a karsi temizle."""
        if not html:
            return ""
        # <head> kismi gereksiz, kaldir
        html = re.sub(r'<head[\s\S]*?</head>', '', html, flags=re.IGNORECASE)
        # script/style kaldir
        html = re.sub(r'<script[\s\S]*?</script>', '', html, flags=re.IGNORECASE)
        html = re.sub(r'<style[\s\S]*?</style>', '', html, flags=re.IGNORECASE)
        # HTML yorumlarini kaldir (prompt injection vektoru)
        html = re.sub(r'<!--[\s\S]*?-->', '', html)
        # Prompt injection kaliplari temizle
        html = _sanitize_prompt_injection(html)
        # Coklu bosluk temizle
        html = re.sub(r'\n\s*\n', '\n', html)
        # Cok uzunsa kes (yakl. 60K char ~ 15K token)
        max_len = 60000
        if len(html) > max_len:
            html = html[:max_len] + "\n<!-- ... truncated ... -->"
        return html

    def last_error(self):
        return self._last_error


# ---------------------------------------------------------------------------
# Dosya Butunlugu -- Hash Dogrulama
# ---------------------------------------------------------------------------
def get_parser_status():
    """Ayristirici durumu. v1.5.1'den beri AI kod uretmez; yalniz JSON cikarma."""
    return {"exists": False, "mode": "extract-only", "ai_available": _req is not None}
