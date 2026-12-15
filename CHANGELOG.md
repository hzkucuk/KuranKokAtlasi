# CHANGELOG

## [2.1.1] - 2026-12-16 -- Inceleme Duzeltmeleri
### Duzeltilen
- Isin kutusundaki "git" satirina tiklayinca kutu ekranda kalmiyor, sonraki yildizlarin kutusu aciliyor.
- Isina tiklayinca arkadaki ilgisiz yildiza degil, isinin oteki ucuna gidilir.
- Acilistaki isik hizi efekti, veri gec yuklendiginde yarida kesilmez.
- Besmele duraklatilirsa acilis ekrani takilip kalmaz.
- Kalite degisince ayet kureleri hemen uyum saglar; dusuk kalite zayif cihazlarda yeniden hafif.
- Yerlesim gecisi surerken kalite ve yerlesim degisirse yildizlar eski yerlerinde kalmaz.
- Dokunmatik ekranda bilgi kutusu parmagi takip etmez; ikinci kapatma dugmesi cikmaz.
- Yerlesim degistirdikce ekran karti bellegi birikmez.
### Eklenen
- Yeni menu yazilari Ingilizce, Rusca, Italyanca ve Ispanyolca.

## [2.1.0] - 2026-12-16 -- Yeni Yerlesimler, Isik Hizi ve Partikuller
### Eklenen
- Yerlesimler: Sarmal Gokada (Mushaf sirasiyla 4 kol, varsayilan), Nuzul Sarmali (Tanzil nuzul sirasi), Sure Siradagi.
  Yerlesimler arasi gecis akici.
- Isik hizi yeniden yazildi: Harman (varsayilan), Klasik, Mavi tunel, Sert sicrama, Sakin; agir cekim secenegi.
- Partikul efektleri: kok akisi, kok takimyildizi, imlec agi; acilip kapatilir, hizi ayarlanir.
- Gunes koronasi, HDR parlama, puruzsuz ayet kureleri; secili ayete korona.
- macOS paketleri (imzali, noter onayli DMG).
### Degistirilen
- Kok yollari inceltildi; Allah lafzi yumusak kavisli hatla cizilir.
- Yildiz bilgi kutusu fareyi takip etmez; tiklayinca sabitlenir, suruklenir, Esc ile kapanir.
### Duzeltilen
- Besmele acilista bir kez okunur; giris ekrani Besmele bitince gelir.
- Uzak yildizlara tiklanabilir; kamerayi surukleyip birakmak yildiza atlamaz.
- Apple GPU'lu Mac'ler dusuk kaliteye dusmez.

## [2.0.0] - 2026-12-11 -- Rust + Tauri
### Degistirilen
- Uygulama Rust ile yeniden yazildi: sunucu (axum) ve masaustu kabugu (Tauri 2). Python calisma ortami
  yok; kurulum daha kucuk, antivirus yanlis alarmlari azalir.
- Arayuz, API, veri klasoru (%APPDATA%\KuranKokAtlasi), kullanicilar ve sifreler, WebView2 verisi
  (ayarlar, API anahtarlari) ve MSI yukseltme kodlari ayni: 1.5.x uzerine kurulur, hicbir sey kaybolmaz.
- WebSocket HTTP ile ayni portta (/ws); agda yalniz bir port acmak yeter.
- Terminal paketi kendiliginden terminal modunda acilir; ilk acilista duzenlenebilir config.json yazilir.
### Duzeltilen
- API anahtari denemesi gecerli anahtari da gecersiz gosteriyordu.
- Ayet koruma isaretleri (yerel degisiklikler) calismiyordu.
- Govdesiz rol degistirme istegi kullaniciyi sessizce izleyiciye dusuruyordu; artik 400.
- Bos govdeyle kok sozlugu kaydi butun kokleri silebiliyordu; artik reddedilir.

## [1.5.3] - 2026-12-09 -- Acil Duzeltme: Masaustu Modu
### Duzeltilen
- 1.5.1 ve 1.5.2 masaustu uygulamasi kendini web surumu saniyordu: giris ekrani, editor, notlar ve
  veri yuklemesi calismiyordu. Sebep: /api/info oturum istiyordu ama arayuz onu giristen once cagiriyor.
  /api/info yeniden oturumsuz (yalniz adres ve port doner; Host izin listesi korur).

## [1.5.2] - 2026-12-09 -- Amiri Yazi Tipi Uygulamada
### Degistirilen
- Amiri yazi tipi (SIL OFL 1.1) uygulamaya eklendi: Besmele hatti ve Arapca metinler internetsiz de dogru gorunur.
- Sunucu .woff2 dosyalarini dogru turle verir.

## [1.5.1] - 2026-12-09 -- Guvenlik ve Kararlilik Duzeltmeleri
### Guvenlik
- Sunucu varsayilan olarak yalniz 127.0.0.1'i dinler; Host basligi izin listesi (DNS rebinding), CORS kaldirildi.
- Sifreler scrypt ile saklanir (eski SHA-256 ozetleri girisde yukseltilir); giris deneme siniri, oturum suresi.
- Varsayilan yonetici sifresi ilk giriste zorunlu degisir ve yalniz bu bilgisayardan degistirilebilir.
- Dosya adlari ve yollar dogrulanir (dizin disina cikma engellendi); govde siniri, bilinmeyen yola 404.
- Arayuzde XSS duzeltmeleri (esc/sanitizeHtml); API anahtari URL yerine baslikta gider.
- Yapay zekanin urettigi kodu calistiran ayristirici yolu kaldirildi; yalniz JSON cikarimi kaldi.
- Guncelleyici: yalniz bu deponun surum indirmeleri, SHA256SUMS dogrulamasi, msiexec dogrudan calisir.
### Duzeltilen
- SQLite: is parcacigi basina baglanti, tutarli yedek (yedek API), onbellek PRAGMA data_version ile.
- Port alinamazsa uygulama hata verip kapanir; baska bir surece pencere acilmaz.
- Buyuk JSON yanitlari gzip ile; tam veri tek sorguda.
- Sahne: etiketler gerektikce uretilir, log derinlik tamponu, tekrarlanabilir yerlesim, sabit three.js eklentileri.
- Web surumu sql.js ve 24 MB veritabani yerine hazir JSON dosyalarini okur.
- Acilis ekraninda klasik hat Besmele ve Euzu'nun Arapca metni.
### Kaldirilan
- Eski yedek veritabanlari, ara cikti dosyalari, PyInstaller dosyalari ve kullanilmayan sayfalar depodan cikarildi.

## [1.5.0] - 2026-03-17 -- Release: Baglantilar Dipnot Linkleri + Grid Scroll Fix
### Ozet
- Baglantilar sekmesi dipnot linkleri tiklanabilir (dipnot_parsed destegi).
- DB Grid scrollbar stili, ID siralama fix, v1.4.0 sonrasi duzeltmeler dahil.
- MSI release build.

## [1.4.0] - 2026-03-16 -- Release: DB Grid UX + Local Override + Besmele Fix
### Ozet
- v1.3.0-v1.3.2 arasindaki tum ozellikler dahil. MSI release build.

## [1.3.2] - 2026-03-16 -- DB Grid UX: Siralama, Kolon Boyutlandirma, Tefsir Onizleme
### Eklenen
- Kolon siralama: Tiklanabilir basliklar ile ASC/DESC siralama (verses: id, sure_no, ayet_no, surah, meal / roots: root, meaning_tr, pronunciation).
- Siralama ok isareti: Aktif kolonda yukari/asagi ok gosterimi.
- Kolon genisletme: Sag kenardan surukle-birak ile kolon genisligi ayarlama. localStorage ile kalicilik.
- Tefsir onizleme: seg X badge yerine ilk text segmentinin icerik onizlemesi (max 60 karakter). Segment ve baglanti sayisi tooltip olarak.
- Backend sort destegi: list_verses/list_roots sort_by/sort_dir parametreleri, whitelist ile SQL injection korunmasi.
- i18n: editor.tefsirSegment, editor.tefsirLink keyleri.
### Degistirilen
- db.py: list_verses, list_roots imzalari sort_by/sort_dir parametreleri eklendi.
- desktop_app.py: _db_list_verses, _db_list_roots sort param parsing.
- datasets.js: Sort state, URL params, sortable headers, resize handlers, tefsir preview.
- index.html: db-sortable, db-sorted, db-resize-handle CSS.

## [1.3.1] - 2026-03-16 -- Local Override + Diff Review Sistemi
### Eklenen
- Local Override sistemi: Admin duzenlediginde alan sync sirasinda korunur (atlanir).
- verses tablosuna local_overrides TEXT kolonu (JSON format: {"meal": true, "dipnot": true}).
- Override CRUD API: GET /api/db/overrides, POST /api/db/override (set/clear).
- DB Grid: Override badge (kilit ikonu), sag tik context menu ile koruma kaldirma.
- Sync paneli: Atlanan alan sayisi kolonu, skipped ozet badge, adim 3-4 override bilgisi.
- compare_surah 3-tuple: (diffs, fixes, skipped) — override'li alanlar skipped listesinde.
### Teknik
- db_schema.py: local_overrides kolonu + ALTER TABLE migration.
- db.py: _get_overrides_dict, get_local_overrides, set_local_override, clear_local_override, get_all_overrides. update_verse auto-override.
- sync_check.py: compare_surah override skip mantigi (ayet, meal, dipnot, tefsir_popup). 3-tuple return.
- desktop_app.py: _db_list_overrides, _db_set_override endpoint'leri. Sync scan/fix 3-tuple guncelleme.
- datasets.js: _dbParseOverrides, dbOverrideMenu, dbOverrideAction. Sync panel skipped UI.
- i18n.js: override.* 7 yeni anahtar.

## [1.3.0] - 2026-03-15 -- Denetim Paneli Tefsir + Eksiklik Kontrolu
### Eklenen
- Denetim paneline Tefsir metrigi: bos tefsir sayisi, sure bazli tefsir sutunu, detay listesi.
- Skor hesaplamasi 3 eksenli: meal + roots + tefsir doluluk orani.
### Teknik
- db.py data_audit(): empty_tefsir sorgusu, surah_summary no_tefsir, skor 3-eksenli.
- datasets.js: tefsir metric karti, sure tablosuna tefsir sutunu, detay listesine tefsir eklendi.
- i18n.js: audit.emptyTefsir, audit.emptyTefsirList anahtarlari.

## [1.2.9] - 2026-03-15 -- AI Guvenlik + AV Uyumluluk
### Eklenen
- Kod Sandbox Dogrulayici: Claude urettigi kodda tehlikeli import/cagri engelleme (regex + AST).
- Prompt Injection Temizleyici: HTML icerigindeki 17 farkli injection pattern tespit ve bloklama.
- API Key Maskeleme: Loglar, hata mesajlari ve API yanitlarinda key sizintisi onleme.
- Dosya Butunluk Kontrolu: SHA-256 hash ile generated_parser.py butunluk dogrulamasi.
- AST Dogrulama: ast.parse ile tehlikeli node tespiti (exec, eval, subprocess vb).
### Duzeltilen
- evaluate_js XSS acigi: String interpolation yerine json.dumps ile guvenli key aktarimi.
- get_keys() API: Tam API key ("full") yerine maskelenmis referans ("id") donuyor.
- Hata mesajlarinda API key sizintisi: _scrub_key() ile sk-ant-* ve AIzaSy* pattern temizleme.
### Teknik
- ai_parser.py: _validate_generated_code(), _ast_validate(), _sanitize_prompt_injection(), _scrub_key(), _save_parser_hash(), _verify_parser_hash().
- desktop_app.py: _mask_key() utility, json.dumps XSS fix, error message scrubbing.
- .gitignore: generated_parser.py, .generated_parser.sha256, parser_history/ eklendi.

## [1.2.8] - 2026-03-15 -- Tefsir Grid Editor + Sync Fix
### Eklenen
- DB Grid editorde tefsir_popup sutunu (goruntulenme, duzenleme, JSON format rehberi).
- Tefsir hucre render: segment sayisi badge, JSON tooltip onizleme.
- update_verse() fonksiyonuna tefsir_popup yazma destegi + change_log kaydi.
- i18n: editor.colTefsir, editor.tefsirPlaceholder anahtarlari.
### Duzeltilen
- Sync panelinde 5753 sahte fark (TEFSIR_EKSTRA) gosterimi kaldirildi — bu farklar beklenen/normal veri.
- TEFSIR_EKSTRA diff tipi artik raporlanmiyor (yalnizca TEFSIR_BOS raporlanir).
### Teknik
- db.py update_verse(): tefsir_popup=None parametresi, change_log INSERT, SET clause.
- desktop_app.py _db_update_verse(): tefsir_popup=body.get('tefsir_popup') eklendi.
- datasets.js: tefsir_popup column def (type:'tefsir'), custom render, dbStartEdit JSON okuma.
- sync_check.py: TEFSIR_EKSTRA diff blogu kaldirildi.

