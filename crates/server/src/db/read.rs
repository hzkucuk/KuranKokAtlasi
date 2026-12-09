//! Okuma sorgulari (v1 db.py ve db_schema.get_integrity_report ile ayni cikti).
//!
//! Alan sirasi ve bos degerler v1 ile ayni tutulur: arayuz ve uyum betigi buna bakar.

use super::DbResult;
use rusqlite::{types::ValueRef, Connection, Params, Row};
use serde_json::{json, Map, Value};

// ---------------------------------------------------------------- yardimcilar

pub(crate) fn to_json(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => Value::String(String::from_utf8_lossy(b).into_owned()),
    }
}

/// Python'daki dict(row): sutunlar sorgudaki sirayla.
pub(crate) fn row_map(row: &Row<'_>) -> DbResult<Map<String, Value>> {
    let stmt = row.as_ref();
    let mut m = Map::new();
    for i in 0..stmt.column_count() {
        m.insert(stmt.column_name(i)?.to_string(), to_json(row.get_ref(i)?));
    }
    Ok(m)
}

pub(crate) fn maps<P: Params>(c: &Connection, sql: &str, p: P) -> DbResult<Vec<Value>> {
    let mut st = c.prepare(sql)?;
    let rows = st.query_map(p, |r| row_map(r).map(Value::Object))?;
    rows.collect()
}

pub(crate) fn col<T: rusqlite::types::FromSql, P: Params>(c: &Connection, sql: &str, p: P) -> DbResult<Vec<T>> {
    let mut st = c.prepare(sql)?;
    let rows = st.query_map(p, |r| r.get::<_, T>(0))?;
    rows.collect()
}

pub(crate) fn count<P: Params>(c: &Connection, sql: &str, p: P) -> DbResult<i64> {
    c.query_row(sql, p, |r| r.get(0))
}

fn opt_str(r: &Row<'_>, name: &str) -> DbResult<String> {
    Ok(r.get::<_, Option<String>>(name)?.unwrap_or_default())
}

fn parse_json(text: &str) -> Option<Value> {
    serde_json::from_str(text).ok()
}

fn pages(total: i64, limit: i64) -> i64 {
    if limit <= 0 {
        return 0;
    }
    (total + limit - 1).div_euclid(limit)
}

fn like(s: &str) -> String {
    format!("%{s}%")
}

// ---------------------------------------------------------------- tam veri

/// Arayuzun 3B sahnesi icin tam veri (v1 _build_full_data).
pub fn full_data(c: &Connection) -> DbResult<Value> {
    let mut roots_by_verse: std::collections::HashMap<String, Vec<Value>> = Default::default();
    {
        let mut st = c.prepare("SELECT verse_id, root FROM verse_roots ORDER BY verse_id, position")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let vid: String = r.get(0)?;
            let root: String = r.get(1)?;
            roots_by_verse.entry(vid).or_default().push(Value::String(root));
        }
    }
    let mut nodes = Vec::new();
    let mut st = c.prepare("SELECT * FROM verses ORDER BY sure_no, ayet_no")?;
    let mut rows = st.query([])?;
    while let Some(v) = rows.next()? {
        let id: String = v.get("id")?;
        let mut node = Map::new();
        node.insert("id".into(), json!(id));
        node.insert("surah".into(), json!(opt_str(v, "surah")?));
        node.insert("text".into(), to_json(v.get_ref("ayet")?));
        node.insert("translation".into(), json!(opt_str(v, "meal")?));
        node.insert("roots".into(), roots_by_verse.remove(&id).map(Value::Array).unwrap_or(Value::Null));
        if let Some(d) = v.get::<_, Option<String>>("dipnot")?.filter(|s| !s.is_empty()) {
            node.insert("dipnot".into(), json!(d));
        }
        for field in ["dipnot_parsed", "mapping_data", "tefsir_popup"] {
            if let Some(t) = v.get::<_, Option<String>>(field)?.filter(|s| !s.is_empty()) {
                if let Some(p) = parse_json(&t) {
                    node.insert(field.into(), p);
                }
            }
        }
        if let Some(a) = v.get::<_, Option<String>>("audio")?.filter(|s| !s.is_empty()) {
            node.insert("audio".into(), json!(a));
        }
        nodes.push(Value::Object(node));
    }
    Ok(json!({ "nodes": nodes }))
}

