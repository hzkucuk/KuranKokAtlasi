//! Dosya tabanli uclar: notlar (E09-E11), veri setleri (E12-E18), eski dil dosyalari (E19-E21 dosya kolu).

use super::common::{blocking, need_session, s, server_error, tail, Body};
use crate::{
    http::{self, error, Json},
    util::{safe_join, safe_name, to_json_pretty},
    Shared,
};
use axum::{
    body::Body as RawBody,
    extract::State,
    http::{header, HeaderMap, HeaderValue, StatusCode, Uri},
    response::Response,
    routing::{get, post},
    Router,
};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const MAX_HISTORY_ENTRIES: usize = 50;

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/notes", get(get_notes).post(save_notes))
        .route("/api/note/{*id}", axum::routing::delete(delete_note))
        .route("/api/datasets", get(list_datasets))
        .route("/api/dataset/{*name}", get(get_dataset).post(save_dataset).delete(delete_dataset))
        .route("/api/dataset-rename", post(rename_dataset))
        .route("/api/dataset-duplicate", post(duplicate_dataset))
        .route("/api/download/{*name}", get(download))
        .route("/api/locales", get(list_locales))
        .route("/api/locale/{*name}", get(get_locale).post(super::db_write::save_locale))
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

fn write_json(p: &Path, v: &Value) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(p, to_json_pretty(v))
}

fn local_time(t: std::time::SystemTime, fmt: &str) -> String {
    chrono::DateTime::<chrono::Local>::from(t).format(fmt).to_string()
}

fn now_iso() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn round1(x: f64) -> f64 {
    format!("{x:.1}").parse().unwrap_or(x)
}

// ---------------------------------------------------------------- notlar

fn notes_path(st: &Shared, user: &str) -> Option<PathBuf> {
    safe_join(&st.paths.notes_dir(), &format!("{user}.json"), Some(".json"))
}

async fn get_notes(State(st): State<Shared>, h: HeaderMap) -> Response {
    let sess = match need_session(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let Some(p) = notes_path(&st, &sess.username) else {
        return http::bad_request("Gecersiz kullanici").finish(&h);
    };
    blocking(move || http::value(read_json(&p).unwrap_or_else(|| json!([])))).await.finish(&h)
}

async fn save_notes(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    let sess = match need_session(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let Some(data) = body.0 else {
        return http::bad_request("Geçersiz veri").finish(&h);
    };
    let Some(p) = notes_path(&st, &sess.username) else {
        return http::bad_request("Gecersiz kullanici").finish(&h);
    };
    blocking(move || match write_json(&p, &data) {
        Ok(()) => {
            tracing::info!(target: "crud", user = %sess.username, "Notlar kaydedildi");
            http::value(json!({"ok": true}))
        }
        Err(e) => server_error(e),
    })
    .await
    .finish(&h)
}

async fn delete_note(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let sess = match need_session(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let id = tail(&uri, "/api/note/");
    let Some(p) = notes_path(&st, &sess.username) else {
        return http::bad_request("Gecersiz kullanici").finish(&h);
    };
    blocking(move || {
        if !p.exists() {
            return http::value(json!({"ok": true}));
        }
        let data = match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string())) {
            Ok(v) => v,
            Err(e) => return server_error(e),
        };
        let kept: Vec<Value> = match data {
            Value::Array(a) => a.into_iter().filter(|n| n.get("id").and_then(Value::as_str) != Some(id.as_str())).collect(),
            _ => return server_error("not dosyasi liste degil"),
        };
        match write_json(&p, &Value::Array(kept)) {
            Ok(()) => http::value(json!({"ok": true})),
            Err(e) => server_error(e),
        }
    })
    .await
    .finish(&h)
}

// ---------------------------------------------------------------- veri setleri

async fn list_datasets(State(st): State<Shared>, h: HeaderMap) -> Response {
    if let Err(j) = need_session(&st, &h) {
        return j.finish(&h);
    }
    let dir = st.paths.datasets_dir();
    blocking(move || {
        let _ = std::fs::create_dir_all(&dir);
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .map(|rd| rd.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.ends_with(".json")).collect())
            .unwrap_or_default();
        names.sort();
        let mut out = Vec::new();
        for name in names {
            let p = dir.join(&name);
            let Some(Value::Object(data)) = read_json(&p) else { continue };
            let Ok(meta) = std::fs::metadata(&p) else { continue };
            let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            let secs = mtime.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
            out.push(json!({
                "name": name,
                "nodeCount": data.get("nodes").and_then(Value::as_array).map_or(0, Vec::len),
                "modified": secs,
                "date": local_time(mtime, "%d.%m.%Y %H:%M"),
                "modifiedBy": data.get("_meta").and_then(|m| m.get("modifiedBy")).and_then(Value::as_str).unwrap_or(""),
                "sizeKB": round1(meta.len() as f64 / 1024.0),
            }));
        }
        http::value(Value::Array(out))
    })
    .await
    .finish(&h)
}

