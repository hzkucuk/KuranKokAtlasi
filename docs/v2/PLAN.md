# Kur'an-ı Kerim Kök Atlası v2 — Rust + Tauri planı

**Başlangıç:** 2026-12-09 · **Bitiş:** 2026-12-11 · **Dal:** `v2` · **Hedef sürüm:** 2.0.0

## Amaç

Python arka ucunu (pywebview + http.server + cx_Freeze) Rust + Tauri 2 ile yeniden yazmak.
Arayüz (`Frontend/`, Three.js) olduğu gibi kalır. İç ağda sunucu/terminal (ağ modu) çalışması
v2.0'ın parçasıdır. İnternete açılma ayrı bir karar, bu planın dışında.

## Mimari

Tek bir Rust programı (`src-tauri/`, Tauri 2):

- **Sunucu modu:** program içinde bir axum HTTP sunucusu açılır. Aynı port üzerinden
  `Frontend/` statik dosyaları, `/api/*` uçları ve `/ws` WebSocket verilir. Pencere
  `http://127.0.0.1:PORT/index.html` adresini açar. Ağdaki terminaller aynı sunucuya bağlanır.
- **Terminal (client) modu:** sunucu açılmaz; pencere `http://SERVER_IP:PORT/index.html` adresini açar.
- Mod, bugünkü gibi `config.json` içindeki `mode` alanından okunur (`server` | `client`).

```
Tauri penceresi (WebView2)
   │  http://127.0.0.1:PORT  ya da  http://SUNUCU:PORT
   ▼
axum (yalnız sunucu modunda)
   ├── /            Frontend/ statik dosyalar (gzip)
   ├── /api/*       57 uç: giriş, veri, notlar, veri setleri, diller, DB editörü, senkron
   ├── /ws          WebSocket bildirimleri (aynı port)
   └── SQLite (rusqlite, WAL) + JSON dosyaları (%APPDATA%/KuranKokAtlasi)
```

## Uyumluluk sözleşmesi (bozulmaması gerekenler)

1. **API birebir aynı:** yol, yöntem, JSON alan adları, durum kodları ve hata metinleri.
   Arayüz değişmeden çalışmalı. Doğrulama: aynı veri üzerinde Python ve Rust sunucularına
   aynı istekleri atıp yanıtları karşılaştıran uyum betiği (`tools/parity`).
2. **Aynı veri klasörü ve dosyalar:** `%APPDATA%/KuranKokAtlasi` altında `quran.db`,
   `config.json`, `webview_data/users.json`, `webview_data/.api_keys`, `notes/`,
   `datasets/`, `logs/`. Eski `SemantikGalaksi` klasörü yine taşınır.
3. **Aynı şifre özeti:** `scrypt$16384$8$1$hex` (tuz UTF-8 baytları). Eski tek tur
   SHA-256 özetleri tanınır, girişte scrypt'e yükseltilir.
4. **Tarayıcı verisi korunur:** WebView2 veri klasörü yine `webview_data`, köken yine
   `http://127.0.0.1:PORT`. Böylece localStorage (API anahtarları, ayarlar) kaybolmaz.
5. **Masaüstü köprüsü taklit edilir:** `window.pywebview.api.save_file`,
   `save_lang_pref`, `do_update` aynı adlarla Tauri komutlarına bağlanır; JS değişmez.
6. **Kurulum yükseltmesi:** MSI yükseltme kodları aynı (server ve client ayrı),
   makine geneli kurulum. Dosya adları `KuranKokAtlasi-X.Y.Z-server|client-win64.msi`
   ve `SHA256SUMS.txt` korunur; 1.5.1/1.5.2 güncelleyicisi v2'yi bulup kurar.

## Korunacak güvenlik önlemleri (v1.5.1)

Varsayılan dinleme 127.0.0.1; Host başlığı izin listesi; varsayılan şifre yalnız bu
bilgisayardan değişir; giriş deneme sınırı ve oturum süresi; 64 MB gövde sınırı (413);
dosya adı ve yol doğrulaması; `nosniff`; büyük JSON için gzip; bilinmeyen yola 404.

## Kütüphaneler

tauri 2 (+ dialog, updater eklentileri), axum (ws), tokio, tower-http (statik, sıkıştırma),
rusqlite (bundled), serde/serde_json, scrypt, sha2, subtle, rand, reqwest (rustls),
scraper (senkron için HTML), tracing (günlük).

## Aşamalar

| # | Aşama | İçerik | Gün |
|---|-------|--------|-----|
| 1 | Planlama | Envanter, bu belge | 1 |
| 2 | İskelet | `src-tauri/`, Tauri penceresi, axum, config, veri klasörü, günlük | 1 |
| 3 | Okuma API + statik | statik dosyalar, `/api/info`, veri/kök/dil okuma uçları, gzip, Host listesi | 1 |
| 4 | Giriş ve roller | login/logout/me, kullanıcılar, şifre değişimi, deneme sınırı, oturum | 1 |
| 5 | Yazma API + DB editörü | notlar, veri setleri, diller, kök/ayet düzenleme, değişiklik kaydı | 1-2 |
| 6 | WebSocket + ağ modu | `/ws`, çevrimiçi kullanıcılar, bildirimler, terminal modu | 2 |
| 7 | Güncelleyici + MSI | köprü komutları, imzalı güncelleyici, GitHub Actions'ta iki MSI | 2 |
| 8 | Deneme + Fable | uyum betiği, testler, Fable incelemesi | 2 |
| 9 | Yayın 2.0.0 | master'a birleştirme, etiket, sürüm | 2 |

Senkron (site taraması, düzeltme, yapay zekâ ile ayrıştırma) en riskli parça; 5. ve 6.
aşamalardan sonra yapılır. Zaman yetmezse 2.0'da senkron paneli "2.1'de" uyarısıyla
kapalı gelir; bu durum yayından önce kullanıcıya sorulur.

## Riskler

- **MSI yükseltmesi:** cx_Freeze'den WiX'e geçiş. Aynı yükseltme kodu ve makine geneli
  kurulumla çalışması gerekir; Windows'ta gerçek kurulumla denenmeli.
- **Güncelleyici imza anahtarı:** Tauri güncelleyicisi için GitHub'a gizli anahtar eklemek
  depo ayarı değişikliğidir; yayından önce onay istenir.
- **Python'a özgü davranışlar:** JSON biçimlendirme, hata metinleri, sıralama farkları;
  uyum betiği yakalar.

## Kapsam dışı

İnternete açılma, macOS paketi (ayrı sürüm), yeni özellikler. `DataEngine/` içindeki veri
hazırlama betikleri Python olarak kalır; kullanıcıya giden pakete girmez.