/// Kok sozlugu (v1 _build_full_roots).
pub fn full_roots(c: &Connection) -> DbResult<Value> {
    let mut derived: std::collections::HashMap<String, Vec<Value>> = Default::default();
    {
        let mut st = c.prepare("SELECT root, word, meaning_tr FROM derived_words ORDER BY rowid")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            derived
                .entry(r.get(0)?)
                .or_default()
                .push(json!({ "word": to_json(r.get_ref(1)?), "meaning": to_json(r.get_ref(2)?) }));
        }
    }
    let mut ayahs: std::collections::HashMap<String, Vec<Value>> = Default::default();
    {
        let mut st = c.prepare("SELECT root, verse_id FROM verse_roots ORDER BY root, verse_id")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            ayahs.entry(r.get(0)?).or_default().push(to_json(r.get_ref(1)?));
        }
    }
    let mut out = Map::new();
    let mut st = c.prepare("SELECT * FROM roots ORDER BY root")?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let root: String = r.get("root")?;
        let a = ayahs.remove(&root).unwrap_or_default();
        let n = a.len();
        let mut e = Map::new();
        e.insert("meaning".into(), to_json(r.get_ref("meaning_tr")?));
        e.insert("meaning_ar".into(), json!(opt_str(r, "meaning_ar")?));
        e.insert("pronunciation".into(), json!(opt_str(r, "pronunciation")?));
        e.insert("derived".into(), Value::Array(derived.remove(&root).unwrap_or_default()));
        e.insert("ayahs".into(), Value::Array(a));
        e.insert("count".into(), json!(n));
        out.insert(root, Value::Object(e));
    }
    Ok(Value::Object(out))
}

// ---------------------------------------------------------------- ceviriler, diller

pub fn root_translations(c: &Connection, lang: &str) -> DbResult<Value> {
    let mut out = Map::new();
    let mut st = c.prepare("SELECT rt.root, rt.meaning FROM root_translations rt WHERE rt.lang=?")?;
    let mut der = c.prepare(
        "SELECT dw.word, dt.meaning FROM derived_words dw \
         JOIN derived_translations dt ON dw.id = dt.derived_id WHERE dw.root = ? AND dt.lang = ?",
    )?;
    let mut rows = st.query([lang])?;
    while let Some(t) = rows.next()? {
        let root: String = t.get(0)?;
        let mut e = Map::new();
        e.insert("meaning".into(), to_json(t.get_ref(1)?));
        let d: Vec<Value> = der
            .query_map((root.as_str(), lang), |d| Ok(json!({ "word": to_json(d.get_ref(0)?), "meaning": to_json(d.get_ref(1)?) })))?
            .collect::<DbResult<_>>()?;
        if !d.is_empty() {
            e.insert("derived".into(), Value::Array(d));
        }
        out.insert(root, Value::Object(e));
    }
    Ok(Value::Object(out))
}

pub fn list_ui_languages(c: &Connection) -> DbResult<Value> {
    Ok(Value::Array(maps(c, "SELECT * FROM locale_meta ORDER BY lang", [])?))
}

pub fn ui_locale(c: &Connection, lang: &str) -> DbResult<Option<Value>> {
    let meta = c.query_row("SELECT * FROM locale_meta WHERE lang=?", [lang], |m| {
        Ok(json!({
            "code": to_json(m.get_ref("lang")?),
            "name": to_json(m.get_ref("name")?),
            "nativeName": to_json(m.get_ref("native_name")?),
            "flag": to_json(m.get_ref("flag")?),
            "direction": to_json(m.get_ref("direction")?),
            "besmeleAudio": to_json(m.get_ref("besmele_audio")?),
        }))
    });
    let meta = match meta {
        Ok(m) => m,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut out = Map::new();
    out.insert("meta".into(), meta);
    let mut st = c.prepare("SELECT key, value FROM ui_translations WHERE lang=? ORDER BY key")?;
    let mut rows = st.query([lang])?;
    while let Some(r) = rows.next()? {
        out.insert(r.get(0)?, to_json(r.get_ref(1)?));
    }
    Ok(Some(Value::Object(out)))
}

// ---------------------------------------------------------------- editor tablolari

pub struct ListQuery<'a> {
    pub page: i64,
    pub limit: i64,
    pub search: &'a str,
    pub sort_by: &'a str,
    pub sort_dir: &'a str,
}

