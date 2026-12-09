//! JSON yanitlari v1 ile ayni bicimde: sikistirilmis JSON (ensure_ascii=False),
//! 32 KB ustunde istemci kabul ediyorsa gzip, Content-Length.

use axum::{
    body::Body,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use flate2::{write::GzEncoder, Compression};
use serde::Serialize;
use serde_json::{json, Value};
use std::io::Write;

const GZIP_MIN: usize = 32 * 1024;

/// Hazirlanmis bir JSON yaniti. Istek basliklari olmadan uretilir; gzip karari
/// `finish` icinde verilir (axum katmani yerine burada, v1'in esigiyle ayni).
pub struct Json {
    pub status: StatusCode,
    pub body: Vec<u8>,
}

impl Json {
    pub fn new<T: Serialize>(status: StatusCode, data: &T) -> Self {
        let body = serde_json::to_vec(data).unwrap_or_else(|_| b"{}".to_vec());
        Self { status, body }
    }
    pub fn ok<T: Serialize>(data: &T) -> Self {
        Self::new(StatusCode::OK, data)
    }
    pub fn with_status(mut self, status: StatusCode) -> Self {
        self.status = status;
        self
    }
    pub fn from_bytes(status: StatusCode, body: Vec<u8>) -> Self {
        Self { status, body }
    }

    pub fn finish(self, req_headers: &HeaderMap) -> Response {
        let wants_gzip = req_headers
            .get(header::ACCEPT_ENCODING)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_ascii_lowercase().contains("gzip"))
            .unwrap_or(false);
        let (body, gz) = if self.body.len() > GZIP_MIN && wants_gzip {
            let mut enc = GzEncoder::new(Vec::with_capacity(self.body.len() / 4), Compression::new(5));
            let _ = enc.write_all(&self.body);
            match enc.finish() {
                Ok(b) => (b, true),
                Err(_) => (self.body, false),
            }
        } else {
            (self.body, false)
        };
        let mut res = Response::new(Body::from(body));
        *res.status_mut() = self.status;
        let h = res.headers_mut();
        h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json; charset=utf-8"));
        if gz {
            h.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
            h.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
        }
        res
    }
}

/// Basliksiz kisa yol: gzip gerekmeyecek kucuk yanitlar icin.
impl IntoResponse for Json {
    fn into_response(self) -> Response {
        self.finish(&HeaderMap::new())
    }
}

pub fn error(status: StatusCode, msg: &str) -> Json {
    Json::new(status, &json!({ "error": msg }))
}

pub fn unauthorized() -> Json {
    error(StatusCode::UNAUTHORIZED, "Yetkisiz")
}

pub fn forbidden() -> Json {
    error(StatusCode::FORBIDDEN, "Yetkisiz")
}

pub fn bad_request(msg: &str) -> Json {
    error(StatusCode::BAD_REQUEST, msg)
}

pub fn value(v: Value) -> Json {
    Json::ok(&v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    #[tokio::test]
    async fn small_is_plain_large_is_gzip() {
        let mut h = HeaderMap::new();
        h.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("gzip, deflate"));
        let small = Json::ok(&json!({"a": "ş"})).finish(&h);
        assert!(small.headers().get(header::CONTENT_ENCODING).is_none());
        let bytes = small.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(&bytes[..], "{\"a\":\"ş\"}".as_bytes());

        let big: Vec<u32> = (0..20_000).collect();
        let res = Json::ok(&big).finish(&h);
        assert_eq!(res.headers()[header::CONTENT_ENCODING], "gzip");
    }
}
