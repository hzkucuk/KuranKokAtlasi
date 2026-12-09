//! Senkron uclari (API.md E48-E56): durum, yedek, tarama, duzeltme, bildirim, yapay zeka anahtari.

use super::common::{need_admin_g403, s, server_error, with_db, Body, Reply};
use crate::{
    db::read,
    http::{self, error, Json},
    sync::{self, ai, compare, tables},
    Shared,
};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{get, post},
    Router,
};
use chrono::{DateTime, Local, Timelike};
use serde_json::{json, Map, Value};
use std::path::Path;

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/sync/status", get(status))
        .route("/api/sync/backups", get(backups))
        .route("/api/sync/backup", post(backup))
        .route("/api/sync/scan", post(scan))
        .route("/api/sync/fix", post(fix))
        .route("/api/sync/notify", post(notify))
        .route("/api/sync/ai-key", post(set_ai_key))
        .route("/api/sync/ai-key-test", post(ai_key_test))
        .route("/api/sync/parser-status", get(parser_status))
}

/// Python `datetime.isoformat()` (yerel saat; mikrosaniye 0 ise yazilmaz).
fn iso(dt: DateTime<Local>) -> String {
    let us = dt.nanosecond() / 1000 % 1_000_000;
    let base = dt.format("%Y-%m-%dT%H:%M:%S").to_string();
    if us == 0 { base } else { format!("{base}.{us:06}") }
}

fn iso_now() -> String {
    iso(Local::now())
}

/// `*.db` yedekleri, ada gore azalan.
fn list_backups(dir: &Path) -> Vec<Value> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = rd.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.ends_with(".db")).collect();
    names.sort_by(|a, b| b.cmp(a));
    names
        .into_iter()
        .filter_map(|n| {
            let md = std::fs::metadata(dir.join(&n)).ok()?;
            let date = md.modified().ok().map(|t| iso(DateTime::<Local>::from(t))).unwrap_or_default();
            Some(json!({"name": n, "size": md.len(), "date": date}))
        })
        .collect()
}

// ---- E48
async fn status(State(st): State<Shared>, h: HeaderMap) -> Response {
    if let Err(j) = need_admin_g403(&st, &h) {
        return j.finish(&h);
    }
    let db_path = st.paths.db_path();
    let dir = st.paths.backups_dir();
    with_db(&st, move |db| {
        let size = std::fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
        let mut list = list_backups(&dir);
        list.truncate(10);
        let stats = db.with(read::stats).map_err(server_error)?;
        Ok(http::value(json!({
            "db_path": db_path.to_string_lossy(), "db_size": size, "backups": list,
            "stats": stats, "has_sync": true, "surah_count": 114
        })))
    })
    .await
    .finish(&h)
}

// ---- E49
async fn backups(State(st): State<Shared>, h: HeaderMap) -> Response {
    if let Err(j) = need_admin_g403(&st, &h) {
        return j.finish(&h);
    }
    let dir = st.paths.backups_dir();
    super::common::blocking(move || http::value(json!({"backups": list_backups(&dir)}))).await.finish(&h)
}

