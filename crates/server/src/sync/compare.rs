//! DB ile site arasi karsilastirma ve duzeltme (sync_check.py: compare_surah, apply_fixes).

use super::{tables, SiteVerse};
use crate::auth::truthy;
use regex::Regex;
use rusqlite::Connection;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Python `\s` (str): Unicode bosluk + \x1c-\x1f.
const WS: &str = r"\s\x1c-\x1f";

fn re(p: &str) -> Regex {
    Regex::new(&p.replace("WS", WS)).expect("regex")
}

static RE_SPACES: LazyLock<Regex> = LazyLock::new(|| re(r"[WS]+"));
static RE_MARKER: LazyLock<Regex> = LazyLock::new(|| re(r"\[[WS]*(\d*)[WS]*\*[WS]*\][WS]*"));
static RE_SPLIT: LazyLock<Regex> = LazyLock::new(|| re(r"\n[WS]*\n[WS]*\n?[WS]*\[\d*\*\]"));
static RE_RICH: LazyLock<Regex> = LazyLock::new(|| {
    let l = "A-Z\u{c2}\u{ce}\u{db}\u{c7}\u{15e}\u{11e}\u{dc}\u{d6}a-z\u{e2}\u{ee}\u{fb}\u{e7}\u{15f}\u{11f}\u{fc}\u{f6}\u{131}\u{130}'\\-";
    re(&format!(r"(?:([{l}]+(?:[WS\-][{l}]+)*)[WS]+)?(\d{{1,3}})/[WS]*(\d[\d{WS}\-,]*)"))
});
static RE_CLEAN: LazyLock<Regex> = LazyLock::new(|| re(r"[WS]+"));

/// Python `str.strip()`.
pub fn py_strip(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || ('\x1c'..='\x1f').contains(&c))
}