fn dir(d: &str) -> &'static str {
    if d == "desc" { "DESC" } else { "ASC" }
}

pub fn list_verses(c: &Connection, q: &ListQuery<'_>) -> DbResult<Value> {
    let (where_sql, params): (&str, Vec<String>) = if q.search.is_empty() {
        ("", vec![])
    } else {
        ("WHERE v.id LIKE ? OR v.ayet LIKE ? OR v.meal LIKE ? OR v.surah LIKE ?", vec![like(q.search); 4])
    };
    let total = count(c, &format!("SELECT COUNT(*) FROM verses v {where_sql}"), rusqlite::params_from_iter(&params))?;
    let d = dir(q.sort_dir);
    let order = match q.sort_by {
        "id" => format!("ORDER BY v.sure_no {d}, v.ayet_no {d}"),
        s @ ("sure_no" | "ayet_no" | "surah" | "meal") => format!("ORDER BY v.{s} {d}"),
        _ => "ORDER BY v.sure_no ASC, v.ayet_no ASC".into(),
    };
    let sql = format!("SELECT v.* FROM verses v {where_sql} {order} LIMIT ? OFFSET ?");
    let mut all: Vec<rusqlite::types::Value> = params.iter().map(|s| s.clone().into()).collect();
    all.push(q.limit.into());
    all.push(((q.page - 1) * q.limit).into());
    let mut roots_st = c.prepare("SELECT root FROM verse_roots WHERE verse_id=? ORDER BY position")?;
    let mut st = c.prepare(&sql)?;
    let mut rows = st.query(rusqlite::params_from_iter(all))?;
    let mut items = Vec::new();
    while let Some(v) = rows.next()? {
        let id: String = v.get("id")?;
        let roots: Vec<String> = roots_st.query_map([&id], |r| r.get(0))?.collect::<DbResult<_>>()?;
        let mut m = Map::new();
        m.insert("id".into(), json!(id));
        m.insert("sure_no".into(), to_json(v.get_ref("sure_no")?));
        m.insert("ayet_no".into(), to_json(v.get_ref("ayet_no")?));
        m.insert("surah".into(), json!(opt_str(v, "surah")?));
        m.insert("ayet".into(), to_json(v.get_ref("ayet")?));
        m.insert("meal".into(), json!(opt_str(v, "meal")?));
        m.insert("dipnot".into(), json!(opt_str(v, "dipnot")?));
        m.insert("tefsir_popup".into(), json!(opt_str(v, "tefsir_popup")?));
        m.insert("roots".into(), json!(roots));
        m.insert("local_overrides".into(), json!(opt_str(v, "local_overrides")?));
        items.push(Value::Object(m));
    }
    Ok(json!({ "items": items, "total": total, "page": q.page, "limit": q.limit, "pages": pages(total, q.limit) }))
}

