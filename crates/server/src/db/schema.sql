-- v1 db_schema.py SCHEMA_SQL ile birebir (PRAGMA satirlari haric)
-- Ayetler
CREATE TABLE IF NOT EXISTS verses (
    id TEXT PRIMARY KEY,
    sure_no INTEGER NOT NULL,
    ayet_no INTEGER NOT NULL,
    ayet TEXT NOT NULL,
    meal TEXT,
    dipnot TEXT,
    dipnot_parsed TEXT,
    mapping_data TEXT,
    tefsir_popup TEXT,
    local_overrides TEXT DEFAULT NULL,
    audio TEXT,
    surah TEXT,
    UNIQUE(sure_no, ayet_no)
);

-- Kok sozlugu
CREATE TABLE IF NOT EXISTS roots (
    root TEXT PRIMARY KEY,
    meaning_tr TEXT NOT NULL DEFAULT '',
    meaning_ar TEXT DEFAULT '',
    pronunciation TEXT DEFAULT '',
    CHECK(length(root) >= 2)
);

-- Ayet-Kok iliskisi (M:N)
CREATE TABLE IF NOT EXISTS verse_roots (
    verse_id TEXT NOT NULL,
    root TEXT NOT NULL,
    position INTEGER DEFAULT 0,
    PRIMARY KEY (verse_id, root),
    FOREIGN KEY (verse_id) REFERENCES verses(id) ON DELETE CASCADE,
    FOREIGN KEY (root) REFERENCES roots(root) ON UPDATE CASCADE ON DELETE CASCADE
);

-- Turetilmis kelimeler
CREATE TABLE IF NOT EXISTS derived_words (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    root TEXT NOT NULL,
    word TEXT NOT NULL,
    meaning_tr TEXT NOT NULL DEFAULT '',
    FOREIGN KEY (root) REFERENCES roots(root) ON DELETE CASCADE ON UPDATE CASCADE
);

-- Cok dilli kok cevirileri
CREATE TABLE IF NOT EXISTS root_translations (
    root TEXT NOT NULL,
    lang TEXT NOT NULL,
    meaning TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (root, lang),
    FOREIGN KEY (root) REFERENCES roots(root) ON DELETE CASCADE ON UPDATE CASCADE
);

-- Cok dilli turetilmis kelime cevirileri
CREATE TABLE IF NOT EXISTS derived_translations (
    derived_id INTEGER NOT NULL,
    lang TEXT NOT NULL,
    meaning TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (derived_id, lang),
    FOREIGN KEY (derived_id) REFERENCES derived_words(id) ON DELETE CASCADE
);

-- Degisiklik gecmisi
CREATE TABLE IF NOT EXISTS change_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    table_name TEXT NOT NULL,
    record_id TEXT NOT NULL,
    action TEXT NOT NULL CHECK(action IN ('INSERT','UPDATE','DELETE')),
    field_name TEXT,
    old_value TEXT,
    new_value TEXT,
    changed_by TEXT NOT NULL DEFAULT 'system',
    changed_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
);

-- UI cevirileri (locale dosyalari yerine)
CREATE TABLE IF NOT EXISTS ui_translations (
    lang TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (lang, key)
);

-- Locale meta bilgileri
CREATE TABLE IF NOT EXISTS locale_meta (
    lang TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    native_name TEXT NOT NULL,
    flag TEXT NOT NULL DEFAULT '',
    direction TEXT NOT NULL DEFAULT 'ltr',
    besmele_audio TEXT NOT NULL DEFAULT ''
);

-- Indeksler
CREATE INDEX IF NOT EXISTS idx_verse_roots_root ON verse_roots(root);
CREATE INDEX IF NOT EXISTS idx_verse_roots_verse ON verse_roots(verse_id);
CREATE INDEX IF NOT EXISTS idx_derived_root ON derived_words(root);
CREATE INDEX IF NOT EXISTS idx_translations_root ON root_translations(root);
CREATE INDEX IF NOT EXISTS idx_changelog_table ON change_log(table_name, record_id);
CREATE INDEX IF NOT EXISTS idx_changelog_date ON change_log(changed_at);
CREATE INDEX IF NOT EXISTS idx_verses_sure ON verses(sure_no, ayet_no);

-- Triggerlar: Kok degisikliklerini otomatik kaydet
CREATE TRIGGER IF NOT EXISTS trg_roots_insert AFTER INSERT ON roots
BEGIN
    INSERT INTO change_log(table_name, record_id, action, field_name, new_value)
    VALUES ('roots', NEW.root, 'INSERT', 'meaning_tr', NEW.meaning_tr);
END;

CREATE TRIGGER IF NOT EXISTS trg_roots_update AFTER UPDATE ON roots
WHEN OLD.meaning_tr != NEW.meaning_tr OR OLD.meaning_ar != NEW.meaning_ar
BEGIN
    INSERT INTO change_log(table_name, record_id, action, field_name, old_value, new_value)
    VALUES ('roots', NEW.root, 'UPDATE', 'meaning_tr',
            OLD.meaning_tr || '|' || COALESCE(OLD.meaning_ar,''),
            NEW.meaning_tr || '|' || COALESCE(NEW.meaning_ar,''));
END;

CREATE TRIGGER IF NOT EXISTS trg_roots_delete AFTER DELETE ON roots
BEGIN
    INSERT INTO change_log(table_name, record_id, action, field_name, old_value)
    VALUES ('roots', OLD.root, 'DELETE', 'meaning_tr', OLD.meaning_tr);
END;

-- Triggerlar: Ayet-kok iliskisi degisiklikleri
CREATE TRIGGER IF NOT EXISTS trg_verse_roots_insert AFTER INSERT ON verse_roots
BEGIN
    INSERT INTO change_log(table_name, record_id, action, field_name, new_value)
    VALUES ('verse_roots', NEW.verse_id, 'INSERT', 'root', NEW.root);
END;

CREATE TRIGGER IF NOT EXISTS trg_verse_roots_delete AFTER DELETE ON verse_roots
BEGIN
    INSERT INTO change_log(table_name, record_id, action, field_name, old_value)
    VALUES ('verse_roots', OLD.verse_id, 'DELETE', 'root', OLD.root);
END;
