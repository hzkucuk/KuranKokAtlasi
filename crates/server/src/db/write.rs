//! Yazma islemleri (v1 db.py karsiligi). Hepsi `&Connection` alir; cagiran `Db::tx` ile sarar.
//!
//! change_log satirlari, alan sirasi ve hata metinleri v1 ile ayni tutulur.
//! Tetikleyici (trigger) satirlari semadan gelir, burada elle eklenmez.

use super::read::{col, count, maps, to_json};
use super::DbResult;
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Map, Value};
use std::path::Path;

/// Yazma hatalari: HTTP durumu cagirana birakilir.
#[derive(Debug)]
pub enum WriteError {
    /// v1 ValueError -> 400 (mesaj aynen gonderilir)
    Invalid(String),
    /// Kayit zaten var -> 409
    Conflict(String),
    /// SQLite hatasi -> 500
    Db(rusqlite::Error),
    /// Dosya yazma hatasi (export) -> 500
    Io(std::io::Error),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::Invalid(m) | WriteError::Conflict(m) => f.write_str(m),
            WriteError::Db(e) => write!(f, "{e}"),
            WriteError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for WriteError {}

impl From<rusqlite::Error> for WriteError {
    fn from(e: rusqlite::Error) -> Self {
        WriteError::Db(e)
    }
}

impl From<std::io::Error> for WriteError {
    fn from(e: std::io::Error) -> Self {
        WriteError::Io(e)
    }
}

// ---------------------------------------------------------------- yardimcilar

/// Python json.dumps(v, ensure_ascii=False): ayiraclar ", " ve ": ".
fn py_dumps(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(py_dumps).collect::<Vec<_>>().join(", ")),
        Value::Object(m) => format!(
            "{{{}}}",
            m.iter()
                .map(|(k, v)| format!("{}: {}", Value::String(k.clone()), py_dumps(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        other => other.to_string(),
    }
}

/// local_overrides metninden sozluk (v1 _get_overrides_dict); bozuksa bos.
fn overrides_dict(raw: Option<String>) -> Map<String, Value> {
    raw.filter(|s| !s.is_empty())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default()
}

/// Python `d.get(key, '')` degeri SQL'e: yok -> '', null -> NULL.
fn sv(v: Option<&Value>) -> SqlValue {
    match v {
        None => SqlValue::Text(String::new()),
        Some(Value::Null) => SqlValue::Null,
        Some(Value::String(s)) => SqlValue::Text(s.clone()),
        Some(Value::Bool(b)) => SqlValue::Integer(*b as i64),
        Some(Value::Number(n)) => match n.as_i64() {
            Some(i) => SqlValue::Integer(i),
            None => SqlValue::Real(n.as_f64().unwrap_or(0.0)),
        },
        Some(other) => SqlValue::Text(other.to_string()),
    }
}

fn bad_shape(what: &str) -> rusqlite::Error {
    rusqlite::Error::InvalidParameterName(format!("{what} nesne olmali"))
}

fn exists(c: &Connection, sql: &str, p: &str) -> DbResult<bool> {
    Ok(c.query_row(sql, [p], |_| Ok(())).optional()?.is_some())
}

#[allow(clippy::too_many_arguments)]
fn log(
    c: &Connection,
    table: &str,
    record: &str,
    action: &str,
    field: &str,
    old: Option<&str>,
    new: Option<&str>,
    user: &str,
) -> DbResult<()> {
    c.execute(
        "INSERT INTO change_log(table_name, record_id, action, field_name, old_value, new_value, changed_by) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        (table, record, action, field, old, new, user),
    )?;
    Ok(())
}

// ---------------------------------------------------------------- ayet

/// Meal/dipnot/tefsir_popup gunceller. Ayet yoksa ya da alan verilmediyse false.
pub fn update_verse(
    c: &Connection,
    id: &str,
    meal: Option<&str>,
    dipnot: Option<&str>,
    tefsir_popup: Option<&str>,
    user: &str,
) -> DbResult<bool> {
    let existing = c
        .query_row(
            "SELECT meal, dipnot, tefsir_popup, local_overrides FROM verses WHERE id=?",
            [id],
            |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .optional()?;
    let Some((old_meal, old_dipnot, old_tefsir, old_ov)) = existing else {
        return Ok(false);
    };
    let given = [
        ("meal", meal, old_meal),
        ("dipnot", dipnot, old_dipnot),
        ("tefsir_popup", tefsir_popup, old_tefsir),
    ];
    let mut sets: Vec<String> = Vec::new();
    let mut vals: Vec<SqlValue> = Vec::new();
    let mut changed: Vec<&str> = Vec::new();
    for (name, new, old) in given {
        if let Some(new) = new {
            sets.push(format!("{name}=?"));
            vals.push(SqlValue::Text(new.to_string()));
            log(c, "verses", id, "UPDATE", name, Some(&old.unwrap_or_default()), Some(new), user)?;
            changed.push(name);
        }
    }
    if sets.is_empty() {
        return Ok(false);
    }
    // Admin/editor duzenlerse local_overrides bayragi eklenir (sync bu alanlari atlar)
    if user != "system" && user != "sync" {
        let mut ov = overrides_dict(old_ov);
        for f in changed {
            ov.insert(f.to_string(), Value::Bool(true));
        }
        sets.push("local_overrides=?".into());
        vals.push(SqlValue::Text(py_dumps(&Value::Object(ov))));
    }
    vals.push(SqlValue::Text(id.to_string()));
    c.execute(&format!("UPDATE verses SET {} WHERE id=?", sets.join(",")), rusqlite::params_from_iter(vals))?;
    Ok(true)
}

/// Ayetin koklerini degistirir (butunluk kontrollu). Hata olursa ayet kokleri degismez.
pub fn update_verse_roots(c: &Connection, id: &str, roots: &[String], user: &str) -> Result<(), WriteError> {
    if !exists(c, "SELECT 1 FROM verses WHERE id=?", id)? {
        return Err(WriteError::Invalid(format!("Ayet '{id}' bulunamadi.")));
    }
    for r in roots.iter().filter(|r| !r.is_empty()) {
        if !exists(c, "SELECT 1 FROM roots WHERE root=?", r)? {
            return Err(WriteError::Invalid(format!("Kok '{r}' sozlukte bulunamadi. Once sozluge ekleyin.")));
        }
    }
    // Yazma ortasinda hata (or. tekrar eden kok) olursa yalniz bu kisim geri alinir
    c.execute_batch("SAVEPOINT vr")?;
    let res = (|| -> DbResult<()> {
        let old: Vec<String> = col(c, "SELECT root FROM verse_roots WHERE verse_id=? ORDER BY position", [id])?;
        c.execute("DELETE FROM verse_roots WHERE verse_id=?", [id])?;
        for (idx, r) in roots.iter().enumerate() {
            if r.is_empty() {
                continue;
            }
            c.execute("INSERT INTO verse_roots (verse_id, root, position) VALUES (?, ?, ?)", (id, r, idx as i64))?;
        }
        log(c, "verse_roots", id, "UPDATE", "roots", Some(&old.join(",")), Some(&roots.join(",")), user)
    })();
    match res {
        Ok(()) => c.execute_batch("RELEASE vr")?,
        Err(e) => {
            let _ = c.execute_batch("ROLLBACK TO vr; RELEASE vr");
            return Err(e.into());
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- kok

pub fn add_root(
    c: &Connection,
    root: &str,
    meaning_tr: &str,
    meaning_ar: &str,
    pronunciation: &str,
    user: &str,
) -> Result<(), WriteError> {
    if exists(c, "SELECT 1 FROM roots WHERE root=?", root)? {
        return Err(WriteError::Conflict(format!("Kok '{root}' zaten mevcut.")));
    }
    c.execute(
        "INSERT INTO roots (root, meaning_tr, meaning_ar, pronunciation) VALUES (?, ?, ?, ?)",
        (root, meaning_tr, meaning_ar, pronunciation),
    )?;
    log(c, "roots", root, "INSERT", "root", None, Some(root), user)?;
    Ok(())
}

/// Verilen alanlari gunceller. Hic alan yoksa false. Kok yoksa v1 gibi yine true (0 satir etkilenir).
pub fn update_root(
    c: &Connection,
    key: &str,
    meaning_tr: Option<&str>,
    meaning_ar: Option<&str>,
    pronunciation: Option<&str>,
    user: &str,
) -> DbResult<bool> {
    let mut sets: Vec<&str> = Vec::new();
    let mut vals: Vec<SqlValue> = Vec::new();
    for (f, v) in [("meaning_tr=?", meaning_tr), ("meaning_ar=?", meaning_ar), ("pronunciation=?", pronunciation)] {
        if let Some(v) = v {
            sets.push(f);
            vals.push(SqlValue::Text(v.to_string()));
        }
    }
    if sets.is_empty() {
        return Ok(false);
    }
    c.execute(
        "INSERT INTO change_log(table_name, record_id, action, field_name, old_value, new_value, changed_by) \
         SELECT 'roots', root, 'UPDATE', 'manual', meaning_tr, ?, ? FROM roots WHERE root=?",
        (meaning_tr.unwrap_or(""), user, key),
    )?;
    vals.push(SqlValue::Text(key.to_string()));
    c.execute(&format!("UPDATE roots SET {} WHERE root=?", sets.join(",")), rusqlite::params_from_iter(vals))?;
    Ok(true)
}

pub fn delete_root(c: &Connection, key: &str, user: &str) -> Result<(), WriteError> {
    if !exists(c, "SELECT 1 FROM roots WHERE root=?", key)? {
        return Err(WriteError::Invalid(format!("Kok '{key}' bulunamadi.")));
    }
    let usage = count(c, "SELECT COUNT(*) FROM verse_roots WHERE root=?", [key])?;
    if usage > 0 {
        return Err(WriteError::Invalid(format!(
            "Kok '{key}' {usage} ayette kullaniliyor. Once ayet koklerinden kaldirin."
        )));
    }
    c.execute("DELETE FROM derived_words WHERE root=?", [key])?;
    c.execute("DELETE FROM root_translations WHERE root=?", [key])?;
    c.execute("DELETE FROM roots WHERE root=?", [key])?;
    log(c, "roots", key, "DELETE", "root", Some(key), None, user)?;
    Ok(())
}

/// Tum sozlugu toplu kaydeder: (eklenen, guncellenen, silinen).
pub fn save_roots_bulk(c: &Connection, data: &Map<String, Value>, user: &str) -> DbResult<(i64, i64, i64)> {
    let existing: std::collections::HashSet<String> =
        col::<String, _>(c, "SELECT root FROM roots", [])?.into_iter().collect();
    let (mut added, mut updated) = (0i64, 0i64);
    for (key, val) in data.iter().filter(|(k, _)| *k != "_meta") {
        let obj = val.as_object().ok_or_else(|| bad_shape("kok degeri"))?;
        let params = || {
            [sv(obj.get("meaning")), sv(obj.get("meaning_ar")), sv(obj.get("pronunciation")), SqlValue::Text(key.clone())]
        };
        if existing.contains(key) {
            c.execute(
                "UPDATE roots SET meaning_tr=?, meaning_ar=?, pronunciation=? WHERE root=?",
                rusqlite::params_from_iter(params()),
            )?;
            updated += 1;
        } else {
            let p = params();
            c.execute(
                "INSERT INTO roots (meaning_tr, meaning_ar, pronunciation, root) VALUES (?, ?, ?, ?)",
                rusqlite::params_from_iter(p),
            )?;
            added += 1;
        }
        c.execute("DELETE FROM derived_words WHERE root=?", [key])?;
        if let Some(Value::Array(list)) = obj.get("derived") {
            for d in list {
                let d = d.as_object().ok_or_else(|| bad_shape("turetilmis kelime"))?;
                c.execute(
                    "INSERT INTO derived_words (root, word, meaning_tr) VALUES (?, ?, ?)",
                    rusqlite::params_from_iter([SqlValue::Text(key.clone()), sv(d.get("word")), sv(d.get("meaning"))]),
                )?;
            }
        }
    }
    let mut removed = 0i64;
    for r in existing.iter().filter(|r| !data.contains_key(*r) || *r == "_meta") {
        c.execute("DELETE FROM verse_roots WHERE root=?", [r])?;
        c.execute("DELETE FROM roots WHERE root=?", [r])?;
        removed += 1;
    }
    log(c, "roots", "bulk", "UPDATE", "count", None, Some(&format!("added={added},updated={updated},removed={removed}")), user)?;
    Ok((added, updated, removed))
}

// ---------------------------------------------------------------- ceviriler

/// Bir dildeki kok cevirilerini kaydeder: (eklenen, guncellenen).
pub fn save_root_translations(c: &Connection, lang: &str, data: &Map<String, Value>, user: &str) -> DbResult<(i64, i64)> {
    let existing: std::collections::HashSet<String> =
        col::<String, _>(c, "SELECT root FROM root_translations WHERE lang=?", [lang])?.into_iter().collect();
    let (mut added, mut updated) = (0i64, 0i64);
    for (key, val) in data.iter().filter(|(k, _)| *k != "_meta") {
        let obj = val.as_object().ok_or_else(|| bad_shape("kok cevirisi"))?;
        if !exists(c, "SELECT 1 FROM roots WHERE root=?", key)? {
            continue;
        }
        let meaning = sv(obj.get("meaning"));
        if existing.contains(key) {
            c.execute(
                "UPDATE root_translations SET meaning=? WHERE root=? AND lang=?",
                rusqlite::params_from_iter([meaning, SqlValue::Text(key.clone()), SqlValue::Text(lang.to_string())]),
            )?;
            updated += 1;
        } else {
            c.execute(
                "INSERT INTO root_translations (meaning, root, lang) VALUES (?, ?, ?)",
                rusqlite::params_from_iter([meaning, SqlValue::Text(key.clone()), SqlValue::Text(lang.to_string())]),
            )?;
            added += 1;
        }
        if let Some(Value::Array(list)) = obj.get("derived") {
            for d in list {
                let d = d.as_object().ok_or_else(|| bad_shape("turetilmis kelime"))?;
                let text = |k: &str| d.get(k).and_then(Value::as_str).unwrap_or("");
                let (word, d_meaning) = (text("word"), text("meaning"));
                if word.is_empty() || d_meaning.is_empty() {
                    continue;
                }
                let dw: Option<i64> = c
                    .query_row("SELECT id FROM derived_words WHERE root=? AND word=?", (key, word), |r| r.get(0))
                    .optional()?;
                if let Some(id) = dw {
                    c.execute(
                        "INSERT OR REPLACE INTO derived_translations (derived_id, lang, meaning) VALUES (?, ?, ?)",
                        (id, lang, d_meaning),
                    )?;
                }
            }
        }
    }
    log(c, "root_translations", lang, "UPDATE", "count", None, Some(&format!("added={added},updated={updated}")), user)?;
    Ok((added, updated))
}

/// Arayuz metinlerini kaydeder; donus: yazilan anahtar sayisi.
pub fn save_ui_locale(c: &Connection, lang: &str, data: &Map<String, Value>, user: &str) -> DbResult<i64> {
    if let Some(meta) = data.get("meta").and_then(Value::as_object).filter(|m| !m.is_empty()) {
        let direction = meta.get("direction").map(|v| sv(Some(v))).unwrap_or(SqlValue::Text("ltr".into()));
        c.execute(
            "INSERT OR REPLACE INTO locale_meta (lang, name, native_name, flag, direction, besmele_audio) \
             VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params_from_iter([
                SqlValue::Text(lang.to_string()),
                sv(meta.get("name")),
                sv(meta.get("nativeName")),
                sv(meta.get("flag")),
                direction,
                sv(meta.get("besmeleAudio")),
            ]),
        )?;
    }
    c.execute("DELETE FROM ui_translations WHERE lang=?", [lang])?;
    let mut n = 0i64;
    for (k, v) in data {
        if k == "meta" {
            continue;
        }
        if let Value::String(s) = v {
            c.execute("INSERT INTO ui_translations (lang, key, value) VALUES (?, ?, ?)", (lang, k, s))?;
            n += 1;
        }
    }
    log(c, "ui_translations", lang, "UPDATE", "count", None, Some(&n.to_string()), user)?;
    Ok(n)
}

// ---------------------------------------------------------------- local override

/// Alani korumaya al. v1'de bozuk (NameError + CHECK ihlali); burada amaclanan davranis:
/// change_log action 'UPDATE', field_name `override:<alan>`, new_value 'protected'.
/// Ayet yoksa false.
pub fn set_local_override(c: &Connection, id: &str, field: &str, user: &str) -> DbResult<bool> {
    let raw = c.query_row("SELECT local_overrides FROM verses WHERE id=?", [id], |r| r.get::<_, Option<String>>(0)).optional()?;
    let Some(raw) = raw else { return Ok(false) };
    let mut ov = overrides_dict(raw);
    ov.insert(field.to_string(), Value::Bool(true));
    c.execute("UPDATE verses SET local_overrides=? WHERE id=?", (py_dumps(&Value::Object(ov)), id))?;
    log(c, "verses", id, "UPDATE", &format!("override:{field}"), None, Some("protected"), user)?;
    Ok(true)
}

/// Korumayi kaldirir; sozluk bosalirsa NULL yazilir. new_value 'unprotected'. Ayet yoksa false.
pub fn clear_local_override(c: &Connection, id: &str, field: &str, user: &str) -> DbResult<bool> {
    let raw = c.query_row("SELECT local_overrides FROM verses WHERE id=?", [id], |r| r.get::<_, Option<String>>(0)).optional()?;
    let Some(raw) = raw else { return Ok(false) };
    let mut ov = overrides_dict(raw);
    ov.shift_remove(field);
    let val = if ov.is_empty() { None } else { Some(py_dumps(&Value::Object(ov))) };
    c.execute("UPDATE verses SET local_overrides=? WHERE id=?", (val, id))?;
    log(c, "verses", id, "UPDATE", &format!("override:{field}"), None, Some("unprotected"), user)?;
    Ok(true)
}

// ---------------------------------------------------------------- export (E30)

fn write_json(path: &Path, v: &Value) -> Result<(), WriteError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(v).unwrap_or_default())?;
    Ok(())
}

fn export_quran_data(c: &Connection, web_root: &Path) -> Result<usize, WriteError> {
    // Dugum bicimi E31 ile ayni (roots yoksa null)
    let data = super::read::full_data(c)?;
    let n = data["nodes"].as_array().map_or(0, Vec::len);
    write_json(&web_root.join("quran_data.json"), &data)?;
    Ok(n)
}

fn export_quran_roots(c: &Connection, web_root: &Path) -> Result<usize, WriteError> {
    let mut out = Map::new();
    let mut st = c.prepare("SELECT root, meaning_tr, meaning_ar, pronunciation FROM roots ORDER BY root")?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let key: String = r.get(0)?;
        let text = |i: usize| -> DbResult<Value> {
            Ok(Value::String(r.get::<_, Option<String>>(i)?.unwrap_or_default()))
        };
        let mut e = Map::new();
        e.insert("meaning".into(), to_json(r.get_ref(1)?));
        e.insert("meaning_ar".into(), text(2)?);
        e.insert("pronunciation".into(), text(3)?);
        let derived = maps(c, "SELECT word, meaning_tr AS meaning FROM derived_words WHERE root=?", [&key])?;
        e.insert("derived".into(), Value::Array(derived));
        let ayahs: Vec<String> = col(c, "SELECT verse_id FROM verse_roots WHERE root=? ORDER BY verse_id", [&key])?;
        // v1 sirasi: derived, ayahs, count
        let count = ayahs.len();
        e.insert("ayahs".into(), Value::Array(ayahs.into_iter().map(Value::String).collect()));
        e.insert("count".into(), Value::from(count));
        out.insert(key, Value::Object(e));
    }
    let n = out.len();
    write_json(&web_root.join("quran_roots.json"), &Value::Object(out))?;
    Ok(n)
}

fn export_locale_roots(c: &Connection, web_root: &Path, lang: &str) -> Result<usize, WriteError> {
    let mut out = Map::new();
    let tr: Vec<(String, Value)> = {
        let mut st = c.prepare("SELECT root, meaning FROM root_translations WHERE lang=?")?;
        let rows = st.query_map([lang], |r| Ok((r.get::<_, String>(0)?, to_json(r.get_ref(1)?))))?;
        rows.collect::<DbResult<_>>()?
    };
    for (root, meaning) in tr {
        let mut e = Map::new();
        e.insert("meaning".into(), meaning);
        let derived = maps(
            c,
            "SELECT dw.word AS word, dt.meaning AS meaning FROM derived_words dw \
             JOIN derived_translations dt ON dw.id = dt.derived_id WHERE dw.root = ? AND dt.lang = ?",
            (&root, lang),
        )?;
        if !derived.is_empty() {
            e.insert("derived".into(), Value::Array(derived));
        }
        out.insert(root, Value::Object(e));
    }
    let n = out.len();
    write_json(&web_root.join("locales").join(format!("roots_{lang}.json")), &Value::Object(out))?;
    Ok(n)
}

/// Frontend JSON dosyalarini yeniden uretir. `web_root` = Frontend klasoru.
pub fn export_all(c: &Connection, web_root: &Path) -> Result<Value, WriteError> {
    let quran_data = export_quran_data(c, web_root)?;
    let quran_roots = export_quran_roots(c, web_root)?;
    let mut locales = Map::new();
    for lang in col::<String, _>(c, "SELECT DISTINCT lang FROM root_translations", [])? {
        let n = export_locale_roots(c, web_root, &lang)?;
        locales.insert(lang, Value::from(n));
    }
    Ok(serde_json::json!({ "quran_data": quran_data, "quran_roots": quran_roots, "locale_roots": locales }))
}

// ---------------------------------------------------------------- testler

#[cfg(test)]
mod tests {
    use super::super::testutil::repo_db_copy;
    use super::*;
    use serde_json::json;

    fn obj(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    fn one(c: &Connection, sql: &str) -> Option<String> {
        c.query_row(sql, [], |r| r.get::<_, Option<String>>(0)).optional().unwrap().flatten()
    }

    fn n_log(c: &Connection, where_: &str) -> i64 {
        count(c, &format!("SELECT COUNT(*) FROM change_log WHERE {where_}"), []).unwrap()
    }

    fn first_verse(c: &Connection) -> String {
        one(c, "SELECT id FROM verses ORDER BY sure_no, ayet_no LIMIT 1").unwrap()
    }

    #[test]
    fn py_dumps_matches_python() {
        let v = json!({"meal": true, "ç": ["a\"b", 1, null]});
        assert_eq!(py_dumps(&v), r#"{"meal": true, "ç": ["a\"b", 1, null]}"#);
        assert_eq!(py_dumps(&json!({})), "{}");
    }

    #[test]
    fn update_verse_logs_and_overrides() {
        let (_d, db) = repo_db_copy();
        db.tx(|c| {
            let id = first_verse(c);
            assert!(!update_verse(c, "yok:0", Some("x"), None, None, "ali")?);
            assert!(!update_verse(c, &id, None, None, None, "ali")?);
            let old = one(c, &format!("SELECT meal FROM verses WHERE id='{id}'")).unwrap_or_default();
            assert!(update_verse(c, &id, Some("yeni meal"), Some("dn"), None, "ali")?);
            assert_eq!(one(c, &format!("SELECT meal FROM verses WHERE id='{id}'")).unwrap(), "yeni meal");
            assert_eq!(
                one(c, &format!("SELECT local_overrides FROM verses WHERE id='{id}'")).unwrap(),
                r#"{"meal": true, "dipnot": true}"#
            );
            assert_eq!(n_log(c, &format!("table_name='verses' AND record_id='{id}' AND changed_by='ali'")), 2);
            assert_eq!(
                one(c, &format!("SELECT old_value FROM change_log WHERE field_name='meal' AND record_id='{id}'")).unwrap_or_default(),
                old
            );
            // system: bayrak eklenmez, mevcut korunur
            assert!(update_verse(c, &id, None, None, Some("tp"), "sync")?);
            assert_eq!(
                one(c, &format!("SELECT local_overrides FROM verses WHERE id='{id}'")).unwrap(),
                r#"{"meal": true, "dipnot": true}"#
            );
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn verse_roots_validation_and_log() {
        let (_d, db) = repo_db_copy();
        db.tx(|c| {
            let id = first_verse(c);
            let rs: Vec<String> = col(c, "SELECT root FROM roots ORDER BY root LIMIT 2", [])?;
            assert!(matches!(update_verse_roots(c, "yok:0", &[], "a"), Err(WriteError::Invalid(m)) if m == "Ayet 'yok:0' bulunamadi."));
            let e = update_verse_roots(c, &id, &["zzzz".into()], "a").unwrap_err();
            assert_eq!(e.to_string(), "Kok 'zzzz' sozlukte bulunamadi. Once sozluge ekleyin.");
            let list = vec![rs[0].clone(), String::new(), rs[1].clone()];
            update_verse_roots(c, &id, &list, "ali").unwrap();
            let pos: Vec<i64> = col(c, &format!("SELECT position FROM verse_roots WHERE verse_id='{id}' ORDER BY position"), [])?;
            assert_eq!(pos, vec![0, 2]);
            assert_eq!(
                one(c, &format!("SELECT new_value FROM change_log WHERE table_name='verse_roots' AND field_name='roots' AND changed_by='ali' AND record_id='{id}'")).unwrap(),
                format!("{},,{}", rs[0], rs[1])
            );
            // tekrar eden kok: Db hatasi, savepoint eski hali geri getirir
            let dup = vec![rs[0].clone(), rs[0].clone()];
            assert!(matches!(update_verse_roots(c, &id, &dup, "ali"), Err(WriteError::Db(_))));
            let pos: Vec<i64> = col(c, &format!("SELECT position FROM verse_roots WHERE verse_id='{id}' ORDER BY position"), [])?;
            assert_eq!(pos, vec![0, 2]);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn root_crud() {
        let (_d, db) = repo_db_copy();
        db.tx(|c| {
            add_root(c, "ZZQ", "anlam", "ar", "tel", "ali").unwrap();
            assert_eq!(n_log(c, "table_name='roots' AND record_id='ZZQ' AND action='INSERT' AND field_name='root' AND changed_by='ali'"), 1);
            assert_eq!(n_log(c, "table_name='roots' AND record_id='ZZQ' AND field_name='meaning_tr'"), 1);
            let e = add_root(c, "ZZQ", "", "", "", "ali").unwrap_err();
            assert!(matches!(&e, WriteError::Conflict(m) if m == "Kok 'ZZQ' zaten mevcut."));
            assert!(matches!(add_root(c, "x", "", "", "", "a"), Err(WriteError::Db(_))));

            assert!(!update_root(c, "ZZQ", None, None, None, "ali")?);
            assert!(update_root(c, "ZZQ", Some("yeni"), None, Some("p2"), "ali")?);
            assert_eq!(one(c, "SELECT meaning_tr || '|' || pronunciation FROM roots WHERE root='ZZQ'").unwrap(), "yeni|p2");
            assert_eq!(
                one(c, "SELECT old_value || '>' || new_value FROM change_log WHERE field_name='manual' AND record_id='ZZQ'").unwrap(),
                "anlam>yeni"
            );
            assert!(update_root(c, "YOKYOK", Some("a"), None, None, "ali")?);
            assert_eq!(n_log(c, "record_id='YOKYOK'"), 0);

            delete_root(c, "ZZQ", "ali").unwrap();
            assert_eq!(n_log(c, "record_id='ZZQ' AND action='DELETE' AND field_name='root' AND old_value='ZZQ' AND changed_by='ali'"), 1);
            assert!(matches!(delete_root(c, "ZZQ", "ali"), Err(WriteError::Invalid(m)) if m == "Kok 'ZZQ' bulunamadi."));

            let used: String = one(c, "SELECT root FROM verse_roots LIMIT 1").unwrap();
            let n = count(c, "SELECT COUNT(*) FROM verse_roots WHERE root=?", [&used])?;
            let e = delete_root(c, &used, "ali").unwrap_err();
            assert_eq!(e.to_string(), format!("Kok '{used}' {n} ayette kullaniliyor. Once ayet koklerinden kaldirin."));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn bulk_roots() {
        let (_d, db) = repo_db_copy();
        db.tx(|c| {
            let total = count(c, "SELECT COUNT(*) FROM roots", [])?;
            let data = obj(json!({
                "_meta": {"x": 1},
                "AAB": {"meaning": "bir", "meaning_ar": "ب", "pronunciation": "p",
                        "derived": [{"word": "w1", "meaning": "m1"}, {"word": "w2"}]},
            }));
            let (a, u, r) = save_roots_bulk(c, &data, "ali")?;
            assert_eq!((a, u, r), (1, 0, total));
            assert_eq!(count(c, "SELECT COUNT(*) FROM roots", [])?, 1);
            assert_eq!(count(c, "SELECT COUNT(*) FROM verse_roots", [])?, 0);
            assert_eq!(count(c, "SELECT COUNT(*) FROM derived_words WHERE root='AAB'", [])?, 2);
            assert_eq!(one(c, "SELECT meaning_tr FROM derived_words WHERE word='w2'").unwrap(), "");
            assert_eq!(
                one(c, "SELECT new_value FROM change_log WHERE record_id='bulk' AND changed_by='ali'").unwrap(),
                format!("added=1,updated=0,removed={total}")
            );
            let (a, u, r) = save_roots_bulk(c, &data, "ali")?;
            assert_eq!((a, u, r), (0, 1, 0));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn root_translations_and_ui_locale() {
        let (_d, db) = repo_db_copy();
        db.tx(|c| {
            save_roots_bulk(c, &obj(json!({"AAB": {"meaning": "bir", "derived": [{"word": "w1", "meaning": "m1"}]}})), "ali")?;
            let data = obj(json!({
                "_meta": {},
                "AAB": {"meaning": "one", "derived": [{"word": "w1", "meaning": "d-one"}, {"word": "yok", "meaning": "x"}]},
                "NOPE": {"meaning": "skip"}
            }));
            assert_eq!(save_root_translations(c, "xx", &data, "ali")?, (1, 0));
            assert_eq!(save_root_translations(c, "xx", &data, "ali")?, (0, 1));
            assert_eq!(one(c, "SELECT meaning FROM derived_translations WHERE lang='xx'").unwrap(), "d-one");
            assert_eq!(count(c, "SELECT COUNT(*) FROM derived_translations WHERE lang='xx'", [])?, 1);
            assert_eq!(n_log(c, "table_name='root_translations' AND record_id='xx' AND new_value='added=1,updated=0'"), 1);

            let ui = obj(json!({"meta": {"name": "Xx", "nativeName": "Xx!"}, "a": "1", "b": "2", "c": 3}));
            assert_eq!(save_ui_locale(c, "xx", &ui, "ali")?, 2);
            assert_eq!(count(c, "SELECT COUNT(*) FROM ui_translations WHERE lang='xx'", [])?, 2);
            assert_eq!(one(c, "SELECT native_name || direction FROM locale_meta WHERE lang='xx'").unwrap(), "Xx!ltr");
            assert_eq!(n_log(c, "table_name='ui_translations' AND record_id='xx' AND new_value='2' AND changed_by='ali'"), 1);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn overrides_set_clear() {
        let (_d, db) = repo_db_copy();
        db.tx(|c| {
            let id = first_verse(c);
            c.execute("UPDATE verses SET local_overrides=NULL WHERE id=?", [&id])?;
            assert!(!set_local_override(c, "yok:0", "meal", "ali")?);
            assert!(!clear_local_override(c, "yok:0", "meal", "ali")?);
            assert!(set_local_override(c, &id, "meal", "ali")?);
            assert!(set_local_override(c, &id, "dipnot", "ali")?);
            let q = format!("SELECT local_overrides FROM verses WHERE id='{id}'");
            assert_eq!(one(c, &q).unwrap(), r#"{"meal": true, "dipnot": true}"#);
            assert!(clear_local_override(c, &id, "meal", "ali")?);
            assert_eq!(one(c, &q).unwrap(), r#"{"dipnot": true}"#);
            assert!(clear_local_override(c, &id, "dipnot", "ali")?);
            assert_eq!(one(c, &q), None);
            assert_eq!(n_log(c, &format!("record_id='{id}' AND action='UPDATE' AND field_name='override:meal' AND changed_by='ali'")), 2);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn export_writes_files() {
        let (_d, db) = repo_db_copy();
        let out = tempfile::tempdir().unwrap();
        let res = db.with(|c| Ok(export_all(c, out.path()))).unwrap().unwrap();
        let verses = db.with(|c| count(c, "SELECT COUNT(*) FROM verses", [])).unwrap();
        assert_eq!(res["quran_data"], json!(verses));
        let data: Value = serde_json::from_slice(&std::fs::read(out.path().join("quran_data.json")).unwrap()).unwrap();
        assert_eq!(data["nodes"].as_array().unwrap().len() as i64, verses);
        let roots: Value = serde_json::from_slice(&std::fs::read(out.path().join("quran_roots.json")).unwrap()).unwrap();
        assert_eq!(roots.as_object().unwrap().len(), res["quran_roots"].as_u64().unwrap() as usize);
        let first = roots.as_object().unwrap().values().next().unwrap();
        let keys: Vec<_> = first.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["meaning", "meaning_ar", "pronunciation", "derived", "ayahs", "count"]);
        for (lang, n) in res["locale_roots"].as_object().unwrap() {
            let f: Value = serde_json::from_slice(&std::fs::read(out.path().join(format!("locales/roots_{lang}.json"))).unwrap()).unwrap();
            assert_eq!(f.as_object().unwrap().len() as u64, n.as_u64().unwrap());
        }
    }
}