async fn get_dataset(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    if let Err(j) = need_session(&st, &h) {
        return j.finish(&h);
    }
    let name = tail(&uri, "/api/dataset/");
    let Some(p) = safe_join(&st.paths.datasets_dir(), &name, Some(".json")) else {
        return http::bad_request("Gecersiz dosya adi").finish(&h);
    };
    blocking(move || {
        if !p.is_file() {
            return error(StatusCode::NOT_FOUND, "Bulunamadi");
        }
        match read_json(&p) {
            Some(v) => http::value(v),
            None => server_error("JSON okunamadi"),
        }
    })
    .await
    .finish(&h)
}

fn key_count(v: &Value) -> usize {
    v.as_object().map_or(0, Map::len)
}
fn node_count(v: &Value) -> usize {
    v.get("nodes").and_then(Value::as_array).map_or(0, Vec::len)
}

async fn save_dataset(State(st): State<Shared>, h: HeaderMap, uri: Uri, body: Body) -> Response {
    let sess = match super::common::need_editor(&st, &h, "Düzenleme yetkiniz yok") {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let name = tail(&uri, "/api/dataset/");
    let Some(data) = body.0 else {
        return http::bad_request("Geçersiz JSON").finish(&h);
    };
    let Value::Object(mut data) = data else {
        return http::bad_request("Geçersiz JSON").finish(&h);
    };
    let dir = st.paths.datasets_dir();
    let Some(p) = safe_join(&dir, &name, Some(".json")) else {
        return http::bad_request("Gecersiz dosya adi").finish(&h);
    };
    let st2 = st.clone();
    let user = sess.username.clone();
    let r = blocking(move || {
        let _ = std::fs::create_dir_all(&dir);
        if !data.get("_meta").is_some_and(Value::is_object) {
            data.insert("_meta".into(), json!({}));
        }
        // Eski dosyanin ozeti (anahtar sayisi _meta eklendikten sonraki yeni govdeyle kiyaslanir).
        let old = if p.exists() { read_json(&p).filter(Value::is_object).map(|o| (o, std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0))) } else { None };
        let new_val = Value::Object(data.clone());
        let ts = now_iso();
        let mut entry = Map::new();
        entry.insert("user".into(), json!(user));
        entry.insert("timestamp".into(), json!(ts));
        entry.insert("action".into(), json!(if old.is_some() { "update" } else { "create" }));
        if let Some((o, size)) = &old {
            entry.insert("before".into(), json!({"nodeCount": node_count(o), "keyCount": key_count(o), "sizeBytes": size}));
            entry.insert("after".into(), json!({"nodeCount": node_count(&new_val), "keyCount": key_count(&new_val)}));
        }
        let meta = data.get_mut("_meta").and_then(Value::as_object_mut).expect("_meta");
        if !meta.get("_history").is_some_and(Value::is_array) {
            meta.insert("_history".into(), json!([]));
        }
        let hist = meta.get_mut("_history").and_then(Value::as_array_mut).expect("_history");
        hist.insert(0, Value::Object(entry));
        hist.truncate(MAX_HISTORY_ENTRIES);
        meta.insert("modifiedBy".into(), json!(user));
        meta.insert("modifiedAt".into(), json!(ts));
        match write_json(&p, &Value::Object(data)) {
            Ok(()) => {
                tracing::info!(target: "crud", user = %user, name = %name, "Dataset kaydedildi");
                st2.ws.broadcast(json!({"type": "dataset_saved", "name": name, "username": user}));
                http::value(json!({"ok": true, "name": name}))
            }
            Err(e) => server_error(e),
        }
    })
    .await;
    r.finish(&h)
}