## [1.2.7] - 2026-03-15 -- AI Self-Healing Sync Engine + Tefsir Sync
### Eklenen
- ai_parser.py: Claude API entegrasyonu (AIParser class, verse extraction, parser code generation, URL discovery).
- 3 katmanli parse mimarisi: builtin -> AI-uretimi (generated_parser.py) -> canli Claude extraction.
- Tefsir alani senkronizasyona eklendi (TEFSIR_BOS / TEFSIR_EKSTRA diff tipleri).
- site_config.json: Bilinen site yapisi bilgi deposu (Claude konteksti icin).
- KeyManager'a Claude API key destegi (provider alani, testClaudeKey, otomatik tespit).
- Sync paneline AI durum karti, Tefsir sutunu, Parse Method sutunu, Claude key yapilandirma alani.
- Backend: /api/sync/ai-key, /api/sync/ai-key-test, /api/sync/parser-status endpointleri.
- 13 yeni i18n anahtari (sync.fieldTefsir, sync.aiStatus, sync.claude* vb).
### Teknik
- sync_check.py: _builtin_parse() ayrildi, 3-layer fallback, _last_parse_method takibi, AI URL discovery.
- fetch_surah_page: domain degisirse Claude ile yeni URL kesfeder.
- generated_parser.py: Claude tarafindan uretilen parse kodu, parser_history/ ile yedeklenir.
- KeyManager backward-compatible: eski key'ler otomatik olarak provider='gemini' alir.
- Claude API CORS nedeniyle backend uzerinden test edilir (web modunda format kontrolu).

## [1.2.6] - 2026-03-15 -- Senkronizasyon Yonetim Paneli
### Eklenen
- Editor'e admin-only "Senkronizasyon" tab'i eklendi (5 adimli wizard).
- Adim 1: DB yedegi olusturma (backups/ dizinine otomatik kayit).
- Adim 2: 114 sure icin site taramasi (progress bar ile canli takip).
- Adim 3: Fark inceleme tablosu (Arapca/Meal/Dipnot bazinda).
- Adim 4: Duzeltme uygulama (sure bazli otomatik fix).
- Adim 5: WebSocket uzerinden tum client'lara bildirim gondeme.
- Backend API: /api/sync/status, /api/sync/backup, /api/sync/scan, /api/sync/fix, /api/sync/notify.
- WebSocket 'db_sync' mesaj tipi ile canli bildirim destegi.
- 38 yeni i18n anahtari (sync.* namespace).
### Teknik
- sync_check.py modulu desktop_app.py'ye import edildi.
- Yedekler DataEngine/backups/ altinda tarih damgali .db dosyalari olarak saklanir.
- Tarama sure bazli yapilir (114 ayri HTTP istegi, rate-limit uyumlu).

## [1.2.5] - 2026-03-15 -- Kok-Anlam-Turev Kapsamli Guncelleme
### Eklenen
- Morphology'den 4213 yeni turetilmis kelime derived_words'e eklendi (toplam: 9542).
- 4309 turev icin Turkce anlam uretildi (override sozluk + morphology kalip).
- derived_translations: 38168 kayit (9542 x 4 dil: en/es/it/ru) olusturuldu.
- generate_meanings.py: Offline anlam ureticisi (500+ ozel sozluk, gramer kalip motoru).
### Teknik
- Kok kapsami: 1651/1651 (%100), her kokun en az 1 turevi var.
- Morphology gramer etiketleri (ACT_PCPL, PASS_PCPL, VN, PERF, IMPF) + kok anlamlari birlestirilerek anlam uretildi.
- DB tutarlilik: 7 kontrol gecti (referential integrity, bos alan, kapsam).
### Etkilenen Dosyalar
- DataEngine/generate_meanings.py (yeni), DataEngine/quran.db

## [1.2.4] - 2026-03-15 -- Tam DB-Site Senkronizasyonu
### Duzeltilen
- 114 sure / 6236 ayet Sueleymaniye Vakfi sitesiyle tam senkronize edildi.
- 3840 kayit guncellendi (1478 Arapca metin, 2151 meal, 3208 dipnot farki).
- dipnot_parsed ve mapping_data koordinat sistemi korunarak yeniden olusturuldu.
- Dogrulama: 114/114 sure 0 fark ile onaylandi.
### Eklenen
- `sync_check.py`: Tam DB-Site senkronizasyon araci (--fix, --sure, --report).
- deep_normalize(): Bosluk, dipnot referans formati, tirnak normalizasyonu.
- texts_match(): %90 toleransli akilli karsilastirma.
### Teknik
- Kok analizi: 6214/6236 ayet koklu. 22 koksuz ayet (20 huruf-u mukattaa + 2 ozel isim).
- 1651 benzersiz kok, 44718 kok-ayet eslesmesi.
### Etkilenen Dosyalar
- DataEngine/sync_check.py (yeni), DataEngine/quran.db

## [1.2.3] - 2026-03-15 -- Kapsamli Veri Doldurma (Arapca+Dipnot+Koordinat)
### Eklenen
- `fill_verse_data.py`: Arapca metin, meal, dipnot, dipnot_parsed, mapping_data doldurma.
- 67 bos Arapca metin dolduruldu (ayet doluluk %100).
- 347 bos dipnot dolduruldu (865 -> 518, kalan gercekten dipnotsuz ayetler).
- 626 dipnot_parsed alani parse edildi (koordinat sistemi korundu).
- parse_rich_text entegre: dipnot referanslari link/text parcalarina ayrildi.
- mapping_data connections birlestirme: mevcut baglantilari bozmadan yeni eklendi.
### Teknik
- div.qrText (Arapca) + div.trText (meal+dipnot) + span.qrHeader (ayet no).
- Dipnot/meal ayirma: [*] ve [n*] pattern'leri ile otomatik ayristirma.
- --field parametresi ile hedefli alan doldurma (ayet, meal, dipnot, all).
### Etkilenen Dosyalar
- DataEngine/fill_verse_data.py (yeni), DataEngine/quran.db

## [1.2.2] - 2026-03-15 -- Eksik Meallerin Doldurulmasi
### Eklenen
- `fill_missing_meals.py` scripti: Sueleymaniye Vakfi sitesinden eksik mealleri otomatik doldurucu.
- 299 bos meal alani dolduruldu (meal doluluk: %100.0).
- 279 bos dipnot alani dolduruldu (dipnot bos: 1144 -> 865).
- Komsu ayet cross-check (onceki/sonraki meal karsilastirmasi).
### Teknik
- HTML parse (BeautifulSoup): div.qrText + div.trText + span.qrHeader eslestirildi.
- Turk karakterli slug'lar URL-encode ile cozuldu (ASCII slug bos template donuyordu).
- AI kullanilmadi — direkt HTML yapisal parse ile 82 sure islem yapildi.
### Etkilenen Dosyalar
- DataEngine/fill_missing_meals.py (yeni), DataEngine/quran.db

## [1.2.1] - 2026-03-15 -- Client MSI DB Haric + Veri Denetim Paneli
### Eklenen
- Veri Denetim (Audit) tabı: editor'de kalite skoru, metrik kartları, sure bazlı özet tablosu, detay listeleri.
- `/api/db/audit` endpoint: 10 kategori kontrol (boş meal, köksüz ayet, yetim kök, tanımsız kök, FK, çeviri eksikleri).
- `data_audit()` fonksiyonu (db.py): kapsamlı veri bütünlük raporu + yüzdelik skor.
- 26 yeni i18n key (editor.tabAudit + audit.*) + 96 SQLite çeviri satırı (EN/ES/IT/RU).
### Değişiklik
- Client MSI artık quran.db içermiyor (sunucudan alır). Server MSI quran.db dahil.
- setup.py: Server modunda quran.db include_files'a eklendi, client modunda hariç tutuldu.
### Etkilenen Dosyalar
- setup.py, desktop_app.py, db.py, datasets.js, index.html, i18n.js, quran.db

## [1.2.0] - 2026-03-15 -- Release Build (v1.1.5 → v1.2.0)
### Ozet
- HUD Data Explorer navigasyon butonlari (ilk/onceki/sonraki/son ayet, sure gecisi)
- Web modda coklu dil destegi (sql.js WebDB fallback)
- Toolbar tooltip i18n duzeltmesi (admin, layout, perf butonlari)
- Layout menu i18n (galaksi, bulutsu, kup, kure, allah secenekleri)
- Hapax Legomena → Tek Gecen Kok + tooltip
- Editor dil dropdown iyilestirmesi
- MSI installer release build

## [1.1.7] - 2026-03-15 -- Web Dil Desteği + HUD Data Explorer + İyileştirmeler
### Eklenen
- HUD Data Explorer navigasyon butonları: ⏮ İlk Ayet, ◀ Önceki, ▶ Sonraki, ⏭ Son Ayet (sure sınırlarını geçebilir).
- Web modda çoklu dil desteği: i18n.js discover/loadJSON WebDB fallback eklendi.
- loading.js: Web modda WebDB.init() erken çağrılıyor (I18n.init() öncesi).
- web-db.js: getLocales() ve getLocale(langCode) metodları eklendi.
### Değişiklik
- "Hapax Legomena" → "Tek Geçen Kök" olarak değiştirildi + tooltip açıklaması eklendi.
- Editor dil dropdown iyileştirildi: dil adları + bayrak kodları + koyu CSS.
- 4 yeni i18n key (hud.navFirst/navPrev/navNext/navLast) + 16 SQLite çeviri satırı.
- Toolbar tooltip i18n düzeltmesi: admin-btn, layout-btn, layout menü seçenekleri, perf butonu artık dil değiştirince çevriliyor.
- applyPerformanceMode() i18n uyumlu: title artık t() ile, label span'da data-i18n, languageChanged event'i dinliyor.
### Etkilenen Dosyalar
- hud.js, index.html, i18n.js, loading.js, web-db.js, root-analyzer.js, datasets.js, settings.js, quran.db, state.js

## [1.1.6] - 2026-03-15 -- VERİ OKU + Veri Setleri Kaldırıldı & Web SQLite
### Kaldırılan
- "VERİ OKU" (📄) dosya yükleme butonu ve file-input handler kaldırıldı (search.js).
- "📂 Veri Setleri" butonu ve openDatasets redirect kaldırıldı (datasets.js).
- hasCustomData, activeDatasetName, resetToOriginal ölü kodları temizlendi (state.js, search.js).
- auth.js, loading.js: file-input-label referansları temizlendi.
- websocket.js: dataset_saved/deleted/renamed/duplicated ölü WS handler'ları kaldırıldı.
- i18n: header.readData, header.datasets key'leri + 8 SQLite çeviri satırı silindi.
### Eklenen
- web-db.js: Web modda sql.js (WASM) ile quran.db doğrudan tarayıcıda okunuyor.
- data-loader.js: API başarısız olduğunda WebDB fallback eklendi.
- sql.js CDN (v1.11.0) index.html'e eklendi.
### Etkilenen Dosyalar
- index.html, search.js, datasets.js, state.js, auth.js, loading.js, websocket.js, i18n.js, quran.db, data-loader.js, web-db.js (yeni)

## [1.1.5] - 2026-03-15 -- Arapca Klavye + Indirme Diyalogu
### Degisiklik
- editor.arabic: 'ARAPCA' -> 'ARAPCA KLAVYE' olarak yeniden adlandirildi.
- root-analyzer.js: exportJSON ve exportCSV artik pywebview save_file API ile native OS kaydet diyalogu kullaniyor.
- desktop_app.py: save_file CSV dosya tipini de destekliyor.
- 1 yeni i18n key (analyzer.exportSuccess) + 4 dil SQLite.

## [1.1.4] - 2026-03-15 -- Modern Modal Dialog System
### Eklenen
- modalDialog.js: showAlert, showConfirm, showPrompt fonksiyonlari (Promise tabanli).
- Modern modal CSS (animasyonlu, blur backdrop, dark tema).
- 11 yeni i18n key'i (modal.ok/cancel/confirm/info/input, notes.deleteConfirm/linkUrlPrompt/insertLink).

### Degisiklik
- datasets.js: 7 alert/confirm/prompt cagrisi modern modal'a cevrildi.
- auth.js: alert + confirm cagrisi modern modal'a cevrildi.
- notes.js: confirm + prompt cagrisi modern modal'a cevrildi, insertNoteLink async yapildi.
- search.js: alert cagrisi modern modal'a cevrildi.
- Tum browser diyaloglari projenin dark temasina uyumlu hale getirildi.

## [1.1.3] - 2026-03-15 -- Locale SQLite + Admin Log Viewer
### Eklenen
- `ui_translations` ve `locale_meta` tablolari eklendi (db_schema.py).
- `migrate_locales_to_db.py` scripti (4 dil, 924 kayit migrate edildi).
- db.py: `list_ui_languages()`, `get_ui_locale()`, `save_ui_locale()` fonksiyonlari.
- desktop_app.py: `GET /api/db/locales`, `GET/PUT /api/db/locale/{lang}` endpoint'leri.
- DB Grid Editor'e admin-only Log Viewer tabi eklendi (tablo filtresi, sayfalama, arama, badge).
- `get_change_log()` fonksiyonuna sayfalama ve arama destegi eklendi.
- 10 yeni i18n key'i eklendi (TR gomulu + 4 dil SQLite).
- Log badge CSS stilleri eklendi (log-insert, log-update, log-delete).

