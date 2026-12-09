# FEATURES - Kur'an-ı Kerim Kök Atlası

## SQLite Veritabani (v1.0.0+)
Tum Kur'an verisi artik SQLite veritabaninda tek kaynak (single source of truth) olarak saklanir. v1.1.0 ile Frontend dogrudan API uzerinden SQLite'tan veri yukler (pure SQLite).

| Ozellik | Aciklama |
|---------|----------|
| **7 Tablo** | `verses` (6236), `roots` (1651), `verse_roots` (44718), `derived_words` (5329), `root_translations` (6604), `derived_translations` (20869), `change_log` |
| **FK Kisitlamalari** | Referans butunlugu otomatik korunur — yetim veri olusturulamaz |
| **WAL Modu** | Yazma ve okuma esanlik (concurrent read/write) destegi |
| **Audit Trail** | 5 trigger ile otomatik degisiklik kaydi (`change_log` tablosu) |
| **Pure SQLite** | Desktop modda `/api/db/data` + `/api/db/roots-dict` API'lerinden veri yuklenir. Web modda sql.js (WASM) ile quran.db dogrudan tarayicida okunur. |
| **Butunluk Kontrolu** | `/api/db/integrity` -- FK ihlalleri, yetim kokler, eksik ceviriler |
| **Istatistikler** | `/api/db/stats` — tablo bazli satir sayilari, dil listesi |
| **Degisiklik Gecmisi** | `/api/db/changelog` — tablo/limit filtreli audit log |
| **Migrasyon** | `json_to_sqlite.py` — JSON dosyalarindan tek seferlik migrasyon |
| **JSON Export** | `/api/db/export` -- admin tarafindan manuel JSON dosyasi olusturma |

### Veritabani Semasi
```
verses (6236)  ──┐
                 ├── verse_roots (44718) ──┐
roots (1651)   ──┘                        │
  ├── derived_words (5329)                │
  ├── root_translations (6604)            │
  └── derived_translations (20869)        │
                                          │
change_log ←── 5 trigger (INSERT/UPDATE/DELETE)
```

### DB Grid Editor (v1.1.0+)
Veritabani uzerinde dogrudan CRUD islemleri yapilabilir.

| Ozellik | Aciklama |
|---------|----------|
| **3 Sekme** | Ayetler, Kokler, Ceviriler |
| **Sayfalama** | 50 kayit/sayfa, sayfa navigasyonu |
| **Arama** | Canli arama (400ms debounce) |
| **Satir Ici Duzenleme** | Cift tiklama ile meal, dipnot, anlam alanlari |
| **Kok CRUD** | Kok ekleme/silme (admin), FK butunluk kontrolu |
| **Arapca Klavye** | Entegre sanal Arapca klavye |
| **Rol Tabanli** | admin=tam CRUD, editor=meal+dipnot, viewer=salt okunur |
| **JSON Export** | Manuel `/api/db/export` ile JSON dosyalari olusturma |

## Coklu Dil Destegi (i18n)
Tüm UI metinleri JSON tabanlı locale dosyaları ile çoklu dile çevrilebilir.

| Özellik | Açıklama |
|---------|----------|
| Gömülü Türkçe | Fallback — ağ bağlantısı gerekmez |
| JSON Locale | `Frontend/locales/{LANG-region}.json` formatında |
| Desteklenen Diller | TR, EN, RU, IT, ES |
| Otomatik Algılama | Tarayıcı/OS diline göre, localStorage hatırlama |
| Auto-Discover | Yeni JSON dosyası locales/ klasörüne bırakılırsa otomatik keşfedilir |
| Besmele Sesleri | Dil bazlı besmele_code.wav dosyaları (Gemini TTS ile üretilmiş) |
| Çeviri Şablonu | Topluluk çevirisi için boş şablon indirme |
| Kök Anlamları Çevirisi | 1651 kök anlamı EN/RU/IT/ES'ye Gemini API ile toplu çeviri |
| JSON Editör Locale | Dil dosyaları JSON editörde düzenlenebilir, CRUD API ile kayıt |
| SVG Bayraklar | ~42 ülke SVG bayrak (`flags.js`), bilinmeyen kodlar için renkli placeholder |
| Bayrak SDF Shader | 5 ülke bayrağı GLSL SDF fonksiyonu — gezegen kaplamalarında dil bazlı |
| Fatiha İstisnası | Fatiha suresi daima Türk bayrağı gösterir |