async fn delete_dataset(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let sess = match super::common::need_editor(&st, &h, "Silme yetkiniz yok") {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let name = tail(&uri, "/api/dataset/");
    let Some(p) = safe_join(&st.paths.datasets_dir(), &name, Some(".json")) else {
        return http::bad_request("Gecersiz dosya adi").finish(&h);
    };
    let st2 = st.clone();
    blocking(move || {
        if p.exists() {
            if let Err(e) = std::fs::remove_file(&p) {
                return server_error(e);
            }
        }
        tracing::info!(target: "crud", user = %sess.username, name = %name, "Dataset silindi");
        st2.ws.broadcast(json!({"type": "dataset_deleted", "name": name, "username": sess.username}));
        http::value(json!({"ok": true}))
    })
    .await
    .finish(&h)
}

/// E16/E17 ortak: oturum yok ya da viewer -> 403 "Yetkisiz".
fn copy_or_move(st: &Shared, h: &HeaderMap, body: &Body, src_key: &str) -> Result<(String, String, PathBuf, PathBuf, String), Json> {
    let sess = match st.auth.from_headers(h) {
        Some(s) if !s.is_viewer() => s,
        _ => return Err(http::forbidden()),
    };
    let Some(o) = body.object() else { return Err(http::bad_request("Geçersiz istek")) };
    let src = s(o, src_key).trim().to_string();
    let mut dst = s(o, "newName").trim().to_string();
    if src.is_empty() || dst.is_empty() {
        return Err(http::bad_request("İsim gerekli"));
    }
    if !dst.ends_with(".json") {
        dst.push_str(".json");
    }
    let dir = st.paths.datasets_dir();
    let (Some(sp), Some(dp)) = (safe_join(&dir, &src, Some(".json")), safe_join(&dir, &dst, Some(".json"))) else {
        return Err(http::bad_request("Gecersiz dosya adi"));
    };
    if !sp.is_file() {
        return Err(error(StatusCode::NOT_FOUND, "Kaynak bulunamadı"));
    }
    if dp.exists() {
        return Err(error(StatusCode::CONFLICT, "Bu isimde dosya zaten var"));
    }
    Ok((src, dst, sp, dp, sess.username))
}

async fn rename_dataset(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    let (old, new, sp, dp, user) = match copy_or_move(&st, &h, &body, "oldName") {
        Ok(v) => v,
        Err(j) => return j.finish(&h),
    };
    let st2 = st.clone();
    blocking(move || match std::fs::rename(&sp, &dp) {
        Ok(()) => {
            tracing::info!(target: "crud", user = %user, old = %old, new = %new, "Dataset yeniden adlandirildi");
            st2.ws.broadcast(json!({"type": "dataset_renamed", "oldName": old, "newName": new, "username": user}));
            http::value(json!({"ok": true, "name": new}))
        }
        Err(e) => server_error(e),
    })
    .await
    .finish(&h)
}

async fn duplicate_dataset(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    let (src, new, sp, dp, user) = match copy_or_move(&st, &h, &body, "sourceName") {
        Ok(v) => v,
        Err(j) => return j.finish(&h),
    };
    let st2 = st.clone();
    blocking(move || {
        let r = std::fs::copy(&sp, &dp).and_then(|_| {
            // shutil.copy2 gibi degistirme zamanini korur.
            let m = std::fs::metadata(&sp)?.modified()?;
            std::fs::File::options().write(true).open(&dp)?.set_modified(m)
        });
        match r {
            Ok(()) => {
                tracing::info!(target: "crud", user = %user, src = %src, new = %new, "Dataset kopyalandi");
                st2.ws.broadcast(json!({"type": "dataset_duplicated", "sourceName": src, "newName": new, "username": user}));
                http::value(json!({"ok": true, "name": new}))
            }
            Err(e) => server_error(e),
        }
    })
    .await
    .finish(&h)
}

async fn download(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let q = crate::util::query(uri.query());
    let sess = match q.get("token") {
        Some(t) => st.auth.lookup(t),
        None => st.auth.from_headers(&h),
    };
    if sess.is_none() {
        return http::unauthorized().finish(&h);
    }
    let name = tail(&uri, "/api/download/");
    let Some(p) = safe_join(&st.paths.datasets_dir(), &name, Some(".json")) else {
        return http::bad_request("Gecersiz dosya adi").finish(&h);
    };
    let bytes = match tokio::fs::read(&p).await {
        Ok(b) => b,
        Err(_) => return error(StatusCode::NOT_FOUND, "Bulunamadı").finish(&h),
    };
    let mut res = Response::new(RawBody::from(bytes));
    let hd = res.headers_mut();
    hd.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
    let ascii: String = name.chars().map(|c| if c.is_ascii() && c != '"' && c != '\\' { c } else { '_' }).collect();
    let enc = percent_encoding::utf8_percent_encode(&name, percent_encoding::NON_ALPHANUMERIC).to_string();
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{enc}")) {
        hd.insert(header::CONTENT_DISPOSITION, v);
    }
    res
}