### Kaldirilan
- `Frontend/locales/EN-en.json`, `ES-es.json`, `IT-it.json`, `RU-ru.json` silindi.
- i18n.js JSON dosya yukleme mantigi API'ye cevrildi.

### Degisiklik
- i18n.js: _loadJSON() ve discover() artik /api/db/locale ve /api/db/locales API'lerinden yukler.
- /api/db/changelog sayfalamali formata guncellendi ({items, total, page, limit, pages, tables}).

## [1.1.2] - 2026-03-15 -- Kok Ceviri Dosyalari Temizligi
### Kaldirilan
- `Frontend/locales/roots_en.json`, `roots_es.json`, `roots_it.json`, `roots_ru.json` silindi (~464 KB).
- Kok cevirileri artik `GET /api/db/root-translations/{lang}` API'sinden SQLite uzerinden yuklenir.

### Eklenen
- `db.py`: `get_root_translations(lang)` fonksiyonu.
- `desktop_app.py`: `GET /api/db/root-translations/{lang}` endpoint'i.

### Degisiklik
- `i18n.js`: `_loadRootTranslations()` artik JSON dosyasi yerine API'den yukler.

## [1.1.1] - 2026-03-15 -- JSON Temizligi
### Kaldirilan
- `Frontend/quran_data.json` (18MB) ve `Frontend/quran_roots.json` (1.5MB) silindi — artik kullanilmiyor.
- `data-loader.js` web modu JSON fallback kaldirildi — her zaman API'den yukler.
- `desktop_app.py` quran_data.json SQLite senkronizasyon mantigi kaldirildi.
- `desktop_app.py` PROTECTED_DATASETS bosaltildi, eski roots endpoint JSON fallback'i kaldirildi.
- `state.js` ve `search.js` activeDatasetName quran_data.json referanslari temizlendi.

## [1.1.0] - 2026-03-15 -- Pure SQLite + DB Grid Editor
### Eklenen
- **Pure SQLite Veri Akisi**: Frontend artik JSON dosyalari yerine `/api/db/data` ve `/api/db/roots-dict` API endpoint'lerinden veri yukler. Web modunda JSON fallback korundu.
- **DB Grid Editor**: JSON textarea editor tamamen kaldirildi, yerine profesyonel veritabani grid editor'u eklendi. 3 sekme (Ayetler, Kokler, Ceviriler), sayfalama (50/sayfa), arama, Arapca klavye, satir ici duzenleme, kok CRUD, FK butunluk kontrolu.
- **Sayfalamali API**: `GET /api/db/verses`, `/api/db/roots-list`, `/api/db/translations` -- page/limit/search parametreleri.
- **CRUD API**: `PUT /api/db/verse/{id}`, `PUT /api/db/verse/{id}/roots`, `PUT /api/db/root/{key}`, `POST /api/db/root`, `DELETE /api/db/root/{key}` -- changelog kaydi ile.
- **Rol Tabanli Erisim**: admin=tam CRUD, editor=meal+dipnot, viewer=salt okunur.
- **40+ i18n Anahtari**: DB Grid editor icin tum UI metinleri 5 dilde (TR, EN, ES, IT, RU).

### Degisiklik
- `data-loader.js`: Desktop modda API'den veri yukler, web modda JSON fallback.
- `datasets.js`: Tamamen yeniden yazildi (~310 satir). JSON editor -> DB Grid Editor.
- `index.html`: Editor HTML yapisi ve ~80 yeni CSS kurali.
- `i18n.js`: Eski JSON editor key'leri kaldirildi, yeni DB Grid key'leri eklendi.
- `db.py`: 10 yeni fonksiyon. save_roots_bulk ve save_root_translations'dan otomatik JSON export kaldirildi.
- `desktop_app.py`: 12 yeni route handler eklendi.
- 4 locale dosyasi (EN, ES, IT, RU) guncellendi.

### Kaldirilan
- JSON textarea editor (datasets.js eski icerik)
- Otomatik JSON export (CRUD islemlerinde) -- sadece `/api/db/export` ile manuel.

## [1.0.1] - 2026-03-15
### Duzeltme
- **Thread-Safety**: SQLite baglantisi `check_same_thread=False` + `threading.Lock` ile thread-safe hale getirildi. ThreadingMixIn HTTP handler'lari artik DB endpoint'lerine erisebiliyor.
- **Dataset Yolu**: `quran_data.json` ve `quran_roots.json` icin `_get_dataset`/`_save_dataset` artik `ROOT_DIR` (Frontend/) kullanir, `DATASETS_DIR` degil.

### Eklenen
- **`/api/db/export`**: Admin tarafindan SQLite'tan tum JSON dosyalarini yeniden olusturma endpoint'i.
- **Graceful Shutdown**: Sunucu kapanirken `close_db()` cagrilarak SQLite baglantisi duzgun kapatilir.
- **API Test Suite**: `DataEngine/test_api.py` — 30 test: auth, DB stats/integrity/changelog/export, roots save, auth guards.

## [1.0.0] - 2026-03-15 — MAJOR RELEASE: SQLite Veritabani Migrasyonu
### Eklenen
- **SQLite Veritabani**: Tum Kur'an verisi artik SQLite veritabaninda saklanir (tek kaynak, single source of truth). 7 tablo: `verses` (6236), `roots` (1651), `verse_roots` (44718), `derived_words` (5329), `root_translations` (6604), `derived_translations` (20869), `change_log`.
- **Otomatik Butunluk**: FOREIGN KEY kisitlamalari, 5 trigger ile otomatik degisiklik kaydı (audit trail).
- **Hibrit Mimari**: SQLite backend → otomatik JSON export → Frontend degisikliksiz okur.
- **DataEngine/db_schema.py**: Sema tanimlari, baglanti yonetimi, butunluk raporlama.
- **DataEngine/db.py**: CRUD islemleri (get_root, update_root, save_roots_bulk, set_verse_roots, save_root_translations), JSON export (export_quran_data, export_quran_roots, export_locale_roots, export_all), butunluk kontrolu (check_integrity), degisiklik gecmisi (get_change_log), istatistikler (get_stats).
- **DataEngine/json_to_sqlite.py**: JSON → SQLite migrasyon scripti. Tek seferlik calistirma, sifir FK ihlali ile tamamlandi.
- **API Endpoints**: `GET /api/db/integrity` (admin — butunluk kontrolu), `GET /api/db/stats` (istatistikler), `GET /api/db/changelog` (degisiklik gecmisi).
- **Sunucu Baslangic**: SQLite veritabani sunucu baslatildiginda otomatik inisialize edilir.
- **Dataset-DB Senkronizasyonu**: `quran_data.json` kaydedildiginde ayet-kok iliskileri otomatik SQLite'a senkronize edilir.

### Degisiklik
- `_save_roots`: SQLite (`quran_db.save_roots_bulk`) uzerinden calisir, JSON'a fallback.
- `_save_locale`: `roots_{lang}.json` kayitlari SQLite (`quran_db.save_root_translations`) uzerinden yapilir.
- `.gitignore`: `quran.db`, `quran.db-wal`, `quran.db-shm` eklendi (kullanici tarafinda uretilir).
- Versiyon numaralama: v0.x → v1.x gecisi (MAJOR seri).

## [0.43.7] - 2026-03-14
### Düzeltme
- **Kök Renklendirme**: Fatiha 1:1 'بسم' kelimesi kökü `سمو` ile eşleşmiyordu (tek harfli ön ek sıyırma eşiği > 3 iken >= 3'e, zayıf harf indirgeme >= 3 iken >= 2'ye düşürüldü).

### Eklenen
- **JSON DB Yetkilendirme**: `quran_data.json` ve `quran_roots.json` korumali dosya olarak işaretlendi — sadece admin düzenleyebilir/silebilir/yeniden adlandırabilir.
- **POST /api/roots**: Kök sözlüğü sunucu tarafında kaydetme endpoint'i (sadece admin).
- **Değişiklik Geçmişi**: Dataset, locale ve roots kaydetme işlemlerinde `_meta._history[]` dizisine otomatik diff kaydı (kullanıcı, zaman, önceki/sonraki özet). Maksimum 50 giriş.
- **Editör Yetkilendirme UI**: Viewer rolünde ve korumali dosyalarda (admin değilse) kaydet butonu devre dışı.

## [0.43.6] - 2026-03-14
### Eklenen
- **Loglama Sistemi**: `DataEngine/logger.py` — SYSTEM, AUTH, CRUD kategorilerinde merkezi loglama modulu. RotatingFileHandler (5MB x 5 yedek), yapılandırılmış key=value formatı.
- **SYSTEM Logları**: Sunucu başlatma/durdurma, WebSocket yaşam döngüsü, config yükleme, pencere hataları, HTTP istek logları.
- **AUTH Logları**: Giriş başarılı/başarısız (IP ile), çıkış, kullanıcı CRUD, rol değişikliği, şifre değişikliği.
- **CRUD Logları**: Dataset kaydetme/silme/yeniden adlandırma/çoğaltma, locale kaydetme, not kaydetme/silme, API anahtarı ekleme/kaldırma.
- **Log API**: `GET /api/logs?category=&limit=&level=` — admin log görüntüleme endpoint'i.
- Tüm `print()` ifadeleri `log_system` çağrılarıyla değiştirildi.

## [0.43.5] - 2026-03-14
### Düzeltme
- **Çok Dilli Kök Senkronizasyonu**: 4 dildeki kök çeviri dosyaları (`roots_en/es/it/ru.json`) `quran_roots.json` ile tam hizalandı. Her dilde 573 kullanılmayan giriş temizlendi, 85 yeni kökün 4 dilde çevirisi eklendi, 8 denormalize varyant çevirisi kurtarıldı. Tüm diller artık 1651 giriş.
- **Locale Sync Script**: `DataEngine/sync_locale_roots.js` — tüm dil kök dosyalarını otomatik senkronize eden araç eklendi.

## [0.43.4] - 2026-03-14
### Düzeltme
- **Kök Veri Senkronizasyonu**: `quran_data.json` ve `quran_roots.json` dosyaları `quran-morphology.txt` referans alınarak tam senkronize edildi. 96 ayette kök düzeltmesi yapıldı (hemze/elif normalizasyonu, boşluklu format düzeltmesi). Sözlüğe 85 eksik kök eklendi, 573 kullanılmayan giriş temizlendi. Üç kaynak artık tam eşleşiyor: 1651 benzersiz kök.
- **Reconciliation Script**: `DataEngine/root_reconciliation.js` — morphology tabanlı otomatik kök senkronizasyon aracı eklendi.

## [0.43.3] - 2026-03-14
### Düzeltme
- **Kök Renklendirme Algoritması**: Yanlış pozitifler düzeltildi (2 harfli indirgenmiş kökler çok geniş eşleşiyordu → minimum 3 harf sınırı). Fiil önekleri (يـ/تـ/نـ + سـ/سيـ) ve zamir/fiil sonekleri (هم/ها/ون/ين/وا vb.) desteği eklendi.
- **Duplike Ayet Kök Hizalama**: Uthmani/Diyanet hat farkıyla iki kez bulunan ~94 ayetin kök ataması düzeltildi — yükleme sırasında Uthmani girişin kökleri Diyanet girişe kopyalanıyor.
### Temizlik
- **JSON Veri Arşivleme**: Kullanılmayan `quran_data_backup.json` ve `full_quran_rich_map.json` dosyaları `archive/data/` altına taşındı, `.gitignore`'a eklendi.
- **Copilot Direktifi**: İkili kök veritabanı (quran_data + quran_roots) senkronizasyon kuralları eklendi.

## [0.43.2] - 2026-03-14
### Düzeltme
- **HUD Kök Renklendirme**: HUD panelindeki Arapça metin kök renklendirmesi düzeltildi — inline renklere `!important` eklenerek CSS çakışması önlendi (tooltip doğru çalışıyordu, HUD tüm beyaz gösteriyordu)

## [0.43.1] - 2026-03-14
### Düzeltme
- **TTS Çok Dilli Prompt**: Her locale kendi dilinde TTS prompt'u taşıyor (`tts.prompt`). Eski `tts.promptTR` + `tts.promptTranslate` kaldırıldı. İleride meal dili değiştiğinde TTS doğru dilde okuyacak.

## [0.43.0] - 2026-03-14
### Yeni Özellik
- **Ayet+Kök Birleşik Panel**: Ayet ve Kökler sekmeleri birleştirildi — kök badge'leri ayetin altında, renklendirme bağlamıyla birlikte görünüyor
- **TTS Çok Dil Desteği**: Gemini TTS artık tüm dillerde çalışıyor (meal metni her zaman Türkçe olduğu için çeviri isteği kaldırıldı)
- **Gelişmiş Kök Renklendirme**: Taa marbuta (ة→ت) normalizasyonu, Arapça ön ek soyma (و/ف/ب/ل/ك/ال), kelime uzunluk toleransı artırıldı