## Uzay Yerleşim Modelleri
Sureler ve ayetler 5 farklı 3D yerleşim modeliyle uzayda konumlandırılabilir. Tüm modellerde **Dünya-Ay ölçeği** kullanılır:
- Sure (Dünya) yarıçapı: 1500 birim
- Ayet (Ay) yarıçapı: 400 birim (0.27× Dünya oranı)
- Yörünge mesafesi: ~45000-80000 birim (model bağımlı)

| Model | İkon | Algoritma | Açıklama |
|-------|------|-----------|----------|
| Galaksi | 🌌 | Arşimed Spirali | 4 tam dönüşlü Samanyolu spirali, disk kalınlığı ±300k |
| Bulutsu | 🌫️ | Gauss Kümeleri | 7 küme merkezi, Fibonacci dağılımı, Gauss saçılma |
| Küp | 📦 | 3B Izgara | 5×5×5 = 125 düğüm noktası, kristal kafes yapı |
| Küre | 🔮 | Fibonacci Küre | Altın oran açısı (φ), eşit alan dağılımı |
| الله | 🕋 | 3D Helix Hat Sanatı | 3 katmanlı: Bezier çizgileri → sure helixi → ayet mini-spirali |

- **Ayah Saçılma**: Galaksi = disk, الله = deterministik mini-spiral, diğerleri = küresel 3B saçılma
- **Ayah Küre Kalitesi**: Her ayet küresi kendi surahının rengine uygun prosedürel texture alır (48 segment, 512px)
- **Anlık Geçiş**: `switchLayout()` ile veri yeniden işlenir, warp ile geçiş
- **UI**: Toolbar'da 🌌 butonu → açılır menü, her seçenek açıklama alt-metni içerir

## Performans Modu
Zayıf cihazlarda (mobil, entegre GPU) otomatik düşük kalite moduna geçiş + manuel toggle.

| Özellik | Yüksek (⚡) | Düşük (🔋) |
|---------|------------|------------|
| Bloom (HDR) | ✅ Aktif | ❌ Kapalı |
| Pixel Ratio | devicePixelRatio (≤2×) | 1× |
| Nebulae (7 adet) | ✅ Görünür | ❌ Gizli |
| Kozmik Toz (3 şerit) | ✅ Görünür | ❌ Gizli |
| Uzay Tozu (3000 partikül) | ✅ Görünür | ❌ Gizli |
| Label Güncelleme | Her frame | Her 4 frame |
| Cosmos Uniform | Her frame güncellenir | Atlanır |

- **Otomatik Algılama**: Mobil user-agent, Intel/Mesa/SwiftShader GPU, ≤4 CPU çekirdeği
- **Manuel Toggle**: Toolbar'da ⚡/🔋 butonu
- **Kalıcılık**: `localStorage('sgx_perf')` ile saklanır

## İstatistik Paneli
Toolbar'daki 📊 butonuyla açılan sahne metrikleri HUD'u.

| Metrik | Renk | Açıklama |
|--------|------|----------|
| Yerleşim | Beyaz | Aktif yerleşim modeli (Galaksi/Bulutsu/Küp/Küre/الله) |
| Sureler | Cyan | Toplam sure sayısı |
| Ayetler | Açık Mavi | Toplam ayet sayısı (sure merkezleri hariç) |
| Toplam Düğüm | Mor | Sure + ayet toplam düğüm sayısı |
| Benzersiz Kökler | Yeşil | Veri setindeki tekil kök sayısı |
| Bağlı Kökler | Sarı | ≥2 ayeti bağlayan kök sayısı |
| Çizgi Sayısı | Kırmızı | Kök bağlantı çizgi segment sayısı |
| FPS | Turkuaz | Saniyedeki kare sayısı (1s güncelleme) |
| Kalite | Beyaz | Performans modu (⚡ Yüksek / 🔋 Düşük) |

## WYSIWYG Not Editörü
Kullanıcılar zengin metin formatında not tutabilir. Notlar sunucu tarafında kullanıcı bazlı JSON dosyalarına kaydedilir.