pub fn list_roots(c: &Connection, q: &ListQuery<'_>) -> DbResult<Value> {
    let (where_sql, params): (&str, Vec<String>) = if q.search.is_empty() {
        ("", vec![])
    } else {
        ("WHERE r.root LIKE ? OR r.meaning_tr LIKE ? OR r.pronunciation LIKE ?", vec![like(q.search); 3])
    };
    let total = count(c, &format!("SELECT COUNT(*) FROM roots r {where_sql}"), rusqlite::params_from_iter(&params))?;
    let d = dir(q.sort_dir);
    let order = match q.sort_by {
        s @ ("root" | "meaning_tr" | "pronunciation") => format!("ORDER BY r.{s} {d}"),
        _ => "ORDER BY r.root ASC".into(),
    };
    let sql = format!("SELECT r.* FROM roots r {where_sql} {order} LIMIT ? OFFSET ?");
    let mut all: Vec<rusqlite::types::Value> = params.iter().map(|s| s.clone().into()).collect();
    all.push(q.limit.into());
    all.push(((q.page - 1) * q.limit).into());
    let mut vc = c.prepare("SELECT COUNT(*) FROM verse_roots WHERE root=?")?;
    let mut dc = c.prepare("SELECT COUNT(*) FROM derived_words WHERE root=?")?;
    let mut st = c.prepare(&sql)?;
    let mut rows = st.query(rusqlite::params_from_iter(all))?;
    let mut items = Vec::new();
    while let Some(r) = rows.next()? {
        let root: String = r.get("root")?;
        let verse_count: i64 = vc.query_row([&root], |x| x.get(0))?;
        let derived_count: i64 = dc.query_row([&root], |x| x.get(0))?;
        let mut m = Map::new();
        m.insert("root".into(), json!(root));
        m.insert("meaning_tr".into(), to_json(r.get_ref("meaning_tr")?));
        m.insert("meaning_ar".into(), json!(opt_str(r, "meaning_ar")?));
        m.insert("pronunciation".into(), json!(opt_str(r, "pronunciation")?));
        m.insert("verse_count".into(), json!(verse_count));
        m.insert("derived_count".into(), json!(derived_count));
        items.push(Value::Object(m));
    }
    Ok(json!({ "items": items, "total": total, "page": q.page, "limit": q.limit, "pages": pages(total, q.limit) }))
}

pub fn list_translations(c: &Connection, lang: Option<&str>, page: i64, limit: i64, search: &str) -> DbResult<Value> {
    let mut conds = Vec::new();
    let mut params: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(l) = lang.filter(|l| !l.is_empty()) {
        conds.push("rt.lang=?");
        params.push(l.to_string().into());
    }
    if !search.is_empty() {
        conds.push("(rt.root LIKE ? OR rt.meaning LIKE ?)");
        params.push(like(search).into());
        params.push(like(search).into());
    }
    let where_sql = if conds.is_empty() { String::new() } else { format!("WHERE {}", conds.join(" AND ")) };
    let total = count(c, &format!("SELECT COUNT(*) FROM root_translations rt {where_sql}"), rusqlite::params_from_iter(&params))?;
    let mut all = params.clone();
    all.push(limit.into());
    all.push(((page - 1) * limit).into());
    let items = maps(
        c,
        &format!("SELECT rt.* FROM root_translations rt {where_sql} ORDER BY rt.lang, rt.root LIMIT ? OFFSET ?"),
        rusqlite::params_from_iter(all),
    )?;
    let langs: Vec<String> = col(c, "SELECT DISTINCT lang FROM root_translations ORDER BY lang", [])?;
    Ok(json!({ "items": items, "total": total, "page": page, "limit": limit, "pages": pages(total, limit), "languages": langs }))
}

// ---------------------------------------------------------------- tekil kayitlar

pub fn root(c: &Connection, key: &str) -> DbResult<Option<Value>> {
    let mut found = maps(c, "SELECT * FROM roots WHERE root=?", [key])?;
    let Some(Value::Object(mut m)) = found.pop() else { return Ok(None) };
    m.insert("derived".into(), Value::Array(maps(c, "SELECT * FROM derived_words WHERE root=?", [key])?));
    m.insert("verse_count".into(), json!(count(c, "SELECT COUNT(*) FROM verse_roots WHERE root=?", [key])?));
    Ok(Some(Value::Object(m)))
}

pub fn root_detail(c: &Connection, key: &str) -> DbResult<Option<Value>> {
    let base = c.query_row("SELECT * FROM roots WHERE root=?", [key], |r| {
        let mut m = Map::new();
        m.insert("root".into(), to_json(r.get_ref("root")?));
        m.insert("meaning_tr".into(), to_json(r.get_ref("meaning_tr")?));
        m.insert("meaning_ar".into(), json!(opt_str(r, "meaning_ar")?));
        m.insert("pronunciation".into(), json!(opt_str(r, "pronunciation")?));
        Ok(m)
    });
    let mut m = match base {
        Ok(m) => m,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
        Err(e) => return Err(e),
    };
    let derived: Vec<Value> = {
        let mut st = c.prepare("SELECT * FROM derived_words WHERE root=?")?;
        let rows = st.query_map([key], |d| {
            Ok(json!({ "id": to_json(d.get_ref("id")?), "word": to_json(d.get_ref("word")?), "meaning_tr": to_json(d.get_ref("meaning_tr")?) }))
        })?;
        rows.collect::<DbResult<_>>()?
    };
    m.insert("derived".into(), Value::Array(derived));
    let verses: Vec<String> = col(c, "SELECT verse_id FROM verse_roots WHERE root=? ORDER BY verse_id", [key])?;
    m.insert("verses".into(), json!(verses));
    let mut tr = Map::new();
    let mut st = c.prepare("SELECT lang, meaning FROM root_translations WHERE root=?")?;
    let mut rows = st.query([key])?;
    while let Some(t) = rows.next()? {
        tr.insert(t.get(0)?, to_json(t.get_ref(1)?));
    }
    m.insert("translations".into(), Value::Object(tr));
    Ok(Some(Value::Object(m)))
}