// ---- E50
async fn backup(State(st): State<Shared>, h: HeaderMap) -> Response {
    let sess = match need_admin_g403(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    if st.db.is_none() {
        return server_error("Veritabani modulu yuklu degil").finish(&h);
    }
    let dir = st.paths.backups_dir();
    super::common::blocking({
        let st = st.clone();
        move || {
            let name = format!("quran_backup_{}.db", Local::now().format("%Y%m%d_%H%M%S"));
            let path = dir.join(&name);
            let res = std::fs::create_dir_all(&dir)
                .map_err(|e| e.to_string())
                .and_then(|_| st.db.as_ref().expect("db").backup_to(&path).map_err(|e| e.to_string()))
                .and_then(|_| std::fs::metadata(&path).map(|m| m.len()).map_err(|e| e.to_string()));
            match res {
                Ok(size) => {
                    tracing::info!(user = %sess.username, backup = %name, size, "DB yedegi olusturuldu");
                    http::value(json!({"ok": true, "backup": name, "size": size, "date": iso_now()}))
                }
                Err(e) => {
                    tracing::error!(error = %e, "DB yedek hatasi");
                    server_error(e)
                }
            }
        }
    })
    .await
    .finish(&h)
}

// ---- E51 / E52 ortak
/// `int(body.get('sure_no', 0))`; hata iletisi Python'unkiyle ayni.
fn sure_no_of(o: &Map<String, Value>) -> Result<i64, String> {
    match o.get("sure_no") {
        None => Ok(0),
        Some(Value::Number(n)) => Ok(n.as_i64().unwrap_or_else(|| n.as_f64().map(|f| f as i64).unwrap_or(0))),
        Some(Value::Bool(b)) => Ok(i64::from(*b)),
        Some(Value::String(s)) => crate::util::py_int(s),
        Some(v) => {
            let t = match v {
                Value::Null => "NoneType",
                Value::Array(_) => "list",
                _ => "dict",
            };
            Err(format!("int() argument must be a string, a bytes-like object or a real number, not '{t}'"))
        }
    }
}

/// Ortak dogrulama: govde, sure_no (1..114).
fn read_sure(body: &Body) -> Result<i64, Json> {
    let Some(o) = body.object() else { return Err(http::bad_request("sure_no gerekli")) };
    let n = sure_no_of(o).map_err(server_error)?;
    if !(1..=114).contains(&n) {
        return Err(http::bad_request("Gecersiz sure numarasi"));
    }
    Ok(n)
}

fn page_error(n: i64, msg: &str) -> Json {
    http::value(json!({
        "sure_no": n, "slug": tables::slug(n).unwrap_or("?"), "expected": tables::expected(n),
        "status": "error", "error": msg, "diffs": [], "fixes": []
    }))
}

// ---- E51
async fn scan(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    if let Err(j) = need_admin_g403(&st, &h) {
        return j.finish(&h);
    }
    let n = match read_sure(&body) {
        Ok(n) => n,
        Err(j) => return j.finish(&h),
    };
    let Some(page) = sync::fetch_surah_page(n).await else { return page_error(n, "Sayfa alinamadi").finish(&h) };
    let (site, method) = sync::parse_surah_page(&page, n).await;
    let Some(site) = site else { return page_error(n, "HTML parse hatasi").finish(&h) };
    let site_count = site.len();
    with_db(&st, move |db| {
        let c = db.with(|c| compare::compare_surah(c, n, &site)).map_err(|e| {
            tracing::error!(error = %e, "Sync scan hatasi");
            server_error(e)
        })?;
        let mut counts = Map::new();
        for d in &c.diffs {
            let t = d.get("type").and_then(Value::as_str).unwrap_or("DIGER");
            let cur = counts.get(t).and_then(Value::as_i64).unwrap_or(0);
            counts.insert(t.to_string(), json!(cur + 1));
        }
        Ok(http::value(json!({
            "sure_no": n, "slug": tables::slug(n).unwrap_or("?"), "expected": tables::expected(n),
            "site_count": site_count, "status": "ok",
            "diff_count": c.diffs.len(), "fix_count": c.fixes.len(), "skipped_count": c.skipped.len(),
            "type_counts": counts, "parse_method": method,
            "diffs": c.diffs.iter().take(50).collect::<Vec<_>>(),
            "fixes": c.fixes.iter().map(compare::fix_summary).collect::<Vec<_>>(),
            "skipped": c.skipped.iter().take(20).collect::<Vec<_>>(),
        })))
    })
    .await
    .finish(&h)
}

// ---- E52
async fn fix(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    let sess = match need_admin_g403(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let n = match read_sure(&body) {
        Ok(n) => n,
        Err(j) => return j.finish(&h),
    };
    let Some(page) = sync::fetch_surah_page(n).await else {
        return error(StatusCode::BAD_GATEWAY, &format!("Sure {n} sayfasi alinamadi")).finish(&h);
    };
    let (site, _) = sync::parse_surah_page(&page, n).await;
    let Some(site) = site else {
        return error(StatusCode::BAD_GATEWAY, &format!("Sure {n} parse hatasi")).finish(&h);
    };
    with_db(&st, move |db| -> Reply {
        let c = db.with(|c| compare::compare_surah(c, n, &site)).map_err(|e| {
            tracing::error!(error = %e, "Sync fix hatasi");
            server_error(e)
        })?;
        if c.fixes.is_empty() {
            return Ok(http::value(json!({
                "ok": true, "sure_no": n, "updated": 0, "skipped_count": c.skipped.len(),
                "message": "Duzeltilecek fark yok"
            })));
        }
        let updated = db.tx(|c2| compare::apply_fixes(c2, &c.fixes)).map_err(|e| {
            tracing::error!(error = %e, "Sync fix hatasi");
            server_error(e)
        })?;
        db.invalidate();
        let slug = tables::slug(n).unwrap_or("?");
        tracing::info!(user = %sess.username, sure_no = n, slug, updated, diffs = c.diffs.len(), skipped = c.skipped.len(), "Sync fix uygulandi");
        Ok(http::value(json!({
            "ok": true, "sure_no": n, "slug": slug, "updated": updated,
            "diff_count": c.diffs.len(), "skipped_count": c.skipped.len()
        })))
    })
    .await
    .finish(&h)
}

// ---- E53
async fn notify(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    let sess = match need_admin_g403(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let o = body.object();
    let get = |k: &str, d: Value| o.and_then(|o| o.get(k)).cloned().unwrap_or(d);
    let message = get("message", json!("Veritabani guncellendi"));
    let total = get("total_fixes", json!(0));
    st.ws.broadcast(json!({
        "type": "db_sync", "username": sess.username, "message": message,
        "total_fixes": total, "timestamp": iso_now()
    }));
    tracing::info!(user = %sess.username, total_fixes = %total, "Sync bildirimi gonderildi");
    http::value(json!({"ok": true, "notified": st.ws.online_users().len()})).finish(&h)
}

// ---- E54
async fn set_ai_key(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    let sess = match need_admin_g403(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let Some(o) = body.object().filter(|o| !s(o, "api_key").is_empty()) else {
        return http::bad_request("api_key gerekli").finish(&h);
    };
    ai::set_key(s(o, "api_key"), o.get("model").and_then(Value::as_str));
    tracing::info!(user = %sess.username, "Sync AI key ayarlandi");
    http::value(json!({"ok": true})).finish(&h)
}

// ---- E55
async fn ai_key_test(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    if let Err(j) = need_admin_g403(&st, &h) {
        return j.finish(&h);
    }
    let Some(o) = body.object().filter(|o| !s(o, "api_key").is_empty()) else {
        return http::bad_request("api_key gerekli").finish(&h);
    };
    let (ok, msg) = ai::AiParser::new(s(o, "api_key"), None).test_key().await;
    // v1 demet donerdi ([ok, ileti]); arayuzun bekledigi bicim: {ok, error}.
    http::value(json!({"ok": ok, "error": if ok { String::new() } else { msg }})).finish(&h)
}

// ---- E56
async fn parser_status(State(st): State<Shared>, h: HeaderMap) -> Response {
    if let Err(j) = need_admin_g403(&st, &h) {
        return j.finish(&h);
    }
    http::value(json!({"exists": false, "mode": "extract-only", "ai_available": true})).finish(&h)
}