| Biçimlendirme | Açıklama |
|---------------|----------|
| **B** / *I* / U / ~~S~~ | Kalın, İtalik, Altı Çizili, Üstü Çizili |
| H1 / H2 / H3 | Başlık seviyeleri |
| ☰ / ☷ | Madde işaretli / Numaralı liste |
| ❝ | Blok alıntı |
| 🔗 | Bağlantı ekleme |
| ⌨ | Satır içi kod |

- **Otomatik Kayıt**: Her değişiklik 500ms debounce ile otomatik kaydedilir
- **Sunucu Desteği**: Desktop modda `DataEngine/notes/{username}.json` dosyasına kaydedilir (taşınabilir)
- **Web Fallback**: Sunucu yoksa localStorage'a kaydedilir
- **REST API**: `GET/POST /api/notes` (tüm notlar), `DELETE /api/note/{id}` (tekil silme)
- **Not Listesi**: Sol sidebar'da tüm notlar tarihe göre listelenir
- **Kullanıcı Bazlı**: Her kullanıcı kendi notlarını görür

## Modern Header
- Glassmorphism tasarım: `backdrop-filter: blur(24px) saturate(1.4)`
- Kompakt buton grid (36×36px, 10px border-radius)
- Responsive: mobilde sadece ikon, desktop'ta ikon + etiket
- Logo alanı: 🕋 ikonu + başlık + alt başlık

## Ayet Seslendirme (TTS)
HUD panelindeki ayet detay kartında ve ilişkili ayet listesinde bulunan seslendir düğmeleri ile Türkçe meal seslendirme.

| Bileşen | Açıklama |
|---------|----------|
| Doğrudan MP3 | Veri setindeki `audio` URL'si (Süleymaniye Vakfı) — öncelikli kaynak |
| Gemini TTS | Google Gemini 2.5 Flash Preview TTS — `Charon` sesi, Türkçe (fallback) |
| Tarayıcı TTS | `SpeechSynthesis` API fallback (tr-TR, rate 0.9) |
| PCM→WAV | 24kHz PCM verisini WAV başlığı ile sarmalama (`pcmToWav`) |
| Önbellek | `audioCache` Map — aynı metin tekrar istendiğinde ağ çağrısı yapılmaz |
| Durum göstergesi | ▶ (hazır) → ⏳ (yükleniyor) → ⏹ (çalıyor) → ▶ (bitti) |

### Seslendir Düğmesi Konumları
| Konum | Fonksiyon | Açıklama |
|-------|-----------|----------|
| HUD ayet detay kartı | `speakCurrentHudAyah()` | Aktif ayetin mealini seslendirir |
| İlişkili ayet listesi | `speakThis(btn, nodeId)` | Her ilişkili ayetin yanındaki ▶ butonu |

## Otomatik Güncelleme Sistemi (v0.34.4)
Masaüstü EXE açılışta GitHub Release API üzerinden yeni sürüm kontrolü yapar. Güncelleme varsa kullanıcıya bildirim gösterir.

| Bileşen | Açıklama |
|---------|----------|
| Sürüm Kontrolü | GitHub Release API'den en son sürüm etiketi çekilir, yerel VERSION ile karşılaştırılır |
| Bildirim | Yeşil toast bildirimi ile kullanıcıya yeni sürüm sunulur ("Güncelle" / "Kapat") |
| Yedekleme | Güncelleme öncesi `%APPDATA%/KuranKokAtlasi/backups/` altına ZIP yedek alınır |
| MSI İndirme | GitHub Release'den Server MSI paketi `%TEMP%` dizinine indirilir |
| Sessiz Kurulum | `msiexec /passive /norestart` ile arka planda kurulum yapılır |

### Yedekleme Kapsamı
| Veri | Dizin/Dosya |
|------|-------------|
| WebView verileri | `webview_data/` |
| Kullanıcı notları | `notes/` |
| Yapılandırma | `config.json` |
| Veri setleri | `Frontend/datasets/` |
| Sürüm bilgisi | `VERSION` |

- **Maks Yedek**: En fazla 5 ZIP tutulur, eskiler otomatik silinir
- **Veri Kaybı Koruması**: Kullanıcının düzenlediği JSON verileri, notlar ve ayarlar güncelleme sırasında korunur
- **Başlatma Gecikmesi**: Uygulama yüklendikten 5 saniye sonra arka planda kontrol başlar