### Düzeltme
- **Kod Çelişmezlik Direktifi**: Copilot kurallarına yapılar arası kod çelişmezlik ilkesi eklendi

## [0.42.5] - 2026-03-14
### Dokümantasyon & Güvenlik
- **Mimari Dokümantasyon**: Copilot direktiflerine 3 katmanlı çalışma modları tablosu eklendi (Server / Client-Terminal / Web)
- **API Key Güvenlik Kuralları**: `.env` commit yasağı, hardcoded key yasağı, `AIzaSy` tarama kuralı direktiflere eklendi
- **Web Modu TTS Kuralı**: Web modunda `KeyManager` (localStorage) tek API key kaynağı olduğu belgelendi
- **Desktop .env Senkronizasyon**: `_sync_env_key_to_stores` fonksiyonunun çalışma mantığı belgelendi

## [0.42.4] - 2026-03-14
### Düzeltme
- **Besmele Ses Kesilmesi**: Desktop modda besmele sesi yarım kalıyordu — `fadeBesmeleAudio()` artık desktop modda `stop_besmele()` çağırmıyor, ses doğal sonuna kadar çalıyor
- **Uygulama İkonu**: pywebview 6.1 `icon` parametresi desteklemediği için Win32 ctypes API (`LoadImageW` + `SendMessageW` + `WM_SETICON`) ile pencere ikonu ayarlanıyor
- **TTS API Anahtarı Otomatik Yükleme**: `.env` dosyasındaki `API_KEY` otomatik olarak hem `.api_keys` dosyasına hem JS `KeyManager` localStorage'ına ekleniyor
- **Ölü Kod Temizliği**: `editorAddDipnot` referansları datasets.js'den kaldırıldı

## [0.42.2] - 2026-03-14
### Düzeltme
- **Besmele Ses Dosyası Dil Uyumu**: Desktop modda başlangıçta seçili dilin besmele sesi çalınıyor (leveldb hack → `.last_lang` dosyası)
- **Editör roots_*.json Filtresi**: Kök çeviri dosyaları locale editör tablarında görünmüyor
- **Hardcoded Türkçe Düzeltmesi**: "Kök Analiz Raporu", "Tam Analiz Paneli", "Kök Analiz Motoru" → `data-i18n` attribute

## [0.42.1] - 2026-03-14
### Yeni Özellik
- **Kapsamlı Bayrak Altyapısı**: `flags.js` ile ~42 ülke bayrağı SVG olarak hazır — yeni dil eklenince dropdown'da otomatik bayrak görünür
- **Bilinmeyen Dil Fallback**: Tanımlanmamış ülke kodları için hash renk + dil kodu placeholder SVG üretir
- **Copilot Direktifleri Güncellemesi**: i18n kuralları, bayrak sistemi, yeni dil ekleme kontrol listesi, cp1254 uyarısı, script yükleme sırası dokümante edildi

### Değişiklik
- `i18n.js` dahili `_flagSVGs` kaldırıldı → `CountryFlags.get()` delegasyonu
- `.github/copilot-instructions.md` tamamen yeniden yazıldı (SemantikGalaksi özel)

## [0.42.0] - 2026-03-14
### Yeni Özellik
- **Kök Anlamları Çoklu Dil Çevirisi**: 2139 kök anlamı Gemini API ile EN/RU/IT/ES dillerine toplu çeviri (50 kök/batch, otomatik retry)
- **JSON Editör Locale Sekmeleri**: Dil dosyaları JSON editörde düzenlenebilir, CRUD API (`/api/locale/`) ile kayıt
- **SVG Ülke Bayrakları**: Dil dropdown'da inline SVG bayraklar (Windows WebView2 emoji uyumu)
- **Bayrak SDF Shader**: 5 ülke bayrağı GLSL SDF fonksiyonu (TR hilal-yıldız, EN Union Jack, RU üç bant, IT dikey şerit, ES arma) — gezegen kaplama olarak dil bazlı
- **Dil Bazlı Bayrak Texture**: Seçili dile göre tüm gezegen kaplamalarında ilgili bayrak sembolü (Fatiha hariç — daima Türk bayrağı)
- **Besmele TTS Sesleri**: 4 dilde Gemini TTS ile besmele WAV dosyaları oluşturuldu (EN/RU/IT/ES)
- **i18n Tamamlama**: API key durum metinleri, auth hatası, not başlığı, Zipf analiz notları i18n sistemine taşındı (~8 yeni key)

### Düzeltme
- **Windows cp1254 Encoding**: Python TTS/çeviri scriptlerinde emoji → ASCII değişimi (arka plan süreç uyumu)
- **Locale Dosya Tutarlılığı**: 4 locale dosyasında 198 çeviri anahtarı senkronize

