//! /api/db/* okuma uclari (API.md 2.7, E26-E39).

use super::common::{need_admin, need_session, server_error, tail, with_db, Reply};
use crate::{
    db::read::{self, ListQuery},
    http::{self, error, Json},
    util::{q_int, query},
    Shared,
};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode, Uri},
    response::Response,
    routing::get,
    Router,
};
use std::collections::HashMap;

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/db/data", get(data))
        .route("/api/db/roots-dict", get(roots_dict))
        .route("/api/db/locales", get(locales))
        .route("/api/db/locale/{*lang}", get(locale))
        .route("/api/db/root-translations/{*lang}", get(root_translations))
        .route("/api/db/integrity", get(integrity))
        .route("/api/db/audit", get(audit))
        .route("/api/db/stats", get(stats))
        .route("/api/db/changelog", get(changelog))
        .route("/api/db/verses", get(verses))
        .route("/api/db/roots-list", get(roots_list))
        .route("/api/db/translations", get(translations))
        .route("/api/db/root/{*root}", get(root))
}

fn ok(v: serde_json::Value) -> Json {
    http::value(v)
}

fn int_or_500(q: &HashMap<String, String>, key: &str, default: i64) -> Result<i64, Json> {
    q_int(q, key, default).map_err(server_error)
}

// ---- herkese acik (3B veri ve arayuz dili)

async fn data(State(st): State<Shared>, h: HeaderMap) -> Response {
    with_db(&st, |db| {
        let b = db.cached_json("data", read::full_data).map_err(server_error)?;
        Ok(Json::from_bytes(StatusCode::OK, b.as_ref().clone()))
    })
    .await
    .finish(&h)
}

async fn roots_dict(State(st): State<Shared>, h: HeaderMap) -> Response {
    with_db(&st, |db| {
        let b = db.cached_json("roots", read::full_roots).map_err(server_error)?;
        Ok(Json::from_bytes(StatusCode::OK, b.as_ref().clone()))
    })
    .await
    .finish(&h)
}

async fn locales(State(st): State<Shared>, h: HeaderMap) -> Response {
    with_db(&st, |db| db.with(read::list_ui_languages).map(ok).map_err(server_error)).await.finish(&h)
}

async fn locale(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let lang = tail(&uri, "/api/db/locale/");
    with_db(&st, move |db| match db.with(|c| read::ui_locale(c, &lang)).map_err(server_error)? {
        Some(v) => Ok(ok(v)),
        None => Err(error(StatusCode::NOT_FOUND, "Dil bulunamadi")),
    })
    .await
    .finish(&h)
}

async fn root_translations(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let lang = tail(&uri, "/api/db/root-translations/");
    if lang.is_empty() {
        return http::bad_request("Dil kodu gerekli").finish(&h);
    }
    with_db(&st, move |db| db.with(|c| read::root_translations(c, &lang)).map(ok).map_err(server_error))
        .await
        .finish(&h)
}

// ---- oturum gerekir

/// Koruma gecildiyse DB isini calistirir.
async fn guarded(st: &Shared, h: &HeaderMap, guard: Result<(), Json>, f: impl FnOnce(&crate::db::Db) -> Reply + Send + 'static) -> Response {
    match guard {
        Err(j) => j.finish(h),
        Ok(()) => with_db(st, f).await.finish(h),
    }
}

async fn integrity(State(st): State<Shared>, h: HeaderMap) -> Response {
    let g = need_admin(&st, &h, "Sadece admin butunluk kontrolu yapabilir").map(drop);
    guarded(&st, &h, g, |db| db.with(read::integrity).map(ok).map_err(server_error)).await
}

async fn audit(State(st): State<Shared>, h: HeaderMap) -> Response {
    let g = need_session(&st, &h).map(drop);
    guarded(&st, &h, g, |db| db.with(read::audit).map(ok).map_err(server_error)).await
}

async fn stats(State(st): State<Shared>, h: HeaderMap) -> Response {
    let g = need_session(&st, &h).map(drop);
    guarded(&st, &h, g, |db| db.with(read::stats).map(ok).map_err(server_error)).await
}

async fn changelog(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let g = need_admin(&st, &h, "Sadece admin degisiklik gecmisini gorebilir").map(drop);
    let q = query(uri.query());
    guarded(&st, &h, g, move |db| {
        let page = int_or_500(&q, "page", 1)?;
        let limit = int_or_500(&q, "limit", 50)?;
        let search = q.get("search").cloned().unwrap_or_default();
        let table = q.get("table").cloned();
        db.with(|c| read::change_log(c, table.as_deref(), limit, page, &search)).map(ok).map_err(server_error)
    })
    .await
}

fn list_query(q: &HashMap<String, String>) -> Result<(i64, i64), Json> {
    Ok((int_or_500(q, "page", 1)?, int_or_500(q, "limit", 50)?))
}

async fn verses(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let g = need_session(&st, &h).map(drop);
    let q = query(uri.query());
    guarded(&st, &h, g, move |db| {
        let (page, limit) = list_query(&q)?;
        let lq = ListQuery {
            page,
            limit,
            search: q.get("search").map(String::as_str).unwrap_or(""),
            sort_by: q.get("sort_by").map(String::as_str).unwrap_or("id"),
            sort_dir: q.get("sort_dir").map(String::as_str).unwrap_or("asc"),
        };
        db.with(|c| read::list_verses(c, &lq)).map(ok).map_err(server_error)
    })
    .await
}

async fn roots_list(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let g = need_session(&st, &h).map(drop);
    let q = query(uri.query());
    guarded(&st, &h, g, move |db| {
        let (page, limit) = list_query(&q)?;
        let lq = ListQuery {
            page,
            limit,
            search: q.get("search").map(String::as_str).unwrap_or(""),
            sort_by: q.get("sort_by").map(String::as_str).unwrap_or("root"),
            sort_dir: q.get("sort_dir").map(String::as_str).unwrap_or("asc"),
        };
        db.with(|c| read::list_roots(c, &lq)).map(ok).map_err(server_error)
    })
    .await
}

async fn translations(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let g = need_session(&st, &h).map(drop);
    let q = query(uri.query());
    guarded(&st, &h, g, move |db| {
        let (page, limit) = list_query(&q)?;
        let search = q.get("search").cloned().unwrap_or_default();
        let lang = q.get("lang").cloned();
        db.with(|c| read::list_translations(c, lang.as_deref(), page, limit, &search)).map(ok).map_err(server_error)
    })
    .await
}

async fn root(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let g = need_session(&st, &h).map(drop);
    let key = tail(&uri, "/api/db/root/");
    guarded(&st, &h, g, move |db| match db.with(|c| read::root_detail(c, &key)).map_err(server_error)? {
        Some(v) => Ok(ok(v)),
        None => Err(error(StatusCode::NOT_FOUND, "Kok bulunamadi")),
    })
    .await
}