## Arapça Arama Desteği
Hem üst arama çubuğu hem HUD panelindeki kök bağlantı araması Arapça girişi destekler.

### Arama Motoru
| Özellik | Açıklama |
|---------|----------|
| Otomatik dil algılama | Unicode `\u0600-\u06FF` aralığı ile Arapça girdi tespiti |
| Hareke normalizasyonu | Fethâ, damma, kesra, şedde, sükûn vb. tashkeel otomatik kaldırılır |
| Elif normalizasyonu | أ إ آ ٱ → ا birleştirmesi |
| Tâ marbûta | ة → ه normalizasyonu |
| Elif maksûra | ى → ي normalizasyonu |
| Metin arama | Ayet metinleri (`text` alanı) içinde Arapça arama |
| Kök arama | Ayet kökleri (`roots` alanı) içinde Arapça arama |

### Arapça Sanal Klavye
Üç ayrı konumda Arapça sanal klavye bulunur:

| Konum | Buton | Kullanım |
|-------|-------|----------|
| Üst arama çubuğu | ع | Ayet metni ve kök arama |
| HUD kök bağlantıları | ع | Bağlantılı ayetleri filtreleme |
| JSON Editör | ⌨ Arapça | Veri seti düzenleme |

- **RTL modu**: Klavye aktifken input yönü sağdan sola döner, Amiri fontu aktif olur
- **4 satır düzen**: Harfler (3 satır) + Harekeler & kontrol tuşları (1 satır)
- **Sonuç gösterimi**: Arapça aramada sonuçlarda ayet metni ve eşleşen kökler (🔤) gösterilir

## Kök Analiz Motoru (v0.40.1)
Kur'an kelime köklerinin kapsamlı istatistiksel analizi — 3D uzay modellerinden bağımsız, saf veri odaklı.

| Analiz | Açıklama |
|--------|----------|
| Zipf Frekans | Kök sıklık dağılımı, Zipf üssü (α), R² uyum skoru — doğal dil karşılaştırması |
| Co-occurrence | En sık 20 kökün birlikte geçme ısı haritası (Canvas heatmap) |
| Sure-Kök Yoğunluk | 114 sure × top 20 kök yoğunluk ısı haritası |
| Ağ Metrikleri | Derece dağılımı, merkezi ayetler (hub), kök köprü gücü (sure yayılımı) |
| Kök Ailesi Kümeleme | Aynı ayetlerde birlikte geçen köklerin anlam gruplandırması |
| Genel Bakış | Hapax legomena, ort/maks kök sayısı, bağlantı yoğunluğu |

### Erişim
| Yol | Açıklama |
|-----|----------|
| 🔬 Toolbar butonu | Tam ekran analiz paneli (tüm grafikler + export) |
| HUD → Analiz sekmesi | 📖 Tüm Kitap Özeti (big picture) + seçili ayet kök rank/yüzdelik/çapraz sure |
| JSON/CSV export | Analiz raporu dosya olarak indirme |

## HUD Slider Panel (v0.39.2+)
Modern soldan kayan bilgi paneli — glassmorphism arka plan, seçilen ayetin tüm detaylarını görüntüler.

| Bileşen | Detay |
|---------|-------|
| Panel | Sol kenar, 420px genişlik, `translateX(-100%)` gizli, `top:57px` (header altı) |
| Animasyon | `cubic-bezier(0.4, 0, 0.2, 1)` 500ms geçiş |
| Accent Bar | Sol→sağ gradient (cyan → mor), animasyonlu parlama |
| 4 Sekme | Ayet / Kökler / Bağlantılar / İstatistik — tıklama ile içerik geçişi |
| Floating Toggle | Panelden bağımsız, sol kenarda sabit — node seçilince görünür |
| Header Butonu | 📋 toolbar butonu ile tek tıkla aç/kapat |
| Mobil Swipe | `touchstart/touchend`, sola 80px kaydırma ile kapama |
| Blur-free | Panel: `backdrop-filter:none`, backdrop: `transparent` |
| Pinned Tooltip | Hover ile ayet kartı bilgisi panelin sağında sabit konumda |

## WebGL Hyperspace Warp Efekti (v0.25.1 — Millennium Falcon GIF Referans)
Sureler arası geçişlerde GPU-hızlandırmalı hyperspace warp efekti. Millennium Falcon lightspeed GIF'ine sadık: **arka plan karanlık kalır, efektin %90'ı yıldız çizgileridir**.

