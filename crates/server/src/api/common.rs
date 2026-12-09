//! Uclarin ortak parcalari: istek govdesi, oturum korumalari, DB isini ayri iplikte calistirma.

use crate::{auth::Session, db::Db, http, http::Json, Shared};
use axum::{
    extract::{FromRequest, Request},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde_json::Value;

const MAX_BODY: u64 = 64 * 1024 * 1024;

/// v1 `_read_body`: Content-Length yok/0/gecersiz ya da JSON bozuk -> None;
/// 64 MB ustu -> dogrudan 413.
pub struct Body(pub Option<Value>);

impl<S: Send + Sync> FromRequest<S> for Body {
    type Rejection = Response;

    async fn from_request(req: Request, _: &S) -> Result<Self, Self::Rejection> {
        let len = req
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<i64>().ok());
        let len = match len {
            Some(n) if n > 0 => n as u64,
            _ => return Ok(Body(None)),
        };
        if len > MAX_BODY {
            let mut r = http::error(StatusCode::PAYLOAD_TOO_LARGE, "İstek çok büyük").into_response();
            r.headers_mut().insert(header::CONNECTION, header::HeaderValue::from_static("close"));
            return Err(r);
        }
        let bytes = match axum::body::to_bytes(req.into_body(), MAX_BODY as usize).await {
            Ok(b) => b,
            Err(_) => return Ok(Body(None)),
        };
        Ok(Body(serde_json::from_slice(&bytes).ok()))
    }
}

impl Body {
    /// `if not body` sinamasini gecen bir nesne (v1'de nesne olmayan govde cokuyordu; burada None).
    pub fn object(&self) -> Option<&serde_json::Map<String, Value>> {
        match &self.0 {
            Some(Value::Object(o)) if !o.is_empty() => Some(o),
            _ => None,
        }
    }
}

/// Nesneden metin alani (`body.get(k, '')`); metin degilse bos.
pub fn s<'a>(o: &'a serde_json::Map<String, Value>, k: &str) -> &'a str {
    o.get(k).and_then(Value::as_str).unwrap_or("")
}

/// G401: oturum yoksa 401 "Yetkisiz".
pub fn need_session(st: &Shared, h: &HeaderMap) -> Result<Session, Json> {
    st.auth.from_headers(h).ok_or_else(http::unauthorized)
}

/// G403: oturum yok ya da admin degil -> 403 "Yetkisiz".
pub fn need_admin_g403(st: &Shared, h: &HeaderMap) -> Result<Session, Json> {
    match st.auth.from_headers(h) {
        Some(s) if s.is_admin() => Ok(s),
        _ => Err(http::forbidden()),
    }
}

/// Oturum yok -> 401 "Yetkisiz"; admin degil -> 403 `msg`.
pub fn need_admin(st: &Shared, h: &HeaderMap, msg: &str) -> Result<Session, Json> {
    let s = need_session(st, h)?;
    if !s.is_admin() {
        return Err(http::error(StatusCode::FORBIDDEN, msg));
    }
    Ok(s)
}

/// Oturum yok -> 401; viewer -> 403 `msg` (editor ve admin gecer).
pub fn need_editor(st: &Shared, h: &HeaderMap, msg: &str) -> Result<Session, Json> {
    let s = need_session(st, h)?;
    if s.is_viewer() {
        return Err(http::error(StatusCode::FORBIDDEN, msg));
    }
    Ok(s)
}

pub fn server_error(e: impl std::fmt::Display) -> Json {
    http::error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string())
}

/// Bloklayan DB isini ayri iplikte calistirir. DB acilamadiysa 503, hata -> 500.
pub async fn with_db<F>(st: &Shared, f: F) -> Json
where
    F: FnOnce(&Db) -> Result<Json, Json> + Send + 'static,
{
    if st.db.is_none() {
        return http::error(StatusCode::SERVICE_UNAVAILABLE, "SQLite modulu yuklu degil");
    }
    let st = st.clone();
    match tokio::task::spawn_blocking(move || f(st.db.as_ref().expect("db"))).await {
        Ok(Ok(j)) | Ok(Err(j)) => j,
        Err(e) => server_error(e),
    }
}

/// Bloklayan dosya/parola isi icin genel bicim.
pub async fn blocking<F>(f: F) -> Json
where
    F: FnOnce() -> Json + Send + 'static,
{
    tokio::task::spawn_blocking(f).await.unwrap_or_else(server_error)
}

/// Yolun `prefix`ten sonraki kismi, %xx cozulmus (v1 unquote).
pub fn tail(uri: &axum::http::Uri, prefix: &str) -> String {
    crate::util::unquote(uri.path().strip_prefix(prefix).unwrap_or(""))
}

pub type Reply = Result<Json, Json>;

pub fn done(r: Reply, h: &HeaderMap) -> Response {
    match r {
        Ok(j) | Err(j) => j.finish(h),
    }
}