pub fn verse_roots(c: &Connection, verse_id: &str) -> DbResult<Value> {
    Ok(Value::Array(maps(c, "SELECT root, position FROM verse_roots WHERE verse_id=? ORDER BY position", [verse_id])?))
}

fn parse_overrides(raw: Option<String>) -> Value {
    raw.filter(|s| !s.is_empty())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or_else(|| json!({}))
}

pub fn local_overrides(c: &Connection, verse_id: &str) -> DbResult<Value> {
    match c.query_row("SELECT local_overrides FROM verses WHERE id=?", [verse_id], |r| r.get::<_, Option<String>>(0)) {
        Ok(raw) => Ok(parse_overrides(raw)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(json!({})),
        Err(e) => Err(e),
    }
}

pub fn all_overrides(c: &Connection) -> DbResult<Value> {
    let mut st = c.prepare(
        "SELECT id, surah, ayet_no, local_overrides FROM verses WHERE local_overrides IS NOT NULL AND TRIM(local_overrides) != ''",
    )?;
    let mut rows = st.query([])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let raw: Option<String> = r.get(3)?;
        let Some(ov) = raw.and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { continue };
        let truthy = match &ov {
            Value::Object(o) => !o.is_empty(),
            Value::Array(a) => !a.is_empty(),
            Value::Null | Value::Bool(false) => false,
            Value::String(s) => !s.is_empty(),
            Value::Number(n) => n.as_f64() != Some(0.0),
            Value::Bool(true) => true,
        };
        if truthy {
            out.push(json!({ "id": to_json(r.get_ref(0)?), "surah": to_json(r.get_ref(1)?), "ayet_no": to_json(r.get_ref(2)?), "overrides": ov }));
        }
    }
    Ok(Value::Array(out))
}

// ---------------------------------------------------------------- denetim, istatistik, gecmis

pub fn stats(c: &Connection) -> DbResult<Value> {
    Ok(json!({
        "verses": count(c, "SELECT COUNT(*) FROM verses", [])?,
        "roots": count(c, "SELECT COUNT(*) FROM roots", [])?,
        "verse_roots": count(c, "SELECT COUNT(*) FROM verse_roots", [])?,
        "derived_words": count(c, "SELECT COUNT(*) FROM derived_words", [])?,
        "translations": count(c, "SELECT COUNT(*) FROM root_translations", [])?,
        "languages": col::<String, _>(c, "SELECT DISTINCT lang FROM root_translations", [])?,
        "change_log_entries": count(c, "SELECT COUNT(*) FROM change_log", [])?,
    }))
}

fn missing_translations(c: &Connection, total_roots: i64, distinct: bool) -> DbResult<Map<String, Value>> {
    let mut out = Map::new();
    let langs: Vec<String> = col(c, "SELECT DISTINCT lang FROM root_translations", [])?;
    let sql = if distinct {
        "SELECT COUNT(DISTINCT root) FROM root_translations WHERE lang=?"
    } else {
        "SELECT COUNT(*) FROM root_translations WHERE lang=?"
    };
    for lang in langs {
        let n = count(c, sql, [&lang])?;
        if n < total_roots {
            out.insert(lang, json!(total_roots - n));
        }
    }
    Ok(out)
}