| Bileşen | Detay |
|---------|-------|
| Geometri | 10000 instance × 6 vertex `InstancedBufferGeometry` — radyal streak quad'ları |
| Streak VS | Clip-space, uzunluk cap 8.0, hızla kalınlaşma (2.5x), parlaklık boost (3x) |
| Streak FS | Beyaz-dominant: `paleBlue → coolWhite → pureWhite`, baş→kuyruk glow |
| Background | SADECE çıkış flash (kısa beyaz patlama) — overlay/tunnel/blueshift YOK |
| Blending | `THREE.AdditiveBlending` — streak glow birikimi |
| Kamera | FOV 65°→62°→68°→65°, minimal sallanma — Star Wars tarzı sabit açı |
| Performans | Tek draw call, tüm hesaplama GPU GLSL shader'larında |

### 2 Faz Giriş + Simetrik Çıkış
| Faz | Aralık | Açıklama |
|-----|--------|----------|
| 1. Yavaş Birikim | %0-45 (~1.3s) | Yıldızlar noktadan çizgiye kademeli uzar, hafif zoom-in |
| 2. GÜM! | %45-50 (~0.15s) | Ani patlama, streak'ler tam hız, kamera sarsıntısı |
| → Drift | Anında | GÜM'den 0 frame gecikmeyle ters çıkış başlar |
| 3. Ters GÜM | %0-5 (~0.09s) | Ani frenleme, streak'ler hızla yavaşlar |
| 4. Sönme | %5-100 (~1.7s) | Streak'ler yavaşça kaybolur, kamera yerine oturur |

- **Başlatma**: Bir sureye tıklama veya `warpToId()` çağrısı ile tetiklenir
- **Süre**: Giriş ~1.5s + Çıkış ~1.8s
- **Post-warp drift**: 2000 birim overshoot + sönümlü geri dönüş

## WebSocket Gerçek Zamanlı Senkronizasyon

## Cosmos Atmosferi (v0.25.0)
Gerçek uzay oyunlarındaki atmosferi yakalamak için sahneye eklenen katmanlı görsel efektler.

### Katman Yapısı
| Katman | Öğe | Blending | RenderOrder |
|--------|-----|----------|-------------|
| 0 | `milkyway.jpg` skybox | Normal | -1 |
| 1 | 3 Kozmik toz şeridi | Normal | -0.3 |
| 2 | 7 Prosedürel nebula | Additive | -0.5 |
| 3 | 120K yıldız + difraksiyon | Additive | 0 |
| 4 | 3000 uzay tozu partikülü | Additive | 0 |
| 5 | Quran veri küreleri | Normal | 0+ |

### Prosedürel Nebulalar
- **7 adet** farklı renkte gaz bulutsası: Mor, Turkuaz, Turuncu, Kırmızı, Mavi, Fuşya, Yeşil
- **GLSL FBM noise**: Mevcut `snoise` + `fbm` + `ridge` fonksiyonları kullanılarak prosedürel desen
- **Billboard rotasyonu**: Her frame `lookAt(camera)` ile kameraya dönük
- **Filament yapıları**: `ridge(snoise(...))` ile ince gaz telleri
- **Parlak çekirdek**: Gaussian `exp(-d*d*4)` ile merkez parıltı
- **PlaneGeometry**: 8-14M birim ölçekli düzlem, sahnenin farklı bölgelerinde

### Uzay Tozu Partikülleri
- **3000 adet** küçük parlak toz tanecik
- Kamera etrafında küresel dağılım (500K-5M birim yarıçap)
- **Kamera takibi**: `spaceDust.position.copy(camera.position)` — her yerde süzülen toz hissi
- Mavi-beyaz (%50), altın (%25), saf beyaz (%25) renk dağılımı
- Sinüsoidal kırpışma (0.6 + 0.4 × sin)

### Kozmik Toz Şeritleri
- **3 adet** geniş karanlık nebula — arka planı kısmen kapatan toz desenleri
- Normal blending (ışığı emer, kapatır)
- Kızılımsı kenar: Yıldız ışığının tozdan geçişi efekti (Mie saçılımı referansı)
- PlaneGeometry (yatay dikdörtgen, scale × 0.4 oran)