fn head(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn tail_chars(s: &str, n: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    c[c.len().saturating_sub(n)..].iter().collect()
}

/// Python `json.dumps(v, ensure_ascii=False)` (varsayilan ayiricilar).
pub fn py_dumps(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(py_dumps).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, v)| format!("{}: {}", Value::String(k.clone()), py_dumps(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        other => other.to_string(),
    }
}

// ---- parse_rich_text

fn normalize_name(name: &str) -> String {
    let mut n = name.trim().to_lowercase();
    for (a, b) in [
        ('\u{ee}', 'i'), ('\u{e2}', 'a'), ('\u{fb}', 'u'), ('\u{f6}', 'o'), ('\u{fc}', 'u'), ('\u{15f}', 's'),
        ('\u{11f}', 'g'), ('\u{e7}', 'c'), ('\u{131}', 'i'), ('\u{2019}', '\''), ('\u{b4}', '\''),
    ] {
        n = n.replace(a, &b.to_string());
    }
    n
}

fn clean_spec(spec: &str) -> String {
    py_strip(&RE_CLEAN.replace_all(spec, "")).trim_matches(['.', ',', ';', ')', '(']).to_string()
}

fn expand_range(sid: u32, spec: &str) -> Vec<String> {
    let spec = clean_spec(spec);
    let mut coords = Vec::new();
    for part in spec.split(',') {
        let part = py_strip(part);
        if part.is_empty() {
            continue;
        }
        if part.contains('-') {
            let pieces: Vec<&str> = part.split('-').collect();
            let (s, e) = (crate::util::py_int(py_strip(pieces[0])), crate::util::py_int(py_strip(pieces[pieces.len() - 1])));
            if let (Ok(s), Ok(e)) = (s, e) {
                if e - s > 300 || s < 1 {
                    continue;
                }
                coords.extend((s..=e).map(|i| format!("{sid}:{i}")));
            }
        } else if part.chars().all(|c| c.is_numeric()) {
            coords.push(format!("{sid}:{part}"));
        }
    }
    coords
}

/// Dipnot metnini baglanti/duz metin parcalarina boler: (segments, connections).
pub fn parse_rich_text(text: &str) -> (Vec<Value>, Vec<Value>) {
    let mut segments = Vec::new();
    let mut connections = Vec::new();
    let mut last_end = 0;
    for m in RE_RICH.captures_iter(text) {
        let whole = m.get(0).unwrap();
        let sname = m.get(1).map(|g| py_strip(g.as_str())).unwrap_or("");
        let snum = m.get(2).unwrap().as_str();
        let sid = if sname.is_empty() { None } else { tables::surah_id(&normalize_name(sname)) };
        let sid = match sid {
            Some(s) => s,
            None => match snum.parse::<u32>() {
                Ok(n) if (1..=114).contains(&n) => n,
                _ => continue,
            },
        };
        let aspec = clean_spec(m.get(3).unwrap().as_str());
        if aspec.is_empty() {
            continue;
        }
        let targets = expand_range(sid, &aspec);
        if targets.is_empty() {
            continue;
        }
        if whole.start() > last_end {
            let t = &text[last_end..whole.start()];
            if !py_strip(t).is_empty() {
                segments.push(json!({"type": "text", "content": t}));
            }
        }
        let lc = if sname.is_empty() { format!("{snum}/{aspec}") } else { format!("{sname} {snum}/{aspec}") };
        segments.push(json!({"type": "link", "content": lc, "targets": targets}));
        for t in &targets {
            connections.push(json!({"target_coordinate": t, "context": lc}));
        }
        last_end = whole.end();
    }
    if last_end < text.len() {
        let r = &text[last_end..];
        if !py_strip(r).is_empty() {
            segments.push(json!({"type": "text", "content": r}));
        }
    }
    (segments, connections)
}

// ---- metin karsilastirma

pub fn normalize_text(text: &str) -> String {
    let t = text.replace('\u{a0}', " ").replace("\r\n", "\n").replace('\r', "\n");
    py_strip(&RE_SPACES.replace_all(&t, " ")).to_string()
}

fn deep_normalize(text: &str) -> String {
    let t = normalize_text(text);
    let t = RE_MARKER.replace_all(&t, "[$1*] ").into_owned();
    t.replace(['\u{201c}', '\u{201d}'], "\"").replace(['\u{2018}', '\u{2019}'], "'")
}

pub fn texts_match(db_text: &str, site_text: &str) -> bool {
    let a = deep_normalize(db_text);
    let b = deep_normalize(site_text);
    if a.is_empty() && b.is_empty() {
        return true;
    }
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let (la, lb) = (a.chars().count(), b.chars().count());
    let (shorter, longer) = (la.min(lb), la.max(lb));
    if (shorter as f64) / (longer as f64) < 0.90 {
        return false;
    }
    let n = shorter.min(80);
    head(&a, n) == head(&b, n) || tail_chars(&a, n) == tail_chars(&b, n)
}

/// Meal ve dipnotu ayirir.
pub fn split_meal_dipnot(text: &str) -> (String, String) {
    let t = py_strip(&text.replace('\u{a0}', " ")).to_string();
    match RE_SPLIT.find(&t) {
        Some(m) => (py_strip(&t[..m.start()]).to_string(), py_strip(&t[m.start()..]).to_string()),
        None => (t, String::new()),
    }
}

// ---- compare_surah

#[derive(Default)]
struct DbVerse {
    ayet: String,
    meal: String,
    dipnot: String,
    dipnot_parsed: String,
    mapping_data: String,
    tefsir_popup: String,
    overrides: Value,
}

/// Bir duzeltme: kimlik + (sutun, deger) sirali.
#[derive(Debug, Clone, Default)]
pub struct Fix {
    pub id: String,
    pub fields: Vec<(&'static str, String)>,
}

impl Fix {
    fn get(&self, k: &str) -> Option<&str> {
        self.fields.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str())
    }
    fn set(&mut self, k: &'static str, v: String) {
        match self.fields.iter_mut().find(|(n, _)| *n == k) {
            Some(f) => f.1 = v,
            None => self.fields.push((k, v)),
        }
    }
}

fn load_surah(c: &Connection, n: i64) -> rusqlite::Result<HashMap<i64, DbVerse>> {
    let mut st = c.prepare(
        "SELECT id, ayet_no, ayet, meal, dipnot, dipnot_parsed, mapping_data, tefsir_popup, local_overrides \
         FROM verses WHERE sure_no = ? ORDER BY ayet_no",
    )?;
    let mut out = HashMap::new();
    let mut rows = st.query([n])?;
    while let Some(r) = rows.next()? {
        let t = |i: usize| r.get::<_, Option<String>>(i).ok().flatten().unwrap_or_default();
        let overrides = match r.get::<_, Option<String>>(8).ok().flatten().filter(|s| !s.is_empty()) {
            Some(s) => serde_json::from_str::<Value>(&s).ok().filter(Value::is_object).unwrap_or(Value::Null),
            None => Value::Null,
        };
        let no: i64 = r.get(1)?;
        out.insert(
            no,
            DbVerse {
                ayet: t(2),
                meal: t(3),
                dipnot: t(4),
                dipnot_parsed: t(5),
                mapping_data: t(6),
                tefsir_popup: t(7),
                overrides,
            },
        );
    }
    Ok(out)
}

fn overridden(v: &DbVerse, field: &str) -> bool {
    v.overrides.get(field).is_some_and(truthy)
}

fn seg_json(segments: &[Value]) -> String {
    py_dumps(&Value::Array(segments.to_vec()))
}

/// Eski mapping_data ile yeni baglantilari birlestirir (DIPNOT_BOS / DIPNOT_FARKLI). Hata -> None.
fn merge_mapping(existing_raw: &str, connections: &[Value], vid: &str, db_dipnot_empty: bool) -> Option<Value> {
    let mut existing: Value = serde_json::from_str(existing_raw).ok()?;
    let obj = existing.as_object_mut()?;
    let cur: Vec<Value> = match obj.get("connections") {
        None => Vec::new(),
        Some(Value::Array(a)) => a.clone(),
        Some(_) => return None,
    };
    if db_dipnot_empty {
        let mut targets: Vec<Value> = Vec::new();
        for c in &cur {
            targets.push(c.as_object()?.get("target_coordinate")?.clone());
        }
        for conn in connections {
            let t = &conn["target_coordinate"];
            if !targets.contains(t) {
                match obj.get_mut("connections") {
                    Some(Value::Array(a)) => a.push(conn.clone()),
                    _ => return None,
                }
            }
        }
        Some(existing)
    } else {
        let tefsir: Vec<Value> = cur.into_iter().filter(|c| !connections.contains(c)).collect();
        let mut all = connections.to_vec();
        all.extend(tefsir);
        Some(json!({"coordinate": vid, "connections": all}))
    }
}

pub struct Compared {
    pub diffs: Vec<Value>,
    pub fixes: Vec<Fix>,
    pub skipped: Vec<Value>,
}

pub fn compare_surah(c: &Connection, n: i64, site: &HashMap<i64, SiteVerse>) -> rusqlite::Result<Compared> {
    let db_verses = load_surah(c, n)?;
    let expected = tables::expected(n) as i64;
    let mut diffs: Vec<Value> = Vec::new();
    let mut fixes = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();

    if site.len() as i64 != expected {
        diffs.push(json!({
            "type": "AYET_SAYISI", "sure": n,
            "detail": format!("Site={}, Beklenen={}, DB={}", site.len(), expected, db_verses.len())
        }));
    }

    for ayet_no in 1..=expected {
        let vid = format!("{n}:{ayet_no}");
        let Some(dbv) = db_verses.get(&ayet_no) else {
            diffs.push(json!({"type": "DB_EKSIK", "id": vid, "detail": "Ayet DB'de yok"}));
            continue;
        };
        let Some(sv) = site.get(&ayet_no) else {
            diffs.push(json!({"type": "SITE_EKSIK", "id": vid, "detail": "Ayet sitede yok"}));
            continue;
        };
        let mut fix = Fix { id: vid.clone(), fields: Vec::new() };
        let mut has_fix = false;

        // ayet ve meal
        for (field, db_raw, site_raw, bos, farkli) in [
            ("ayet", &dbv.ayet, &sv.ayet, "AYET_BOS", "AYET_FARKLI"),
            ("meal", &dbv.meal, &sv.meal, "MEAL_BOS", "MEAL_FARKLI"),
        ] {
            let (d, s) = (normalize_text(db_raw), normalize_text(site_raw));
            let differs = (d.is_empty() && !s.is_empty()) || (!d.is_empty() && !s.is_empty() && !texts_match(&d, &s));
            if !differs {
                continue;
            }
            if overridden(dbv, field) {
                skipped.push(json!({"id": vid, "field": field, "type": "OVERRIDE", "db": head(&d, 60), "site": head(&s, 60)}));
            } else {
                let t = if d.is_empty() { bos } else { farkli };
                diffs.push(json!({"type": t, "id": vid, "field": field, "db": head(&d, 60), "site": head(&s, 60)}));
                fix.set(field, site_raw.clone());
                has_fix = true;
            }
        }

        // dipnot
        let db_dipnot = normalize_text(&dbv.dipnot);
        let site_dipnot = normalize_text(&sv.dipnot);
        let dip_diff = (db_dipnot.is_empty() && !site_dipnot.is_empty())
            || (!db_dipnot.is_empty() && !site_dipnot.is_empty() && !texts_match(&db_dipnot, &site_dipnot));
        if dip_diff && overridden(dbv, "dipnot") {
            skipped.push(json!({"id": vid, "field": "dipnot", "type": "OVERRIDE", "db": head(&db_dipnot, 60), "site": head(&site_dipnot, 60)}));
        } else if dip_diff {
            if db_dipnot.is_empty() && !site_dipnot.is_empty() {
                diffs.push(json!({"type": "DIPNOT_BOS", "id": vid, "field": "dipnot", "site": head(&site_dipnot, 60)}));
            } else {
                diffs.push(json!({"type": "DIPNOT_FARKLI", "id": vid, "field": "dipnot", "db": head(&db_dipnot, 60), "site": head(&site_dipnot, 60)}));
            }
            fix.set("dipnot", sv.dipnot.clone());
            let (segments, connections) = parse_rich_text(&sv.dipnot);
            if !segments.is_empty() {
                fix.set("dipnot_parsed", seg_json(&segments));
            }
            let mut mapping = json!({"coordinate": vid, "connections": connections});
            if !dbv.mapping_data.is_empty() {
                if let Some(m) = merge_mapping(&dbv.mapping_data, &connections, &vid, db_dipnot.is_empty()) {
                    mapping = m;
                }
            }
            fix.set("mapping_data", py_dumps(&mapping));
            has_fix = true;
        }

        // dipnot dolu ama dipnot_parsed bos -> yeniden ayristir
        if !py_strip(&dbv.dipnot).is_empty() || fix.get("dipnot").is_some_and(|s| !py_strip(s).is_empty()) {
            let src = py_strip(fix.get("dipnot").unwrap_or(&dbv.dipnot)).to_string();
            let parsed = py_strip(fix.get("dipnot_parsed").unwrap_or(&dbv.dipnot_parsed)).to_string();
            if !src.is_empty() && parsed.is_empty() {
                let (segments, _) = parse_rich_text(&src);
                if !segments.is_empty() {
                    fix.set("dipnot_parsed", seg_json(&segments));
                    has_fix = true;
                }
            }
        }

        // tefsir
        if sv.has_tefsir && py_strip(&dbv.tefsir_popup).is_empty() {
            if overridden(dbv, "tefsir_popup") {
                skipped.push(json!({"id": vid, "field": "tefsir_popup", "type": "OVERRIDE"}));
            } else {
                let dp = py_strip(fix.get("dipnot").unwrap_or(&dbv.dipnot)).to_string();
                if !dp.is_empty() {
                    let (segments, _) = parse_rich_text(&dp);
                    if !segments.is_empty() {
                        fix.set("tefsir_popup", seg_json(&segments));
                        diffs.push(json!({"type": "TEFSIR_BOS", "id": vid, "field": "tefsir_popup", "site": "Sitede tefsir mevcut"}));
                        has_fix = true;
                    }
                }
            }
        }

        if has_fix {
            fixes.push(fix);
        }
    }
    Ok(Compared { diffs, fixes, skipped })
}

/// Duzeltmeleri uygular (cagiran islem acar/commit eder). change_log yazilmaz.
pub fn apply_fixes(c: &Connection, fixes: &[Fix]) -> rusqlite::Result<usize> {
    let mut updated = 0;
    for fix in fixes {
        let mut sets = Vec::new();
        let mut params: Vec<&str> = Vec::new();
        for col in ["ayet", "meal", "dipnot", "dipnot_parsed", "mapping_data", "tefsir_popup"] {
            if let Some(v) = fix.get(col) {
                sets.push(format!("{col} = ?"));
                params.push(v);
            }
        }
        if sets.is_empty() {
            continue;
        }
        params.push(&fix.id);
        updated += c.execute(&format!("UPDATE verses SET {} WHERE id = ?", sets.join(", ")), rusqlite::params_from_iter(params))?;
    }
    Ok(updated)
}

/// scan yaniti icin: id + alan adlari.
pub fn fix_summary(f: &Fix) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), json!(f.id));
    m.insert("fields".into(), json!(f.fields.iter().map(|(k, _)| *k).collect::<Vec<_>>()));
    Value::Object(m)
}