/// v1 db_schema.get_integrity_report
pub fn integrity(c: &Connection) -> DbResult<Value> {
    let roots = count(c, "SELECT COUNT(*) FROM roots", [])?;
    let mut r = json!({
        "verses": count(c, "SELECT COUNT(*) FROM verses", [])?,
        "roots": roots,
        "verse_roots": count(c, "SELECT COUNT(*) FROM verse_roots", [])?,
        "derived_words": count(c, "SELECT COUNT(*) FROM derived_words", [])?,
        "root_translations": count(c, "SELECT COUNT(*) FROM root_translations", [])?,
        "change_log": count(c, "SELECT COUNT(*) FROM change_log", [])?,
        "ui_translations": count(c, "SELECT COUNT(*) FROM ui_translations", [])?,
        "locale_meta": count(c, "SELECT COUNT(*) FROM locale_meta", [])?,
        "fk_violations": maps(c, "PRAGMA foreign_key_check", [])?,
        "orphan_roots": col::<String, _>(c, "SELECT r.root FROM roots r LEFT JOIN verse_roots vr ON r.root = vr.root WHERE vr.root IS NULL", [])?,
        "missing_meanings": col::<String, _>(c, "SELECT root FROM roots WHERE meaning_tr IS NULL OR TRIM(meaning_tr) = ''", [])?,
        "missing_translations": missing_translations(c, roots, false)?,
    });
    let empty = |k: &str| r[k].as_array().is_none_or(Vec::is_empty);
    let healthy = empty("fk_violations") && empty("orphan_roots") && empty("missing_meanings");
    r["healthy"] = json!(healthy);
    Ok(r)
}

fn id_surah<P: Params>(c: &Connection, sql: &str, p: P) -> DbResult<Vec<Value>> {
    let mut st = c.prepare(sql)?;
    let rows = st.query_map(p, |r| Ok(json!({ "id": to_json(r.get_ref(0)?), "surah": to_json(r.get_ref(1)?) })))?;
    rows.collect()
}

/// v1 data_audit
pub fn audit(c: &Connection) -> DbResult<Value> {
    let total_verses = count(c, "SELECT COUNT(*) FROM verses", [])?;
    let total_roots = count(c, "SELECT COUNT(*) FROM roots", [])?;
    let no_roots = id_surah(c, "SELECT v.id, v.surah, v.ayet FROM verses v LEFT JOIN verse_roots vr ON v.id = vr.verse_id WHERE vr.verse_id IS NULL ORDER BY v.sure_no, v.ayet_no", [])?;
    let empty_meal = id_surah(c, "SELECT id, surah, ayet FROM verses WHERE meal IS NULL OR TRIM(meal) = '' ORDER BY sure_no, ayet_no", [])?;
    let empty_dipnot = count(c, "SELECT COUNT(*) FROM verses WHERE dipnot IS NULL OR TRIM(dipnot) = ''", [])?;
    let empty_tefsir = id_surah(c, "SELECT id, surah FROM verses WHERE tefsir_popup IS NULL OR TRIM(tefsir_popup) = '' OR TRIM(tefsir_popup) = '[]' ORDER BY sure_no, ayet_no", [])?;
    let fk = maps(c, "PRAGMA foreign_key_check", [])?.len();
    let summary = maps(
        c,
        "SELECT v.surah, COUNT(*) as total, \
         SUM(CASE WHEN vr_cnt IS NULL OR vr_cnt = 0 THEN 1 ELSE 0 END) as no_roots, \
         SUM(CASE WHEN v.meal IS NULL OR TRIM(v.meal) = '' THEN 1 ELSE 0 END) as no_meal, \
         SUM(CASE WHEN v.dipnot IS NULL OR TRIM(v.dipnot) = '' THEN 1 ELSE 0 END) as no_dipnot, \
         SUM(CASE WHEN v.tefsir_popup IS NULL OR TRIM(v.tefsir_popup) = '' OR TRIM(v.tefsir_popup) = '[]' THEN 1 ELSE 0 END) as no_tefsir \
         FROM verses v LEFT JOIN (SELECT verse_id, COUNT(*) as vr_cnt FROM verse_roots GROUP BY verse_id) vrc ON v.id = vrc.verse_id \
         GROUP BY v.sure_no ORDER BY v.sure_no",
        [],
    )?;
    let score = if total_verses > 0 {
        let filled = (total_verses - empty_meal.len() as i64) + (total_verses - no_roots.len() as i64) + (total_verses - empty_tefsir.len() as i64);
        json!(py_round1(filled as f64 / (total_verses * 3) as f64 * 100.0))
    } else {
        json!(0)
    };
    Ok(json!({
        "score": score,
        "total_verses": total_verses,
        "total_roots": total_roots,
        "no_roots": no_roots,
        "empty_meal": empty_meal,
        "empty_dipnot_count": empty_dipnot,
        "empty_tefsir": empty_tefsir,
        "empty_tefsir_count": empty_tefsir.len(),
        "empty_meaning": col::<String, _>(c, "SELECT root FROM roots WHERE meaning_tr IS NULL OR TRIM(meaning_tr) = ''", [])?,
        "empty_pronunciation": col::<String, _>(c, "SELECT root FROM roots WHERE pronunciation IS NULL OR TRIM(pronunciation) = ''", [])?,
        "orphan_roots": col::<String, _>(c, "SELECT r.root FROM roots r LEFT JOIN verse_roots vr ON r.root = vr.root WHERE vr.root IS NULL", [])?,
        "undefined_roots": col::<String, _>(c, "SELECT DISTINCT vr.root FROM verse_roots vr LEFT JOIN roots r ON vr.root = r.root WHERE r.root IS NULL", [])?,
        "missing_translations": missing_translations(c, total_roots, true)?,
        "fk_violations": fk,
        "surah_summary": summary,
    }))
}