### Yıldız İyileştirmeleri
- **Difraksiyon çizgileri**: Parlak yıldızlarda (vSizeNorm > 0.15) 4+4 kollu ışık efekti
  - 4 ortogonal kol (yatay + dikey): `exp(-ay²×800) × exp(-ax×8)`
  - 4 çapraz kol (45°): `abs(c.x ± c.y) × 0.7071` rotasyonlu
- **Çoklu frekans kırpışma**: 3 sinüs katmanı (0.7Hz, 1.3Hz, 2.1Hz) × farklı fazlar
  - Toplam amplitüd: %5-8 (önceki: %1-2)
  - `vSizeNorm` ile ağırlıklı — sadece parlak yıldızlar belirgin titrer

## WebSocket Gerçek Zamanlı Senkronizasyon
Birden fazla kullanıcı aynı anda çalışırken değişiklikler anlık olarak tüm istemcilere iletilir.

| Olay | Tetiklenme | Etki |
|------|-----------|------|
| `dataset_saved` | Veri seti kaydedildiğinde | Dataset paneli otomatik yenilenir |
| `dataset_deleted` | Veri seti silindiğinde | Aktif set silindiyse orijinale döner |
| `dataset_renamed` | İsim değiştirildiğinde | Aktif set ismini günceller |
| `dataset_duplicated` | Çoğaltıldığında | Dataset paneli otomatik yenilenir |
| `user_joined` | Kullanıcı bağlandığında | Çevrimiçi sayısı güncellenir |
| `user_left` | Kullanıcı ayrıldığında | Çevrimiçi sayısı güncellenir |