## [0.41.1] - 2026-03-14
### Düzeltme
- **i18n Eksik Çeviriler**: Başlık (Kur'an-ı Kerim Kelime Kök Uzayı), arama placeholderı, sahne istatistikleri (9 etiket + 9 tooltip), HUD butonları (Seslendir, Sure, Yapay Zekâ Analizi), tooltip (Kök Bağlantısı), arama sonuçları (AYET/SURE) artık dil değişimine uyuyor
- **TTS Dil Desteği**: Gemini TTS ve tarayıcı TTS seçili dile göre çalışıyor — TR dışında çevir+oku promptı, browser speech lang haritası
- **Layout/Perf Etiketleri**: Galaksi/Bulutsu/Küp/Küre ve Yüksek/Düşük etiketleri çevriliyor
- **~40 yeni çeviri anahtarı** tüm locale dosyalarına eklendi (EN/RU/IT/ES)

## [0.41.0] - 2026-03-14
### Yeni Özellik
- **Çoklu Dil Desteği (i18n)**: Tüm UI metinleri 5 dile çevrildi (Türkçe, İngilizce, Rusça, İtalyanca, İspanyolca)
- **i18n Motoru**: Gömülü Türkçe fallback, JSON locale dosyaları, `t(key, params)` fonksiyonu, `data-i18n` DOM attribute desteği
- **Otomatik Dil Algılama**: Tarayıcı/OS diline göre otomatik seçim, localStorage hatırlama
- **Header Dil Seçici**: Bayraklı dropdown menü ile anlık dil değiştirme
- **Dil Bazlı Besmele**: Her dilde besmele ses dosyası desteği (`besmele_en.wav` vb.), Gemini TTS üretici script
- **Auto-Discover**: Kullanıcı `FR-fr.json` gibi yeni dil dosyası eklerse otomatik keşfedilir
- **Çeviri Şablonu**: Boş şablon indirme ile topluluk çevirisi desteği
- **Yedek + MSI**: Locale dosyaları yedeğe ve MSI build’e dahil
- **Etkilenen dosyalar:** `Frontend/js/i18n.js` (yeni), `Frontend/locales/*.json` (yeni), `DataEngine/generate_besmele_i18n.py` (yeni), `Frontend/index.html`, `Frontend/js/hud.js`, `Frontend/js/settings.js`, `Frontend/js/root-analyzer.js`, `Frontend/js/datasets.js`, `Frontend/js/loading.js`, `DataEngine/desktop_app.py`, `setup.py`, `DataEngine/updater.py`

## [0.40.2] - 2026-03-13
### İyileştirme
- **Tüm Kitap Özeti (Big Picture)**: HUD Analiz sekmesine "Büyük Resim" bölümü eklendi — her ayet görüntülenirken kitap geneli bağlamı (2139 kök, 6236 ayet, Zipf α/R², en yaygın 5 kök, en güçlü 3 köprü kök) üstte kompakt kart olarak sunulur
- **Performans cache**: Kitap geneli metrikleri cache'lenir, her HUD açılışında yeniden hesaplanmaz
- **Etkilenen dosyalar:** `Frontend/js/root-analyzer.js`, `Frontend/index.html`

## [0.40.1] - 2026-03-13
### Yeni Özellik
- **Kök Analiz Motoru**: 6 analiz katmanlı kapsamlı kök analiz modülü — Zipf frekans dağılımı, co-occurrence matrisi, sure-kök yoğunluk haritası, ağ metrikleri (derece, merkezilik, köprü gücü), kök ailesi kümeleme, Canvas 2D grafikler, JSON/CSV dışa aktarım
- **HUD 5. Sekme (Analiz)**: Her ayet için kök rank, yüzdelik dilim, çapraz sure bağlantı özeti
- **🔬 Toolbar Butonu**: Tam ekran analiz paneli açma
- **Etkilenen dosyalar:** `Frontend/js/root-analyzer.js` (yeni), `Frontend/index.html`, `Frontend/js/hud.js`

## [0.40.0] - 2026-03-13
### Release
- **v0.40.0 Release**: HUD Slider Panel (soldan kayan modern slider, 4 sekmeli navigasyon, floating toggle butonu) + yedekleme sistemi %APPDATA% uyumu içeren kararlı sürüm
- **Etkilenen dosyalar:** `Frontend/index.html`, `Frontend/js/hud.js`, `Frontend/js/settings.js`, `Frontend/js/tooltip.js`, `DataEngine/updater.py`, `README.md`

## [0.39.6] - 2026-03-13
### Düzeltme
- **Floating HUD Toggle Butonu**: Panelden bağımsız, sol kenarda sabit duran aç/kapat butonu eklendi — bir ayet seçildikten sonra her zaman görünür, panel açıkken panelle birlikte kayar
- **Etkilenen dosyalar:** `Frontend/index.html`, `Frontend/js/hud.js`

## [0.39.5] - 2026-03-13
### İyileştirme
- **HUD Açma Düğmesi**: Header'ın sağ tarafına 📋 HUD toggle butonu eklendi
- **Blur Tamamen Kaldırıldı**: Panel ve backdrop üzerindeki tüm `backdrop-filter: blur` efektleri kaldırıldı, uzay net görünüyor
- **Etkilenen dosyalar:** `Frontend/index.html`, `Frontend/js/hud.js`

## [0.39.4] - 2026-03-13
### Düzeltme
- **HUD Header Çakışması**: Slider panel artık header'ın altından başlıyor (`top: 57px`), header'ın arkasında kalmıyor
- **Etkilenen dosya:** `Frontend/index.html`

## [0.39.3] - 2026-03-13
### İyileştirme
- **HUD Sol Tarafa Taşındı**: Slider panel sağdan sola taşındı, drag handle ve accent bar sağ kenara, swipe yönü sola uyarlandı
- **Backdrop Blur Kaldırıldı**: HUD açıldığında arka planda blur efekti yok, sadece hafif karartma
- **Etkilenen dosyalar:** `Frontend/index.html`, `Frontend/js/hud.js`, `Frontend/js/tooltip.js`

## [0.39.2] - 2026-03-13
### İyileştirme
- **HUD Slider Modu**: Bilgi paneli sağdan kayan modern slider tasarımına dönüştürüldü — glassmorphism arka plan, animasyonlu accent bar, drag handle, sekmeli navigasyon (Ayet/Kökler/Bağlantılar/İstatistik), backdrop overlay, mobil swipe desteği
- **Etkilenen dosyalar:** `Frontend/index.html`, `Frontend/js/hud.js`, `Frontend/js/settings.js`, `Frontend/js/tooltip.js`

## [0.39.1] - 2026-03-13
### Düzeltme
- **Yedekleme Sistemi %APPDATA% Uyumu**: `updater.py` yedekleme fonksiyonları eski kurulum dizini yerine `%APPDATA%/SemantikGalaksi` altından veri okuyor ve yedek ZIP'leri artık `%APPDATA%/SemantikGalaksi/backups/` altında saklanıyor — MSI kaldırılsa bile yedekler korunur
- **Etkilenen dosya:** `DataEngine/updater.py`

## [0.39.0] - 2026-03-13
### Release
- **v0.39.0 Release**: README kapsamlı güncelleme + ay-yıldız ikon + APPDATA veri koruması + mobil destek içeren kararlı sürüm
- **Etkilenen dosyalar:** Tüm proje

## [0.38.1] - 2026-03-13
### Dökümantasyon
- **README Kapsamlı Güncelleme**: Öne Çıkan Özellikler'e 4 yeni bölüm (APPDATA koruması, mobil destek, uygulama ikonu, kullanıcı verileri), Mimari diyagramında %APPDATA% veri katmanı ayrımı, Proje Yapısı'na yeni dosyalar, MSI bölümü çift build + ikon + APPDATA, Sürüm Geçmişi v0.35–0.38, Teknoloji Yığını'na cx_Freeze
- **Etkilenen dosya:** `README.md`

## [0.38.0] - 2026-03-13
### Release
- **v0.38.0 Release**: Uygulama ikonu (ay-yıldız) + kullanıcı verileri %APPDATA% koruması içeren kararlı sürüm
- **Etkilenen dosyalar:** `setup.py`, `app_icon.ico`, `DataEngine/desktop_app.py`

## [0.37.1] - 2026-03-13
### İyileştirme
- **Uygulama İkonu**: Ay-yıldız tasarımlı uzay temalı ikon eklendi — EXE, MSI installer, masaüstü ve başlat menüsü kısayollarında görünür
- **Etkilenen dosyalar:** `app_icon.ico`, `setup.py`

## [0.37.0] - 2026-03-13
### Release
- **v0.37.0 Release**: Kullanıcı verileri artık %APPDATA% altında korunuyor — MSI kaldırılsa bile notlar, veri setleri ve API anahtarları güvende
- **Otomatik Migrasyon**: Eski kurulum dizinindeki veriler ilk çalıştırmada yeni konuma kopyalanır
- **Etkilenen dosya:** `DataEngine/desktop_app.py`

## [0.36.1] - 2026-03-13
### İyileştirme
- **Kullanıcı Verileri Koruması**: Notlar, veri setleri, API anahtarları ve config artık `%APPDATA%/SemantikGalaksi` altında saklanıyor — MSI kaldırılsa bile veriler korunur
- **Otomatik Migrasyon**: Eski kurulum dizinindeki mevcut veriler ilk çalıştırmada otomatik olarak yeni konuma kopyalanır
- **Etkilenen dosya:** `DataEngine/desktop_app.py`

## [0.36.0] - 2026-03-13
### Release
- **v0.36.0 Release**: Mobil iyileştirmeler ve düzeltmeler içeren kararlı sürüm
- **Etkilenen dosyalar:** Tüm proje

## [0.35.3] - 2026-03-13
### Düzeltme
- **Mobil Landscape Header**: Header butonları artık mobil yatay modda ekrana sığıyor — label'lar gizlenir, butonlar ve padding küçültülür (`max-height: 500px` media query)
- **Etkilenen dosya:** `Frontend/index.html`

## [0.35.2] - 2026-03-13
### Düzeltme
- **Mobil Touch Desteği**: Mobilde çizgilere ve kürelere dokunma artık çalışıyor — `touchend` (tıklama) ve `touchmove` (hover/tooltip) event'leri eklendi
- **Etkilenen dosya:** `Frontend/js/scene-init.js`

## [0.35.1] - 2026-03-13
### İyileştirme
- **Mobil Landscape Zorlama**: Mobil cihazlarda uygulama yalnızca yatay modda çalışır — dikey modda “Cihazınızı Yatay Çevirin” uyarısı gösterilir
- **Web Mod Buton Kısıtlaması**: Web modda "Veri Oku", "Veri Setleri" ve "JSON Editör" butonları soluklaştırılıp devre dışı bırakılır, üstüne gelindiğinde "Lokal çalışma versiyonunda kullanılabilir" tooltip gösterilir
- **Etkilenen dosyalar:** `Frontend/index.html`, `Frontend/js/loading.js`

## [0.35.0] - 2026-03-13
### Release
- **v0.35.0 Release**: TTS düzeltmesi + Otomatik güncelleme sistemi içeren kararlı sürüm
- **Otomatik Güncelleme**: GitHub Release kontrolü, ZIP yedekleme (uygulama klasörü/backups/), sessiz MSI kurulumu
- **TTS Fix**: `temperature:0` kaldırıldı (HTTP 500 hatasına neden oluyordu)
- **Etkilenen dosyalar:** `DataEngine/updater.py`, `DataEngine/desktop_app.py`, `setup.py`, `Frontend/js/audio.js`, `Frontend/besmele.wav`

## [0.34.4] - 2026-03-13
### Düzeltme
- **TTS Düzeltme**: `temperature: 0` parametresi Gemini TTS API'da HTTP 500 hatasına neden oluyordu — kaldırıldı, TTS yeniden çalışır durumda
- **Besmele Yenileme**: `besmele.wav` yeni API anahtarı ile yeniden oluşturuldu
### Özellik
- **Otomatik Güncelleme Sistemi**: Masaüstü EXE açılışta GitHub Release API üzerinden yeni sürüm kontrolü yapar. Güncelleme varsa bildirim gösterir, kullanıcı onaylarsa mevcut verileri (webview_data, notes, config.json, datasets, DB) ZIP olarak yedekler ve yeni MSI'yı indirip kurar. Veri kaybı olmaz.
- **Etkilenen dosyalar:** `Frontend/js/audio.js`, `DataEngine/generate_besmele_audio.py`, `Frontend/besmele.wav`, `DataEngine/updater.py` (yeni), `DataEngine/desktop_app.py`, `setup.py`

## [0.34.3] - 2026-03-13
### İyileştirme
- **TTS Ses Tutarlılığı**: `temperature: 0` eklendi — Gemini TTS artık deterministik ses üretiyor, her çağrıda aynı kararlı ses tonu
- **API Temizliği**: İstek gövdesinden gereksiz `model` alanı kaldırıldı (URL'de zaten mevcut)
- **Etkilenen dosyalar:** `Frontend/js/audio.js`, `DataEngine/generate_besmele_audio.py`

## [0.34.2] - 2026-03-13
### Düzeltme
- **HUD Kök Detay Paneli**: Üstteki köklere tıklandığında türemiş kelimeler paneli artık köklerin hemen altında açılıyor (en alta düşme sorunu giderildi)
### İyileştirme
- **MSI Derleme Politikası**: Patch 1-4 arası sadece git push, patch 5'te MINOR artırılıp release derlemesi yapılır
- **Etkilenen dosyalar:** `Frontend/js/tooltip.js`, `.github/copilot-instructions.md`

## [0.34.1] - 2026-03-13
### Düzeltme
- **TTS Ses Kalitesi**: Besmele ile birebir aynı ses pipeline'ı — PCM normalizasyon (peak→28000) eklendi, prompt "duayı" tonuyla eşlendi, cılız ses sorunu giderildi
- **Etkilenen dosya:** `Frontend/js/audio.js`

## [0.34.0] - 2026-03-12
### Özellik
- **Son Konum Hafızası**: Kullanıcının son ziyaret ettiği ayet `localStorage`'a kaydedilir — uygulama yeniden açıldığında Fatiha yerine kaldığı yerden devam eder (EXE + Web)
- **Etkilenen dosyalar:** `Frontend/js/warp.js`, `Frontend/js/data-loader.js`

## [0.33.3] - 2026-03-12
### İyileştirme
- **GitHub Release Dual MSI**: `release.yml` artık hem Server hem Client MSI üretip release'e ekliyor — tek MSI yerine iki paket yayınlanıyor
- **Etkilenen dosya:** `.github/workflows/release.yml`

## [0.33.2] - 2026-03-12
### Performans
- **Yıldız Partikülleri Kaldırıldı**: 120.000 yıldız partikülü ve shader sistemi kaldırıldı — milkyway.jpg skybox + nebula bulutları yeterli arka plan sağlıyor, gereksiz GPU yükü ortadan kalktı
- **Etkilenen dosyalar:** `Frontend/js/scene-init.js`, `Frontend/js/warp.js`, `Frontend/js/state.js`

## [0.33.1] - 2026-03-12
### Düzeltme
- **Seslendirme Kesintisi**: Mouse hareket edince çalan ses artık kesilmiyor — `hideTooltip` ve `closeHudTooltip`'ten `stopAudio()` çağrısı kaldırıldı
- **AI TTS Ses Kalitesi**: Seslendirme sesi Charon → Orus olarak değiştirildi, besmele ile aynı kaliteli Türkçe prompt eklendi
### İyileştirme
- **HUD İstatistik Konumu**: Kök istatistikleri HUD panelinde en alta taşındı — Semantik Bağlantılar listesinin altında ayrı bölüm olarak gösterilir
- **Etkilenen dosyalar:** `Frontend/js/tooltip.js`, `Frontend/js/audio.js`, `Frontend/index.html`

## [0.33.0] - 2026-03-12
### Özellik
- **MSI Server/Client Modu**: Kurulum sırasında Server veya Client seçimi — Client modunda JSON veri dosyaları hariç tutulur (sunucudan alınır)
- **Besmele Meali Güncelleme**: Açılış ekranı Süleymaniye Vakfı mealine güncellendi — "İyiliği sonsuz, ikramı bol Allah'ın adıyla"
- **Kök Renk Paleti İyileştirme**: 11 hue → 16 ayrık HSL renk, index bazlı atama — aynı sayfadaki kökler asla aynı rengi almaz
- **Etkilenen dosyalar:** `setup.py`, `build_msi.bat`, `Frontend/index.html`, `Frontend/js/constants.js`, `Frontend/js/hud.js`, `Frontend/js/highlight.js`, `DataEngine/generate_besmele_audio.py`

## [0.32.2] - 2026-03-12
### Düzeltme
- **Zayıf Harf Eşdeğerlik Kontrolü**: İndirgenmiş kök eşleşmesinde (weak letter drop) ا/و/ي eşdeğerliği devre dışı bırakıldı — `سحروا`→`وحي` gibi sahte eşleşmeler engellendi
- **Etkilenen dosya:** `Frontend/js/highlight.js`

## [0.32.1] - 2026-03-12
### Düzeltme
- **Arapça Kök Vurgulama**: Şedde (ّ) harfi artık doğru işleniyor — tekrarlı kök harfleri (ربب, حيي) eşleşebiliyor
- **Yanlış Pozitif Engelleme**: Span kontrolü ve kelime uzunluk kısıtı eklendi — uzak harflerle sahte eşleşmeler engellendi
- **Etkilenen dosya:** `Frontend/js/highlight.js`

## [0.32.0] - 2026-03-12
### Özellik
- **Sure Seslendirme**: HUD paneline mor 📖 buton eklendi — Süleymaniye Vakfı MP3 ile tam sure dinleme
- **Ayet TTS Ayrımı**: Mevcut ▶ butonu eski davranışa döndürüldü (Gemini TTS → Tarayıcı TTS), MP3 ayrı butona taşındı
- **Eksik Dipnot Bildirimi**: Dipnotu bulunmayan ayetlerde bilgilendirme mesajı gösterilir
- **Etkilenen dosyalar:** `Frontend/js/hud.js`, `Frontend/index.html`

## [0.31.1] - 2026-03-12
### Düzeltme
- **Referans Düzeltmeleri**: 3 hatalı ayet referansı düzeltildi
  - `2:173`: `16:145` → `16:115` (Nahl 16/115)
  - `74:56`: `81:30` → `81:29` (Tekvir 29 ayet)
  - `76:30`: `81:30` → `81:29` (Tekvir 29 ayet)
- Hadis, sayfa ve oran referanslarına dokunulmadı (referans bütünlüğü korundu)
- **Etkilenen dosya:** `Frontend/quran_data.json`

## [0.31.0] - 2026-03-12
### Özellik
- **Zengin Veri Entegrasyonu**: `full_quran_rich_map.json` verileri `quran_data.json` ile birleştirildi (6236 node korundu)
  - `dipnot_parsed`: Yapılandırılmış dipnotlar — tıklanabilir ayet referans linkleri (warp navigasyonu)
  - `mapping_data`: Çapraz referans haritası — her ayetin tefsir bazlı bağlantıları
  - `tefsir_popup`: Detaylı tefsir içeriği (metin + ayet linkleri)
  - `audio`: Süleymaniye Vakfı ses dosyası URL'leri (6088 ayet)
- **Zengin Dipnot Gösterimi**: HUD dipnot alanı artık `dipnot_parsed` ile render edilir — ayet referansları tıklanabilir link olarak gösterilir, tıklayınca ilgili ayete warp yapılır
- **Doğrudan Ses Oynatma**: `audio` URL'si mevcutsa öncelikli olarak MP3 dosyası oynatılır (fallback: Gemini TTS → Tarayıcı TTS)
- **Etkilenen dosyalar:** `Frontend/quran_data.json`, `Frontend/js/hud.js`

## [0.30.4] - 2026-03-11
### İyileştirme
- **MSI Boyut Optimizasyonu**: Gereksiz paketler exclude edildi, 32.5 MB → 15.9 MB
  - Çıkarılan: numpy, PIL/Pillow, pygments, IPython, PyInstaller, prompt_toolkit, jedi, parso, matplotlib, scipy, pandas
- **Etkilenen dosyalar:** `setup.py`

## [0.30.3] - 2026-03-10
### İyileştirme
- **Stats Panel Tooltip**: İstatistik panelindeki her satıra hover tooltip eklendi; her metriğin ne anlama geldiği açıklanıyor
- Grid yapıdan flex satır yapısına geçildi, `.stat-row` hover efekti ve CSS `::after` tooltip eklendi
- **Etkilenen dosyalar:** `Frontend/index.html`

## [0.30.2] - 2026-03-10
### İyileştirme
- **Tek Kaynak Versiyon Sistemi**: `VERSION` dosyası tek kaynak; `setup.py`, `build_msi.bat`, `index.html` otomatik okur
  - `VERSION` dosyasını değiştirmek tüm sistemi günceller
  - `build_msi.bat` build öncesi `state.js`'i otomatik senkronize eder
  - `index.html` badge'i `APP_VERSION` global değişkeninden dinamik doldurulur
- **Etkilenen dosyalar:** `VERSION` (yeni), `setup.py`, `build_msi.bat`, `Frontend/js/state.js`, `Frontend/index.html`

## [0.30.1] - 2026-03-10
### Düzeltme
- **Loading Screen Opaklık**: Açılış ekranı arka planı `rgba(0,0,0,0.82)` → `#000` (tam opak) yapıldı; arkadaki Three.js sahnesi artık loading sırasında görünmüyor
- **Etkilenen dosyalar:** `Frontend/index.html`

## [0.30.0] - 2026-03-10
### İyileştirme
- **Metrik Paneli Varsayılan Görünüm**: İstatistik paneli artık ilk açılışta görünür, kullanıcı ✕ ile kapatabilir
- **HUD Font Boyutu Artışı**: Küçük ekranlarda okunamayan metinler düzeltildi
  - KOORDİNAT: 9px → 11px (mobil), 10px → 12px (masaüstü)
  - Sülâsi Kök Analizi: 8px → 11px (mobil), 9px → 12px (masaüstü)
  - Semantik Bağlantılar: 9px → 11px (mobil), 12px (masaüstü)
  - Kur'an geneli: 9px → 11px
  - Ayet/Sure/Oran etiketleri: 8px → 10px
  - En Çok Geçtiği Sureler: 8px → 10px
  - root-pron: 7px → 9px (mobil)
- **Responsive İyileştirmeler**: Stats paneli, header butonları ve root kartları mobil cihazlara uyumlu hale getirildi
- **Etkilenen dosyalar:** `Frontend/index.html`, `Frontend/js/hud.js`

## [0.29.0] - 2026-03-10
### Özellik
- **İstatistik Paneli (📊)**: Sahne metriklerini gerçek zamanlı gösteren HUD paneli
  - Sure sayısı, ayet sayısı, toplam düğüm, benzersiz kök, bağlı kök, çizgi sayısı
  - Anlık FPS sayacı (saniyede 1 güncelleme)
  - Aktif yerleşim modeli ve performans kalitesi gösterimi
  - Toolbar'da 📊 toggle butonu
  - Uzay temalı, şeffaf, kompakt grid tasarım
- **Etkilenen dosyalar:** `Frontend/js/state.js`, `Frontend/js/data-loader.js`, `Frontend/js/warp.js`, `Frontend/index.html`

## [0.28.0] - 2026-03-10
### Özellik
- **Performans Modu Sistemi**: Zayıf cihazlar için otomatik algılama + manuel toggle
  - **Otomatik algılama**: Mobil cihaz, Intel/Mesa/SwiftShader GPU, ≤4 CPU çekirdeği tespit edilirse düşük mod aktif
  - **Bloom toggle**: UnrealBloomPass açılıp kapatılır (en büyük GPU tasarrufu)
  - **Pixel ratio**: Düşük modda 1×, yüksek modda `devicePixelRatio` (≤2×)
  - **Nebula/toz gizleme**: 7 nebula + 3 kozmik toz şeridi + uzay tozu partikülleri gizlenir
  - **Label throttle**: Düşük modda ayet etiket overlap kontrolü her 4 frame'de 1 yapılır
  - **Cosmos uniform skip**: Düşük modda nebula/dust lookAt + time uniform güncellemeleri atlanır
  - **localStorage**: Kullanıcı tercihi `sgx_perf` anahtarıyla saklanır
  - **UI**: Toolbar'da ⚡/🔋 toggle butonu (YÜKSEK/DÜŞÜK etiketli)
- **Etkilenen dosyalar:** `Frontend/js/state.js`, `Frontend/js/scene-init.js`, `Frontend/js/settings.js`, `Frontend/js/warp.js`, `Frontend/index.html`

## [0.27.0] - 2026-03-07
### Özellik
- **الله Hat Sanatı — 3D Spiral Sarmal**: Hat sanatçısı yaklaşımıyla 3 katmanlı hiyerarşik yerleşim
  - **Katman 1 — Çizgiler**: 7 kübik Bezier vuruşu الله kaligrafisinin iskeletini çizer
  - **Katman 2 — Sure Helixi**: 114 sure, vuruş merkezleri etrafında 3D sarmal (helix) ile sarılır
    - Bezier teğetinden normal hesaplanır → `R·cos(θ)·normal + R·sin(θ)·Z` ofseti
    - Her vuruşta `max(2, count/4)` tur ile görsel derinlik
  - **Katman 3 — Ayet Mini-Spirali**: Ayetler her surenin etrafında genişleyen sarmal ile dolanır
    - Deterministik (rastgele değil) — `miniTurns = max(1.5, totalAyahs/8)`
    - Genişleyen yarıçap (0.3→1.0×R) ile konik sarmal efekti
- **Etkilenen dosyalar:** `Frontend/js/data-loader.js`

## [0.26.0] - 2026-03-07
### Özellik
- **الله Kaligrafi Yerleşim Modeli**: Sureler ve ayetler Arapça "الله" (Allah) yazısı şeklinde 3D uzayda konumlandırılır
  - **Kübik Bezier** ile 7 ayrı kaligrafik çizgi — her biri pürüzsüz, görsel referansa birebir uyumlu
  - Sabit sure dağılımı: Elif(12) + Lam1(18) + Lam2(18) + Taban(20) + Ha gövde(24) + Ha uç(14) + Şedde(8) = 114
  - Elif %65 lam yüksekliği, iki Lam uzun dikey, Ha dramatik kıvrımlı kuyruk — görsel oranlarına sadık
  - Her çizgi kübik Bezier (C∞ süreklilik) — köşe yok
  - 114 sure yol boyunca eşit aralıklarla dağıtılır
  - Hafif Z-derinlik varyasyonu ile 3B his
  - UI: Toolbar yerleşim menüsünde 🕋 الله butonu
- **Etkilenen dosyalar:** `Frontend/js/data-loader.js`, `Frontend/index.html`

## [0.25.2] - 2026-03-07
### Özellik
- **HUD Seslendirme Düğmesi**: Ana ayet detay paneline (DİPNOT yanına) Seslendir butonu eklendi
  - Gemini TTS ile Türkçe meal seslendirme, fallback olarak tarayıcı TTS
  - ▶ / ⏳ / ⏹ durum geçişleri, cyan tema rengi
  - `speakCurrentHudAyah()` fonksiyonu ile `currentHudNode` entegrasyonu

## [0.25.1] - 2026-03-07
### Özellik
- **Sinematik Warp — Millennium Falcon Hyperspace**: GIF referansına sadik kalınarak yeniden yazıldı
  - Arka plan KARANLIK kalır — ekranı mavi overlay ile boyama kaldırıldı
  - Efektin %90'ı YILDIZ ÇİZGİLERİ: daha uzun (8x cap), daha parlak (3x), daha kalın (2.5x)
  - Beyaz-dominant renk paleti (paleBlue → coolWhite → pureWhite)
  - 2 fazlı giriş: Yavaş birikim (0-45%, ~1.3s) → GÜM! ani patlama (45-50%, ~0.15s)
  - Simetrik ters çıkış (drift): GÜM tersi (ani fren) → yavaş sönme (~1.8s)
  - Minimal FOV değişimi (65→62→68→ geri) — Star Wars tarzı sabit kamera açısı
  - Arada sıfır gecikme — GÜM bitince aynı frame'de drift başlar

## [0.25.0] - 2026-03-07
### Özellik
- **Prosedürel Nebula Bulutsuları**: 7 adet GLSL FBM noise tabanlı renkli gaz bulutsası — mor, turkuaz, turuncu, kırmızı, mavi, fuşya, yeşil tonlarında
  - Billboard rotasyonu ile her açıdan görünür
  - Additive blending ile milkyway.jpg skybox üzerine katmanlı render
- **Uzay Tozu Partikülleri**: 3000 parlak toz tanecik — kamera etrafında süzülerek derinlik hissi verir
  - Mavi-beyaz ve altın tonlarında, sinüsoidal kırpışma
- **Kozmik Toz Şeritleri**: 3 adet karanlık nebula — arka planı kısmen kapatan prosedürel toz desenleri
  - Kızılımsı kenar efekti (yıldız ışığının tozdan geçişi)
- **Difraksiyon Çizgileri**: Parlak yıldızlarda 4+4 kollu (ortogonal + 45°) çapraz ışık çizgileri
- **Geliştirilmiş Yıldız Kırpışması**: %1-2'den %5-8'e çıkarıldı, 3 frekans katmanlı sinüsoidal titreşim
- **Neon Beam Kök Bağlantı Işınları**: TubeGeometry + MeshBasicMaterial → GLSL neon beam shader
  - Normal-view glow (merkez parlak, kenar yumuşak sönümleme)
  - Enerji akış animasyonu (ışın boyunca hareket eden parıltı)
  - Çekirdek beyazlaşma, çift katmanlı glow (iç ışın + dış hale)
  - Arka plan bağlantı çizgileri: AdditiveBlending + azaltılmış opacity

## [0.24.1] - 2026-03-06
### Düzeltme
- **Kök Renk Kontrast İyileştirmesi**: `getRootCSSColor()` fonksiyonu yeniden yazıldı — Arapça karakterlerin dar charCode aralığında kümelenen hue değerleri yerine djb2 hash + 11 ayrık renk paleti (min 30° renk ayrımı) kullanılarak kök etiketleri arasında net görsel ayrım sağlandı

## [0.24.0] - 2026-03-04
### Özellik
- **MSI Installer Paketi**: cx_Freeze ile profesyonel Windows MSI kurulum paketi oluşturma desteği
  - `setup.py`: cx_Freeze MSI konfigürasyonu — Python runtime, tüm bağımlılıklar ve Frontend dosyaları gömülü
  - `build_msi.bat`: Otomatik build orchestration — Python kontrolü, cx_Freeze kurulumu, bağımlılık yükleme, MSI oluşturma
  - Masaüstü ve Başlat Menüsü kısayolları otomatik oluşturulur
  - Denetim Masası üzerinden kaldırma desteği (upgrade code ile sürüm yönetimi)
  - Hedef makinede Python kurulumu gerektirmez (runtime pakete gömülü)
### Düzeltme
- **PyInstaller Spec Güncelleme**: `SemantikGalaksi.spec` dosyasına eksik dosyalar eklendi — `quran_roots.json`, `milkyway.jpg`, `Frontend/js/` dizini (20 JS modülü)
### CI/CD
- **GitHub Actions Otomatik Release**: `v*` tag push'landığında otomatik MSI build + GitHub Release + asset upload
  - `.github/workflows/release.yml`: Windows runner, Python 3.13, cx_Freeze MSI build, softprops/action-gh-release
  - README.md'ye CI/CD badge ve Son Sürüm badge eklendi
- **Etkilenen dosyalar:** `setup.py` (yeni), `build_msi.bat` (yeni), `.github/workflows/release.yml` (yeni), `SemantikGalaksi.spec`, `README.md`

## [0.23.1] - 2026-03-04
### Görsel
- **Milky Way Panorama Skybox**: `milkyway.jpg` equirectangular panorama olarak arka plana yüklendi
- `THREE.EquirectangularReflectionMapping` + sRGB encoding ile gerçekçi 360° uzay arka planı
- Mevcut 120K prosedürel yıldız korundu (additive blending ile panorama üzerine derinlik katıyor)
- **Etkilenen dosya:** `Frontend/js/scene-init.js`

## [0.23.0] - 2026-03-04
### Özellik
- **JSON Editör — İki Sekmeli Tasarım**: Editör artık `quran_data.json` ve `quran_roots.json` için ayrı sekmelere sahip
- Sekmeler arası geçişte içerik korunuyor (cache)
- Kaydet: data sekmesinde DatasetStore'a, roots sekmesinde `rootDictionary`'ye günceller
- Doğrulama: data sekmesinde ayet sayısı, roots sekmesinde kök sayısı gösterir
- Dışa Aktar: aktif sekmeye göre doğru dosya adını kullanır
- "Dipnot Ekle" butonu yalnızca data sekmesinde görünür
- **Etkilenen dosyalar:** `Frontend/index.html`, `Frontend/js/datasets.js`

## [0.22.2] - 2026-03-04
### Görsel
- **Ay-Yıldız boyut küçültme**: UV ölçeği `0.40 → 0.55` — pattern artık küre çapının ~%55'i
- **Dönüş senkronizasyonu**: Shader'daki bağımsız Y-ekseni rotasyonu kaldırıldı; ay-yıldız artık küre mesh'inin geometrik dönüşüyle (`child.rotation.y`) birlikte dönüyor
- **Fatiha suresi kırmızı**: Sure küre rengi ve ayet instance renkleri `0xff0000` olarak override edildi
- **Etkilenen dosyalar:** `Frontend/js/shaders.js`, `Frontend/js/data-loader.js`

## [0.22.1] - 2026-03-04
### Görsel
- **Türk Bayrağı Ay-Yıldız SDF**: Tüm node (sure/ayet) küre shader'larına SDF tabanlı hilal ve 5 köşeli yıldız gömüldü
- Hilal: iki ofsetli daire farkı (max/negate), Yıldız: Inigo Quilez sdStar5 algoritması
- Y ekseni etrafında yavaş dönüş (`time * 0.08`), ön yarıküre `facing` maskesi
- Plazma üzerine sıcak beyaz parıltı olarak `mix()` ile harmanlama, hafif `pulse` animasyonu
- Etkilenen shader'lar: `sunBodyFS` (sure küreleri), `ayahSunFS` (ayet instanced mesh)
- **Etkilenen dosya:** `Frontend/js/shaders.js`

## [0.22.0] - 2026-03-04
### Mimari
- **Modülarizasyon**: Monolitik `index.html` (~3774 satır script) 20 ayrı JS dosyasına bölündü (`Frontend/js/`)
- Dosyalar: state, shaders, constants, key-manager, auth, data-store, highlight, audio, scene-init, data-loader, interaction, tooltip, hud, warp, search, settings, datasets, websocket, notes, loading
- Bağımlılık sırasına göre `<script src>` etiketleriyle yükleniyor
- `var` ile paylaşımlı state (global scope, ES module değil)
- **index.html 861 satıra düştü** (sadece HTML + CSS + script etiketleri)

## [0.21.5] - 2026-03-04
### Düzeltme
- **GPU Bellek Sızıntısı**: `processData()` ve `updateHighlightLines()` — layout/dataset değiştirildiğinde eski Three.js geometry, material ve texture'lar dispose edilmiyordu → artık düzgün temizleniyor
### Temizlik
- **Kullanılmayan değişken kaldırıldı**: `ayahIndexMap` (tanımlı ama hiç referans edilmiyordu)
- **Kullanılmayan shader'lar kaldırıldı**: `coronaVS/FS`, `outerGlowVS/FS` (sahneden daha önce çıkarılmıştı ama 50 satırlık tanımları duruyordu)

## [0.21.4] - 2026-03-04
### Düzeltme
- **Desktop Çift Ses Sorunu**: Python winsound + HTML `<audio>` aynı anda çalıyordu → Desktop'ta HTML audio atlanıyor, sadece winsound kullanılıyor
  - `playBesmeleAudio()`: `window.pywebview` kontrolü ile desktop tespit edilip HTML audio devre dışı bırakılıyor
  - `on_loaded()` (desktop_app.py): `_besmele_played` guard eklendi — tekrar tetiklenirse çalmaz
  - Web tarafı aynen korunuyor (autoplay unlock flow)
- **Besmele Erken Kesilme**: `_dismissLoading()`'e minimum süre guard'ı eklendi — veri hızlı yüklense bile besmele bitene kadar loading screen kalıyor
- Etkilenen dosyalar: `Frontend/index.html`, `DataEngine/desktop_app.py`

## [0.21.3] - 2026-03-04
### Düzeltme
- **Boş Kök Anlamları Tamamlandı**: quran_roots.json'daki 45 boş kök (اله, ربب, علم, كفر, كتب vb.) Gemini AI ile dolduruldu
  - Tüm meaning, meaning_ar, pronunciation ve derived alanları tamamlandı
  - En sık geçen kökler dahil (اله=1263, ربب=857, علم=726 geçiş)
  - `fix_empty_roots.py` scripti oluşturuldu (tekrar kullanılabilir)
- Etkilenen dosyalar: `Frontend/quran_roots.json`, `DataEngine/quran_roots.json`, `DataEngine/fix_empty_roots.py`

## [0.21.2] - 2026-03-04
### Yeni Özellik
- **HUD Pinned Tooltip**: HUD listesindeki ayet kartlarına hover yapılınca tooltip HUD'un hemen yanında (sağında) sabit konumda açılıyor
  - Tooltip ekranda sabit kalıyor, fare ayrılınca kapanmıyor
  - ✕ kapatma butonu eklendi (hover efektli)
  - Fare başka bir ayet kartına geçince tooltip içeriği otomatik güncelleniyor
  - HUD kapatıldığında pinned tooltip da otomatik kapanıyor
  - 3D sahne üzerindeki normal tooltip davranışı aynen korunuyor
  - `buildTooltipContent()` helper ile DRY refactor: tooltip HTML tek noktadan üretiliyor
- Etkilenen dosyalar: `Frontend/index.html`

## [0.21.1] - 2026-03-04
### Düzeltme
- **HUD Liste Kök Tag Template**: HUD içindeki ilişkili ayet kartlarındaki kök etiketleri, tooltip'teki template ile aynı hale getirildi
  - Sadece ortak kökler (`shared`) yerine ayetin tüm kökleri (`rn.roots`) gösteriliyor
  - Kök harfleri büyük ve kalın (`text-[18px] font-bold`) — tooltip ile birebir aynı
  - Tıklanınca türemiş kelimeler, anlam, Arapça anlam ve geçiş sayısı detay panelinde açılıyor (mevcut `toggleHudRootDetail`)
- Etkilenen dosyalar: `Frontend/index.html`

## [0.20.5] - 2026-03-03
### Düzeltme
- **Shader Parlaklık Dengesi**: Sure ve ayet shader yoğunlukları doğru katmana göre ayarlandı
  - Sure gövdesi (sunBodyFS): `whiteHot=0.3`, `rim=1.2` — korona+glow katmanları bloom sağladığı için gövde incelikli
  - Ayet gövdesi (ayahSunFS): `whiteHot=0.7`, `rim=2.2` — ekstra katman olmadığı için parlak tutuldu
- Etkilenen dosyalar: `Frontend/index.html`

## [0.20.3] - 2026-03-03
### Düzeltme
- **HDR Bloom Pipeline**: ACES tone mapping bloom'dan ÖNCE uygulanınca renkler soluyordu — düzeltildi
  - `renderer.toneMapping = NoToneMapping` (kaldırıldı)
  - `HalfFloatType` WebGLRenderTarget ile HDR değerler korunuyor
  - Bloom: threshold=0.9 (i.html), strength=1.5, radius=0.6
  - Custom ACES ShaderPass bloom'dan SONRA eklendi (renkler korunur, tone mapping en son)
  - Korona/glow i.html orijinal değerlerine döndürüldü (0.08, 0.06)
- Etkilenen dosyalar: `Frontend/index.html`

## [0.20.0] - 2026-03-03
### İyileştirme
- **UnrealBloomPass Post-Processing**: i.html'deki sıcak atmosferik parıltıyı tam olarak yakalamak için Three.js UnrealBloomPass eklendi
  - CDN'den EffectComposer, RenderPass, ShaderPass, CopyShader, LuminosityHighPassShader, UnrealBloomPass yükleniyor
  - Bloom pipeline: RenderPass → UnrealBloomPass → ACES ShaderPass
  - `composer.render()` ile post-processing pipeline aktif, resize handler güncellendi
- Etkilenen dosyalar: `Frontend/index.html`, `CHANGELOG.md`

## [0.19.0] - 2026-03-03
### İyileştirme
- **GLSL Güneş Simülasyonu**: Surah node'larındaki canvas tabanlı güneş çizimi (`createSunTexture`) kaldırıldı, yerine i.html'den alınan prosedürel GLSL shader animasyonu eklendi
  - Güneş gövdesi: Simplex noise FBM + ridge filament + rim lighting (sunBodyVS/FS)
  - Korona: Vertex deformasyon (noise tabanlı) + BackSide additive blending (coronaVS/FS)
  - Dış halo: Fresnel tabanlı yumuşak glow (outerGlowVS/FS)
  - Her sure kendi renginde (`uColor` uniform) prosedürel plazma animasyonu gösterir
  - Ayet küreleri basit MeshBasicMaterial'e geçirildi (instanceColor ile renklendirme)
- Etkilenen dosyalar: `Frontend/index.html`, `CHANGELOG.md`

## [0.18.1] - 2026-03-02
### İyileştirme
- **Star Wars Lightspeed Referans Güncellemesi**: Warp efekti Star Wars Lightspeed Supercut referansına uygun hale getirildi
  - Yıldızlar noktadan çizgiye kademeli uzama (smoothstep ile hız bazlı)
  - Mavi-indigo + beyaz renk karışımı (vBright varying ile per-star renk)
  - Merkez karanlık tünel (glow kaldırıldı)
  - Warp çıkış efekti: çizgiler kısalır + beyaz flash (%83-95 aralığı)
  - Yavaş giriş rampa (%0-25 küpsel) → tam hyperspace (%25-85) → hızlı çıkış (%85-100)
- Etkilenen dosyalar: `Frontend/index.html`, `CHANGELOG.md`, `FEATURES.md`

## [0.18.0] - 2026-03-02
### İyileştirme
- **WebGL Warp Efekti**: Hyperspace warp geçiş efekti Canvas2D'den Three.js WebGL ShaderMaterial'e taşındı
  - 8000 yıldızlı GPU-hızlandırmalı tünel efekti (BufferGeometry + custom GLSL)
  - Vertex shader: silindirik dağılım, perspektif projeksiyon, hıza bağlı streak uzaması
  - Fragment shader: çekirdek parlama, yumuşak kenar, mavi-beyaz renk gradyanı, additive blending
  - Canvas2D overlay (`warp-canvas`) tamamen kaldırıldı — tek WebGL context üzerinde render
  - Warp mesh kamerayı takip eder, FOV zoom + kamera lerp korundu
- Etkilenen dosyalar: `Frontend/index.html`, `CHANGELOG.md`, `FEATURES.md`, `README.md`

## [0.17.0] - 2026-03-02
### Eklenen
- **Arapça Arama Desteği**: Arama çubuğunda Arapça metin ve kök arama özelliği
  - Arapça metin normalizasyonu: harekeler (tashkeel) otomatik kaldırılır, elif varyantları birleştirilir
  - Ayet metinlerinde (`text`) ve köklerde (`roots`) Arapça arama
  - Arama çubuğunda ع butonu ile Arapça sanal klavye popup
  - Arapça modda RTL yön ve Amiri fontu
  - Sonuçlarda Arapça ayet metni ve eşleşen kökler gösterilir
- Etkilenen dosyalar: `Frontend/index.html`, `CHANGELOG.md`

## [0.16.6] - 2026-03-01
### İyileştirme
- **LICENSE**: Detaylı Türkçe çeviri ile düzenlendi — İngilizce orijinal metin + 4 bölümlü Türkçe çeviri (lisans verilmesi, koşullar, garanti reddi, sorumluluk sınırlaması)
- **LICENSE.txt**: Mükerrer dosya silindi (eski placeholder şablon)
- **.gitignore**: Projeye uygun olarak sadeleştirildi — gereksiz .NET/C#/NuGet kuralları kaldırıldı, Python/PyInstaller/güvenlik/VS IDE bölümleri düzenlendi
- **.gitattributes**: Projeye uygun olarak yeniden yazıldı — Python/JS/HTML/JSON dosya tipleri eklendi
- **README.md**: Lisans badge'i "Özel" → "MIT" olarak güncellendi
- Etkilenen dosyalar: `LICENSE`, `LICENSE.txt` (silindi), `.gitignore`, `.gitattributes`, `README.md`, `CHANGELOG.md`
- **README.md**: Lisans badge'i "Özel" → "MIT" olarak güncellendi, lisans bölümü MIT bilgisiyle yenilendi
- Etkilenen dosyalar: `LICENSE`, `README.md`, `CHANGELOG.md`

## [0.16.5] - 2026-03-01
### Eklenen
- **README.md**: Kapsamlı proje tanıtım dosyası oluşturuldu — proje açıklaması, özellik listesi, mimari diyagram, proje yapısı, hızlı başlangıç, EXE dağıtım, server-client kurulum, yapılandırma, API referansı, teknoloji yığını, kullanım kılavuzu, teknik detaylar, sürüm geçmişi, katkıda bulunma rehberi
- Etkilenen dosyalar: `README.md`, `CHANGELOG.md`

## [0.16.4] - 2026-03-01
### İyileştirme
- **Uzay Gemisi Navigasyon Görünümü**: Yıldız alanı vakum ortamına uygun olarak yeniden tasarlandı
  - Titreşim kaldırıldı: atmosfer yok → yıldızlar sabit iğne ucu noktalar (%1.2 sensör gürültüsü hariç)
  - Çekirdek keskinliği 5× artırıldı (exp -60 → -320): kırınımsız nokta ışık kaynağı
  - Halo %66 azaltıldı ve sadece parlak yıldızlarda görünür (teleskop lens etkisi)
  - Boyutlar %65 küçültüldü (500-6000 → 180-2400), maks 40px → 10px
  - Sönük yıldızlar desatüre beyaz, sadece parlak yıldızlar renkli (göz adaptasyonu)
  - Dönüş animasyonu kaldırıldı: yıldız alanı sabit inertial referans çerçevesi
  - 120.000 yıldız: Samanyolu bandı yoğunluk farkından doğal olarak belirir
- Etkilenen dosyalar: `Frontend/index.html`, `CHANGELOG.md`

## [0.16.3] - 2026-03-01
### İyileştirme
- **Gerçek Samanyolu Yıldız Haritası**: Yıldız alanı astronomi verilerine dayalı olarak yeniden yazıldı
  - Galaktik düzlem (J2000 GNP: RA=192.86°, Dec=+27.13°) boyunca yoğunlaşan Samanyolu bandı (%45)
  - Galaktik şişkinlik (bulge) — Sagittarius A* yönünde kümelenme (%10)
  - Macellan Bulutları — Büyük/Küçük uydu galaksi kümeleri (%5)
  - Alan yıldızları — düzgün küresel dağılım (%40)
  - Planck sıcaklığı tabanlı B-V → RGB renk dönüşümü
  - Twinkling %65 azaltıldı (0.35→0.10 sönük, 0.05→0.02 parlak yıldızlar)
  - Halo yoğunluğu azaltıldı (0.25→0.18), çekirdek sertliği artırıldı (50→60)
- Etkilenen dosyalar: `Frontend/index.html`, `CHANGELOG.md`

## [0.16.2] - 2026-03-01
### İyileştirme
- **Gerçekçi Yıldız Alanı**: Arka plan yıldızları tamamen yeniden yazıldı
  - Custom ShaderMaterial: yumuşak glow çekirdeği + halo (additive blending)
  - 6 spektral tip (O/B mavi → M kırmızı cüce), güç-yasası boyut dağılımı (çok sönük, az parlak)
  - Twinkling animasyonu: sönük yıldızlar daha fazla, parlak yıldızlar daha az titreşir
  - 80.000 yıldız, hafif galaktik düzlem yassılması
  - Yavaş kozmik dönüş animasyonu (`0.002 rad/s`)
  - Pencere yeniden boyutlandırmada shader uniform otomatik güncellenir
- Etkilenen dosyalar: `Frontend/index.html`, `CHANGELOG.md`

## [0.16.1] - 2026-03-01
### İyileştirme
- **Çevrimiçi Kullanıcılar Paneli**: Windows `alert()` yerine modern glassmorphism modal eklendi
  - Kullanıcı adı, IP adresi, makine adı (hostname), bağlantı süresi bilgileri gösterilir
  - Aktif kullanıcı "SEN" etiketi ile vurgulanır
  - Renkli avatar, hover efektleri, animasyonlu açılış
  - Sunucu/WebSocket port bilgisi footer'da gösterilir
- **Backend**: WebSocket client bilgileri genişletildi (IP, hostname, bağlanma zamanı)
- **Backend**: `/api/online-users` endpoint'i `details` dizisi döndürür
- Etkilenen dosyalar: `DataEngine/desktop_app.py`, `Frontend/index.html`, `CHANGELOG.md`

## [0.16.0] - 2026-03-01
### Eklenen
- **Server-Client Modu**: `config.json` üzerinden `"mode": "server"` / `"mode": "client"` desteği eklendi
  - Server modu: Mevcut davranış — HTTP/WebSocket sunucusu başlatır + masaüstü penceresi açar
  - Client modu: Sunucu başlatmadan uzak sunucuya bağlanan masaüstü penceresi açar (terminal makineler için)
  - `server_ip`, `server_port`, `server_ws_port` ayarlarıyla uzak sunucu hedefi belirlenir
  - CLI desteği: `--mode client` argümanı
- Etkilenen dosyalar: `DataEngine/desktop_app.py`, `DataEngine/config.json`, `INSTALL.md`, `FEATURES.md`, `CHANGELOG.md`

## [0.15.1] - 2026-03-01
### Eklenen
- **INSTALL.md**: Profesyonel kurulum ve kullanım kılavuzu oluşturuldu — ön gereksinimler, adım adım kurulum, `.env` ve `config.json` yapılandırması, masaüstü/web/EXE çalıştırma modları, kullanım senaryoları, API referansı, hata çözümleri, güncelleme ve kaldırma talimatları
- Etkilenen dosyalar: `INSTALL.md`, `CHANGELOG.md`

## [0.15.0] - 2026-02-28
### Eklenen
- **EXE Dağıtım Desteği**: PyInstaller ile tek klasör (one-folder) EXE paketleme altyapısı eklendi
  - `SemantikGalaksi.spec`: PyInstaller spec dosyası — Frontend dosyaları ve config.json otomatik bundle edilir
  - `build_exe.bat`: Tek komutla EXE oluşturan build script'i
  - `desktop_app.py`: Frozen mode (`sys._MEIPASS`) desteği eklendi — EXE ve geliştirme ortamı ayrı yol çözümlemesi
  - Kullanıcı verileri (notes, keys, config) EXE yanına yazılır; bundle edilen dosyalar salt-okunur kalır
- Etkilenen dosyalar: `DataEngine/desktop_app.py`, `DataEngine/requirements.txt`, `SemantikGalaksi.spec`, `build_exe.bat`, `.gitignore`

### Düzeltilen
- **Neon Kök Vurgulama Bozulması**: Arapça RTL metinde `display: inline-block` kullanımı kelimelerin üst üste binmesine neden oluyordu; `display: inline` olarak düzeltildi, `text-shadow` yoğunluğu azaltıldı, gereksiz `background` ve `border-radius` kaldırıldı
- **Web Besmele Sesi Çalmıyor**: Tarayıcı autoplay politikası nedeniyle besmele sesi çalmıyordu; loading ekranında "▶ Dokunarak Başlat" butonu eklendi, kullanıcı etkileşimi sonrası ses başlatılıp loading ekranı besmele süresince bekliyor
- Etkilenen dosyalar: `Frontend/index.html`

## [0.14.0] - 2025-01-XX
### Düzeltilen
- **Ayet Küre Kalitesi**: Ayet küreleri artık surah rengine göre prosedürel texture alıyor (eskisi: tek cyan texture, 16 segment → yeni: surah bazlı renkli texture, 48 segment, 512px çözünürlük)
- **Tooltip Taşma**: Uzun ayet metinleri tooltip dışına taşmıyordu; `max-width` daraltıldı (520→420px), `max-height: 60vh`, `overflow-x:hidden`, `word-break:break-word` eklendi
- **HUD Panel Scroll Taşma**: Sol panelde içerik scroll dışına çıkıyordu; `overflow-x-hidden`, `contain:paint`, `scrollbar-width:thin` eklendi, metin kutuları `word-break`/`overflow-wrap` ile sarılıyor
- Etkilenen dosyalar: `Frontend/index.html`, `CHANGELOG.md`, `FEATURES.md`

## [0.13.0] - 2025-01-XX
### Eklenen
- **Uzay Yerleşim Modelleri**: 4 farklı 3D yerleşim modeli eklendi — kullanıcı üst toolbar'dan seçebilir
  - 🌌 **Galaksi**: Arşimed spirali, Samanyolu modeli (mevcut varsayılan)
  - 🌫️ **Bulutsu**: Gauss bulut kümeleri — 7 küme merkezi, organik dağılım
  - 📦 **Küp**: 3B ızgara — 5×5×5 kristal yapı, düzenli grid
  - 🔮 **Küre**: Fibonacci küre — altın oran dağılımı
- **WYSIWYG Not Editörü**: Zengin metin editörü ile not tutma (📓 butonu)
  - Bold, İtalik, Underline, Strikethrough, Başlıklar (H1-H3), Listeler, Alıntı, Bağlantı, Kod
  - Sunucu taraflı saklama (`DataEngine/notes/{username}.json`) + localStorage fallback
  - Not listesi sidebar, oluşturma/silme/düzenleme, tarih takibi
  - REST API: `GET/POST /api/notes`, `DELETE /api/note/{id}`
- **Modern Header**: Glassmorphism tasarım, backdrop-blur, kompakt buton grid, responsive
- `calcLayoutPositions()` fonksiyonu: Modüler yerleşim hesaplama sistemi
- `switchLayout()` fonksiyonu: Anlık model değiştirme, veri yeniden işleme

### Düzeltilen
- **Ses Tekrarlama**: `_besmelePlaying` flag artık fade sonrası sıfırlanmıyor — login tıklamasında ses tekrarlanmaz
- **Kök Çizgi Görünürlüğü**: 3D modellerde ayah scatter yarıçapı artırıldı (60K→300-400K), tube kalınlığı artırıldı (40→150), arka plan çizgi opacity artırıldı (0.02→0.05)
- **Kök Çizgi Glow Gölgesi**: Glow mesh `AdditiveBlending` + `depthWrite:false` ile gerçek ışıma efektine dönüştürüldü (eski: normal blending ile koyu gölge görünümü)
- Etkilenen dosyalar: `Frontend/index.html`, `DataEngine/desktop_app.py`, `CHANGELOG.md`, `FEATURES.md`

## [0.12.0] - 2025-01-XX
### Eklenen
- **Neon Yükleme Ekranı**: Loading screen neon stile yükseltildi — cyan (#00f2ff) glow, neon halka, neon flicker animasyonu, mor radyal aksan
- **Besmele TTS Sesi**: Gemini 2.5 Flash TTS ile Türkçe Eûzü Besmele sesi üretildi ve `besmele.wav` olarak kaydedildi
- **Otomatik Ses Çalma**: Loading screen açılışında besmele sesi otomatik oynar, ekran kapanırken yumuşak fade-out
- **TTS Ses Üretici Script**: `DataEngine/generate_besmele_audio.py` — Gemini API ile besmele sesi üretip WAV olarak kaydetme
- Yeni CSS keyframes: `loadBgPulse`, `loadNeonFlicker`, `loadNeonRing`
- Etkilenen dosyalar: `Frontend/index.html`, `Frontend/besmele.wav`, `DataEngine/generate_besmele_audio.py`

## [0.11.0] - 2025-01-XX
### Eklenen
- **WebSocket Gerçek Zamanlı Senkronizasyon**: Raw WebSocket sunucusu (ek bağımlılık yok)
- **Değişiklik Bildirimleri**: Veri seti kaydetme/silme/yeniden adlandırma/çoğaltma işlemleri tüm bağlı istemcilere anlık broadcast edilir
- **Toast Bildirimleri**: Sağ üstte animasyonlu bildirim kartları (4 renk tipi: info/warn/success/muted)
- **Çevrimiçi Kullanıcılar Göstergesi**: Sol altta bağlı/ayrılan kullanıcı sayısı + tıkla liste gör
- **Otomatik Yeniden Bağlanma**: WebSocket koptuğunda 3 saniyede otomatik reconnect
- **ThreadingTCPServer**: HTTP sunucusu artık çoklu istekleri eş zamanlı işler
- **Eûzü Besmele Yükleme Ekranı**: Sanatsal loading screen — Eûzü (أَعُوذُ بِاللهِ مِنَ الشَّيْطَانِ الرَّجِيمِ) + Besmele (بِسْمِ اللَّهِ الرَّحْمَـٰنِ الرَّحِيمِ), Türkçe/Latin çevirileri, altın tonlu glow animasyonları, kademeli fade-up, minimum 3sn görünür
- `/api/online-users` endpoint
- Etkilenen dosyalar: `DataEngine/desktop_app.py`, `Frontend/index.html`, `DataEngine/config.json`

## [0.10.0] - 2025-01-XX
### Eklenen
- **Esnek IP/Port Yapılandırması**: `config.json`, environment variable (`SGX_PORT`, `SGX_HOST`) ve CLI argümanları (`--port`, `--host`) ile port/host ayarlanabilir
- **Otomatik Port Bulma**: `auto_port: true` ile meşgul port otomatik atlanır
- **Native Dosya İndirme**: pywebview `create_file_dialog(SAVE_DIALOG)` ile OS "Farklı Kaydet" diyaloğu
- **Veri Seti Yeniden Adlandırma**: Dataset manager'da ✏️ butonu ile isim değiştirme
- **Veri Seti Çoğaltma**: Dataset manager'da 📋 butonu ile kopya oluşturma
- **Dosya Boyutu Bilgisi**: Dataset listesinde KB/MB cinsinden boyut gösterimi
- **Silme Onayı**: Veri seti silmeden önce `confirm()` diyaloğu
- Etkilenen dosyalar: `DataEngine/desktop_app.py`, `Frontend/index.html`, `DataEngine/config.json`

### Düzeltilen
- pywebview'da Blob+anchor indirme çalışmıyor → native save dialog kullanılıyor
- Editör "Dışa Aktar" butonu çalışmıyor → async downloadJSON ile düzeltildi

## [0.9.0]
### Eklenen
- Kimlik doğrulama sistemi (login/logout, token tabanlı)
- Rol yönetimi (admin/editor/viewer)
- Admin paneli (kullanıcı CRUD)
- Şifre değiştirme

## [0.8.0]
### Eklenen
- Çok kullanıcılı sunucu modu (LAN erişimi, 0.0.0.0 binding)
- REST API (dataset CRUD)
- IndexedDB + Server dual-mode DatasetStore

## [0.7.0]
### Eklenen
- Kök istatistikleri (bar chart, yüzde)
- Dipnot sistemi (📌 toggle, inline popup)
- JSON Editör (satır numaraları, doğrulama, Arapça klavye)
- Veri Seti Yöneticisi (📂 modal, IndexedDB)