// ---------------------------------------------------------------- eski dil dosyalari (Frontend/locales)

/// Kurulum klasoru yazilamadigi icin kullanici klasorunde (v1 yedegi de "locales"i buradan alir).
fn locales_dir(st: &Shared) -> PathBuf {
    st.paths.data_dir.join("locales")
}

async fn list_locales(State(st): State<Shared>, h: HeaderMap) -> Response {
    if let Err(j) = need_session(&st, &h) {
        return j.finish(&h);
    }
    let dir = locales_dir(&st);
    blocking(move || {
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .map(|rd| rd.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.ends_with(".json") && !n.starts_with("roots_")).collect())
            .unwrap_or_default();
        names.sort();
        let out: Vec<Value> = names
            .into_iter()
            .filter_map(|n| {
                let m = std::fs::metadata(dir.join(&n)).ok()?;
                let mt = m.modified().ok()?;
                Some(json!({"name": n, "sizeKB": round1(m.len() as f64 / 1024.0), "date": local_time(mt, "%d.%m.%Y %H:%M")}))
            })
            .collect();
        http::value(Value::Array(out))
    })
    .await
    .finish(&h)
}

async fn get_locale(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    if let Err(j) = need_session(&st, &h) {
        return j.finish(&h);
    }
    let name = tail(&uri, "/api/locale/");
    let Some(p) = safe_join(&locales_dir(&st), &name, Some(".json")) else {
        return http::bad_request("Gecersiz dosya adi").finish(&h);
    };
    blocking(move || match read_json(&p) {
        Some(v) => http::value(v),
        None if !p.exists() => error(StatusCode::NOT_FOUND, "Bulunamadi"),
        None => server_error("JSON okunamadi"),
    })
    .await
    .finish(&h)
}

/// E21 dosya kolu (roots_* disindaki adlar): Frontend/locales/<ad> yazilir.
pub fn save_locale_file(st: &Shared, name: &str, data: &Value) -> Json {
    let Some(clean) = safe_name(name, Some(".json")) else {
        return http::bad_request("Gecersiz dosya adi");
    };
    match write_json(&locales_dir(st).join(clean), data) {
        Ok(()) => http::value(json!({"ok": true, "name": name})),
        Err(e) => server_error(e),
    }
}