- **Sunucu**: Raw WebSocket (Python `socket` + `struct`, ek paket gerektirmez)
- **Port**: Varsayılan HTTP port + 1 (config.json'da `ws_port` ile özelleştirilebilir)
- **Kimlik doğrulama**: Bağlantı URL'sinde `?token=xxx` query parametresi
- **Otomatik reconnect**: Bağlantı koptuğunda 3 saniyede yeniden dener
- **Toast bildirimleri**: Her olay için sağ üstte 4 sn görünen animasyonlu kart

## Esnek Sunucu Yapılandırması
Port ve host ayarları 3 katmanlı öncelikle yapılandırılabilir:

1. **config.json** (varsayılan): `DataEngine/config.json`
   ```json
   { "port": 8080, "host": "0.0.0.0", "auto_port": false, "mode": "server" }
   ```
2. **Environment Variable**: `SGX_PORT=9090 SGX_HOST=192.168.1.5`
3. **CLI Argümanları**: `python desktop_app.py --port 9090 --host 0.0.0.0 --mode client`

`auto_port: true` → belirtilen port meşgulse otomatik olarak sonraki boş port bulunur.

### Server-Client Ağ Modu
Birden fazla makineyle çalışma desteği (örn. 1 sunucu + N terminal):

| Ayar | Açıklama |
|------|----------|
| `mode` | `"server"` (sunucu başlatır) veya `"client"` (uzak sunucuya bağlanır) |
| `server_ip` | Client modunda bağlanılacak sunucu IP adresi |
| `server_port` | Client modunda sunucunun HTTP portu |
| `server_ws_port` | Client modunda sunucunun WebSocket portu |

- **Server**: `host: "0.0.0.0"` ile tüm ağ arayüzlerini dinler, `auto_port: false` sabit port sağlar
- **Client**: Sunucu başlatmaz, sadece pywebview penceresi ile `http://{server_ip}:{server_port}` adresine bağlanır

## Dosya İndirme (Dışa Aktarma)
- **Masaüstü modu**: OS native "Farklı Kaydet" diyaloğu (pywebview bridge)
- **Web modu**: Blob + anchor click (standart tarayıcı indirme)
- Editör "Dışa Aktar" ve dataset panel "⬇" butonları her iki modda çalışır.

## Veri Seti Yönetimi
| İşlem | Buton | Açıklama |
|-------|-------|----------|
| İndir | ⬇ | JSON dosyasını dışa aktar |
| Yeniden Adlandır | ✏️ | Dosya adını değiştir |
| Çoğalt | 📋 | Mevcut veri setinin kopyasını oluştur |
| Sil | 🗑 | Onay sonrası kalıcı silme |

- Dosya boyutu (KB/MB) ve değiştiren kullanıcı bilgisi listelenir.
- Viewer rolü yalnızca indirme yapabilir; düzenleme/silme/rename gizlenir.

## Kimlik Doğrulama ve Rol Sistemi
- **admin**: Tam yetki (kullanıcı CRUD, dataset CRUD, korumalı dosya düzenleme)
- **editor**: Dataset okuma/yazma/silme (korumalı dosyalar hariç)
- **viewer**: Sadece okuma ve indirme
- Token tabanlı oturum, SHA-256 + salt şifreleme
- Varsayılan giriş: `admin / admin123`

### Korumalı Dosyalar (v0.43.7)
- `quran_data.json` ve `quran_roots.json` korumalı — sadece admin düzenleyebilir
- Korumalı dosyalar silinemez ve yeniden adlandırılamaz
- JSON editörde korumalı sekmede admin olmayanlar için kaydet butonu devre dışı

### Değişiklik Geçmişi (v0.43.7)
Her dataset, locale ve kök sözlüğü kaydetme işleminde otomatik diff kaydı:
- `_meta._history[]` dizisine eklenir (LIFO sıra)
- Her kayıt: `user`, `timestamp`, `action` (create/update), `before`/`after` özet
- Maksimum 50 giriş (eski kayıtlar otomatik silinir)
- Örnek: `{"user":"admin","timestamp":"2025-07-28T14:30:00","action":"update","before":{"nodeCount":6236},"after":{"nodeCount":6236}}`

## Merkezi Loglama Sistemi (v0.43.6)
Üç kategoride yapılandırılmış loglama — `DataEngine/logger.py`:

| Kategori | Dosya | İçerik |
|----------|-------|--------|
| **SYSTEM** | `system.log` | Sunucu başlatma/durdurma, WebSocket yaşam döngüsü, config yükleme, HTTP istekleri, pencere hataları |
| **AUTH** | `auth.log` | Giriş başarılı/başarısız (IP ile), çıkış, kullanıcı CRUD, rol değişikliği, şifre değişikliği |
| **CRUD** | `crud.log` | Dataset kaydetme/silme/yeniden adlandırma/çoğaltma, locale kaydetme, not CRUD, API anahtarı ekleme/kaldırma |

- **RotatingFileHandler**: 5 MB × 5 yedek dosya
- **Format**: `timestamp | CATEGORY | LEVEL | message | key=value`
- **Depolama**: Geliştirme modunda `DataEngine/logs/`, paketlenmiş modda `%APPDATA%/KuranKokAtlasi/logs/`
- **Admin API**: `GET /api/logs?category=system&limit=100&level=ERROR` — log görüntüleme endpoint'i
- **Fallback**: `logger.py` bulunamazsa sessiz `_NullLog` nesneleri devreye girer

## Zengin Veri Entegrasyonu (v0.31.0)
`full_quran_rich_map.json` verileri `quran_data.json` ile birleştirildi. Her ayet artık ek zengin veri alanları içerir:

| Alan | Tip | Açıklama |
|------|-----|----------|
| `dipnot_parsed` | Array | Yapılandırılmış dipnot — `text` ve `link` parçaları, tıklanabilir ayet referansları |
| `mapping_data` | Object | Çapraz referans haritası — `coordinate` + `connections[]` (target_coordinate, context) |
| `tefsir_popup` | Array | Detaylı tefsir içeriği — metin + ayet linkleri (popup/modal gösterim için) |
| `audio` | String | Süleymaniye Vakfı MP3 ses URL'si (6088 ayet) |

### Dipnot Gösterimi
- HUD panelindeki dipnot alanı `dipnot_parsed` varsa zengin içerik render eder
- Ayet referansları tıklanabilir link olarak gösterilir (amber renk, altı çizgili)
- Linke tıklayınca ilgili ayete warp navigasyonu yapılır
- `dipnot_parsed` yoksa düz metin (`dipnot`) gösterilir (geriye uyumlu)

### Ses Oynatma Öncelik Zinciri
1. **Doğrudan MP3** — `audio` URL'si mevcutsa doğrudan oynatılır (en hızlı)
2. **Gemini TTS** — API key varsa Gemini 2.5 Flash ile Türkçe seslendirme
3. **Tarayıcı TTS** — `SpeechSynthesis` API fallback (tr-TR)