/// Python round(x, 1): yarim degerlerde cifte yuvarlar; burada ondalik gosterimden
/// gecerek ayni sonucu veririz (skor yalniz gosterim icin).
fn py_round1(x: f64) -> f64 {
    format!("{x:.1}").parse().unwrap_or(x)
}

pub fn change_log(c: &Connection, table: Option<&str>, limit: i64, page: i64, search: &str) -> DbResult<Value> {
    let mut parts = Vec::new();
    let mut params: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(t) = table.filter(|t| !t.is_empty()) {
        parts.push("table_name=?");
        params.push(t.to_string().into());
    }
    if !search.is_empty() {
        parts.push("(record_id LIKE ? OR field_name LIKE ? OR old_value LIKE ? OR new_value LIKE ? OR changed_by LIKE ?)");
        for _ in 0..5 {
            params.push(like(search).into());
        }
    }
    let where_sql = if parts.is_empty() { String::new() } else { format!(" WHERE {}", parts.join(" AND ")) };
    let total = count(c, &format!("SELECT COUNT(*) FROM change_log{where_sql}"), rusqlite::params_from_iter(&params))?;
    let mut all = params.clone();
    all.push(limit.into());
    all.push(((page - 1) * limit).into());
    let items = maps(c, &format!("SELECT * FROM change_log{where_sql} ORDER BY changed_at DESC LIMIT ? OFFSET ?"), rusqlite::params_from_iter(all))?;
    let tables: Vec<String> = col(c, "SELECT DISTINCT table_name FROM change_log ORDER BY table_name", [])?;
    Ok(json!({
        "items": items, "total": total, "page": page, "limit": limit,
        "pages": if total > 0 { pages(total, limit) } else { 1 },
        "tables": tables,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::testutil::repo_db_copy;

    #[test]
    fn full_data_shape() {
        let (_d, db) = repo_db_copy();
        let v = db.with(full_data).unwrap();
        let nodes = v["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 6236);
        let first = nodes[0].as_object().unwrap();
        let keys: Vec<&str> = first.keys().map(String::as_str).take(5).collect();
        assert_eq!(keys, ["id", "surah", "text", "translation", "roots"]);
    }

    #[test]
    fn roots_and_lists() {
        let (_d, db) = repo_db_copy();
        let r = db.with(full_roots).unwrap();
        assert!(r.as_object().unwrap().len() > 1000);
        let q = ListQuery { page: 1, limit: 5, search: "", sort_by: "id", sort_dir: "desc" };
        let l = db.with(|c| list_verses(c, &q)).unwrap();
        assert_eq!(l["items"].as_array().unwrap().len(), 5);
        assert_eq!(l["items"][0]["sure_no"], 114);
        let a = db.with(audit).unwrap();
        assert!(a["score"].is_number());
    }
}
