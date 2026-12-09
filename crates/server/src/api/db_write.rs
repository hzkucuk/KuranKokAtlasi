//! DB yazma uclari (API.md E21 roots_*, E22, E30, E40-E47).

use super::common::{need_admin, need_admin_g403, need_editor, s, server_error, tail, with_db, Body, Reply};
use crate::{
    auth::truthy,
    db::{
        read,
        write::{self, WriteError},
        Db,
    },
    http::{self, error, Json},
    util::safe_name,
    Shared,
};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode, Uri},
    response::Response,
    routing::{get, post, put},
    Router,
};
use rusqlite::Connection;
use serde_json::{json, Map, Value};

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/roots", post(save_roots))
        .route("/api/db/export", get(export))
        .route("/api/db/root", post(add_root))
        .route("/api/db/root/{*root}", put(update_root).delete(delete_root))
        .route("/api/db/verse/{*rest}", put(update_verse))
        .route("/api/db/locale/{*lang}", put(save_ui_locale))
        .route("/api/db/overrides", get(list_overrides))
        .route("/api/db/override", post(set_override))
}

/// Islem icinde calistirir; DB hatasi geri alir, dogrulama hatalari (400/409) yazmadan doner.
fn wtx<R>(db: &Db, f: impl FnOnce(&Connection) -> Result<R, WriteError>) -> Result<R, WriteError> {
    let mut other = None;
    let r = db.tx(|c| match f(c) {
        Ok(v) => Ok(Some(v)),
        Err(WriteError::Db(e)) => Err(e),
        Err(e) => {
            other = Some(e);
            Ok(None)
        }
    });
    match (r, other) {
        (Ok(Some(v)), _) => Ok(v),
        (Err(e), _) => Err(WriteError::Db(e)),
        (Ok(None), Some(e)) => Err(e),
        (Ok(None), None) => Err(WriteError::Invalid("beklenmeyen durum".into())),
    }
}

fn werr(e: WriteError) -> Json {
    match e {
        WriteError::Invalid(m) => http::bad_request(&m),
        WriteError::Conflict(m) => error(StatusCode::CONFLICT, &m),
        other => server_error(other),
    }
}

async fn run(st: &Shared, h: &HeaderMap, f: impl FnOnce(&Db) -> Reply + Send + 'static) -> Response {
    with_db(st, f).await.finish(h)
}

fn opt<'a>(o: &'a Map<String, Value>, k: &str) -> Option<&'a str> {
    o.get(k).and_then(Value::as_str)
}

// ---- E21 POST /api/locale/{name}

pub async fn save_locale(State(st): State<Shared>, h: HeaderMap, uri: Uri, body: Body) -> Response {
    let sess = match need_editor(&st, &h, "Duzenleme yetkiniz yok") {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let name = tail(&uri, "/api/locale/");
    if safe_name(&name, Some(".json")).is_none() {
        return http::bad_request("Gecersiz dosya adi").finish(&h);
    }
    let Some(data) = body.0 else {
        return http::bad_request("Gecersiz JSON").finish(&h);
    };
    if name.starts_with("roots_") && name.ends_with(".json") {
        let lang = name.replace("roots_", "").replace(".json", "");
        let Value::Object(map) = data else {
            return http::bad_request("Gecersiz JSON").finish(&h);
        };
        return run(&st, &h, move |db| {
            let (added, updated) = db.tx(|c| write::save_root_translations(c, &lang, &map, &sess.username)).map_err(server_error)?;
            tracing::info!(target: "crud", user = %sess.username, lang = %lang, added, updated, "Kok cevirileri kaydedildi");
            Ok(http::value(json!({"ok": true, "name": name, "added": added, "updated": updated})))
        })
        .await;
    }
    let st2 = st.clone();
    super::common::blocking(move || super::files::save_locale_file(&st2, &name, &data)).await.finish(&h)
}

// ---- E22 POST /api/roots

async fn save_roots(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    let sess = match need_admin(&st, &h, "Kok sozlugu sadece admin tarafindan duzenlenebilir") {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    // v1 bos nesneyi de kabul edip butun kokleri silerdi; bos govde reddedilir.
    let Some(map) = body.object().cloned() else {
        return http::bad_request("Gecersiz JSON").finish(&h);
    };
    run(&st, &h, move |db| {
        let (a, u, r) = db.tx(|c| write::save_roots_bulk(c, &map, &sess.username)).map_err(server_error)?;
        tracing::info!(target: "crud", user = %sess.username, added = a, updated = u, removed = r, "Kok sozlugu kaydedildi");
        Ok(http::value(json!({"ok": true, "added": a, "updated": u, "removed": r})))
    })
    .await
}

// ---- E30 GET /api/db/export

async fn export(State(st): State<Shared>, h: HeaderMap) -> Response {
    let sess = match need_admin(&st, &h, "Sadece admin JSON export yapabilir") {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    // Kurulum klasoru (Program Files) yazilamaz; disa aktarim kullanici klasorune gider.
    let web_root = st.paths.data_dir.join("export");
    run(&st, &h, move |db| {
        let mut out = None;
        db.with(|c| {
            out = Some(write::export_all(c, &web_root));
            Ok(())
        })
        .map_err(server_error)?;
        let exported = out.expect("export").map_err(werr)?;
        tracing::info!(target: "system", user = %sess.username, "JSON export yapildi");
        Ok(http::value(json!({"ok": true, "exported": exported})))
    })
    .await
}

// ---- E40 POST /api/db/root

async fn add_root(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    let sess = match need_admin(&st, &h, "Sadece admin kok ekleyebilir") {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let Some(o) = body.object().filter(|o| o.contains_key("root")).cloned() else {
        return http::bad_request("root alani gerekli").finish(&h);
    };
    run(&st, &h, move |db| {
        let root = s(&o, "root").to_string();
        wtx(db, |c| write::add_root(c, &root, s(&o, "meaning_tr"), s(&o, "meaning_ar"), s(&o, "pronunciation"), &sess.username))
            .map_err(werr)?;
        tracing::info!(target: "crud", user = %sess.username, root = %root, "Kok eklendi");
        Ok(Json::ok(&json!({"ok": true, "root": root})).with_status(StatusCode::CREATED))
    })
    .await
}

// ---- E43 PUT /api/db/root/{root}, E44 DELETE

async fn update_root(State(st): State<Shared>, h: HeaderMap, uri: Uri, body: Body) -> Response {
    let sess = match need_admin(&st, &h, "Sadece admin kok duzenleyebilir") {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let key = tail(&uri, "/api/db/root/");
    let Some(o) = body.object().cloned() else {
        return http::bad_request("Gecersiz istek").finish(&h);
    };
    run(&st, &h, move |db| {
        let ok = db
            .tx(|c| write::update_root(c, &key, opt(&o, "meaning_tr"), opt(&o, "meaning_ar"), opt(&o, "pronunciation"), &sess.username))
            .map_err(server_error)?;
        if !ok {
            return Err(error(StatusCode::NOT_FOUND, "Kok bulunamadi veya degisiklik yok"));
        }
        Ok(http::value(json!({"ok": true, "root": key})))
    })
    .await
}

async fn delete_root(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let sess = match need_admin(&st, &h, "Sadece admin kok silebilir") {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let key = tail(&uri, "/api/db/root/");
    run(&st, &h, move |db| {
        wtx(db, |c| write::delete_root(c, &key, &sess.username)).map_err(werr)?;
        tracing::info!(target: "crud", user = %sess.username, root = %key, "Kok silindi");
        Ok(http::value(json!({"ok": true, "root": key})))
    })
    .await
}

// ---- E41 PUT /api/db/verse/{id}, E42 PUT /api/db/verse/{id}/roots

async fn update_verse(State(st): State<Shared>, h: HeaderMap, uri: Uri, body: Body) -> Response {
    let rest = tail(&uri, "/api/db/verse/");
    if let Some(id) = rest.strip_suffix("/roots") {
        let id = id.to_string();
        let sess = match need_admin(&st, &h, "Sadece admin ayet koklerini duzenleyebilir") {
            Ok(s) => s,
            Err(j) => return j.finish(&h),
        };
        let roots: Option<Vec<String>> = body
            .object()
            .and_then(|o| o.get("roots"))
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect());
        let Some(roots) = roots else {
            return http::bad_request("roots alani gerekli").finish(&h);
        };
        return run(&st, &h, move |db| {
            wtx(db, |c| write::update_verse_roots(c, &id, &roots, &sess.username)).map_err(werr)?;
            tracing::info!(target: "crud", user = %sess.username, verse = %id, "Ayet kokleri guncellendi");
            Ok(http::value(json!({"ok": true, "verse_id": id})))
        })
        .await;
    }
    let sess = match need_editor(&st, &h, "Viewer rolunde duzenleme yapilamaz") {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let Some(o) = body.object().cloned() else {
        return http::bad_request("Gecersiz istek").finish(&h);
    };
    let id = rest;
    run(&st, &h, move |db| {
        let ok = db
            .tx(|c| write::update_verse(c, &id, opt(&o, "meal"), opt(&o, "dipnot"), opt(&o, "tefsir_popup"), &sess.username))
            .map_err(server_error)?;
        if !ok {
            return Err(error(StatusCode::NOT_FOUND, "Ayet bulunamadi veya degisiklik yok"));
        }
        tracing::info!(target: "crud", user = %sess.username, verse = %id, "Ayet guncellendi");
        Ok(http::value(json!({"ok": true, "verse_id": id})))
    })
    .await
}

// ---- E45 PUT /api/db/locale/{lang}

async fn save_ui_locale(State(st): State<Shared>, h: HeaderMap, uri: Uri, body: Body) -> Response {
    let sess = match need_admin(&st, &h, "Sadece admin duzenleyebilir") {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let lang = tail(&uri, "/api/db/locale/");
    let Some(map) = body.object().cloned() else {
        return http::bad_request("Gecersiz JSON").finish(&h);
    };
    run(&st, &h, move |db| {
        let n = db.tx(|c| write::save_ui_locale(c, &lang, &map, &sess.username)).map_err(server_error)?;
        tracing::info!(target: "crud", user = %sess.username, lang = %lang, count = n, "Arayuz dili kaydedildi");
        Ok(http::value(json!({"ok": true, "lang": lang, "count": n})))
    })
    .await
}

// ---- E46/E47 yerel koruma isaretleri (v1'de calismiyordu; amaclanan davranis, API.md 5.3)

async fn list_overrides(State(st): State<Shared>, h: HeaderMap) -> Response {
    if let Err(j) = need_admin_g403(&st, &h) {
        return j.finish(&h);
    }
    run(&st, &h, |db| {
        let v = db.with(read::all_overrides).map_err(server_error)?;
        let total = v.as_array().map_or(0, Vec::len);
        Ok(http::value(json!({"ok": true, "overrides": v, "total": total})))
    })
    .await
}

async fn set_override(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    let sess = match need_admin_g403(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let Some(o) = body.object().cloned() else {
        return http::bad_request("Gecersiz istek").finish(&h);
    };
    let id = s(&o, "verse_id").to_string();
    let field = s(&o, "field").to_string();
    if id.is_empty() || field.is_empty() {
        return http::bad_request("verse_id ve field gerekli").finish(&h);
    }
    if !["ayet", "meal", "dipnot", "tefsir_popup"].contains(&field.as_str()) {
        return http::bad_request(&format!("Gecersiz alan: {field}")).finish(&h);
    }
    let action = o.get("action").cloned().filter(truthy).unwrap_or_else(|| json!("set"));
    let clear = action.as_str() == Some("clear");
    run(&st, &h, move |db| {
        let found = db
            .tx(|c| if clear { write::clear_local_override(c, &id, &field, &sess.username) } else { write::set_local_override(c, &id, &field, &sess.username) })
            .map_err(server_error)?;
        if !found {
            return Err(error(StatusCode::NOT_FOUND, "Ayet bulunamadi"));
        }
        Ok(http::value(json!({"ok": true, "verse_id": id, "field": field, "action": action})))
    })
    .await
}
