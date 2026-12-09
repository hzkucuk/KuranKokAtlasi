//! Kur'an-ı Kerim Kök Atlası sunucusu: statik arayuz, /api/* ve /ws.
//!
//! v1 (Python) API'si birebir korunur; arayuz degismeden calisir.
//! Ayrintili uc listesi: docs/v2/API.md.

pub mod api;
pub mod auth;
pub mod config;
pub mod db;
pub mod hosts;
pub mod http;
pub mod logging;
pub mod paths;
pub mod state;
pub mod sync;
pub mod util;
pub mod ws;

use axum::{
    body::Body,
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    Router,
};
use std::net::SocketAddr;
use tokio::net::TcpListener;
use tower_http::services::ServeDir;

pub use state::{AppState, Shared};

/// Arama: istenen porttan baslayip (auto_port acikken) 20 port dener.
/// Windows'ta SO_REUSEADDR kullanilmaz (baska surecin portunu paylasmamak icin);
/// tokio'nun TcpListener::bind'i zaten bunu ayarlamaz.
pub async fn bind(state: &Shared) -> std::io::Result<TcpListener> {
    let host = state.cfg.host.clone();
    let first = state.cfg.port;
    let tries = if state.cfg.auto_port { 20 } else { 1 };
    let mut last_err = None;
    for off in 0..tries {
        let port = first.saturating_add(off);
        match TcpListener::bind((host.as_str(), port)).await {
            Ok(l) => {
                let actual = l.local_addr()?.port();
                state.set_port(actual);
                return Ok(l);
            }
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| std::io::Error::other("port bulunamadi")))
}

pub fn router(state: Shared) -> Router {
    let static_files = ServeDir::new(&state.paths.web_root).append_index_html_on_directories(true);
    Router::new()
        .merge(api::routes())
        .merge(ws::routes())
        .fallback_service(static_files)
        .layer(middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state)
}

pub async fn serve(listener: TcpListener, state: Shared) -> std::io::Result<()> {
    let app = router(state);
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await
}

/// Her istek: Host izin listesi (421), OPTIONS (204), bilinmeyen yazma yollari (404),
/// ortak basliklar (no-store, nosniff).
async fn guard(State(state): State<Shared>, ConnectInfo(_peer): ConnectInfo<SocketAddr>, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let mut res = if !state.hosts.host_allowed(&host) {
        tracing::warn!(host = %host, "Gecersiz Host basligi reddedildi");
        (StatusCode::MISDIRECTED_REQUEST, "Misdirected Request").into_response()
    } else if req.method() == Method::OPTIONS {
        let mut r = Response::new(Body::empty());
        *r.status_mut() = StatusCode::NO_CONTENT;
        r
    } else {
        let method = req.method().clone();
        tracing::debug!(%method, path = %req.uri().path(), "istek");
        let r = next.run(req).await;
        // Statik dosya servisi GET/HEAD disini 405 ile reddeder; v1 bilinmeyen yola 404 verir.
        if r.status() == StatusCode::METHOD_NOT_ALLOWED && method != Method::GET && method != Method::HEAD {
            StatusCode::NOT_FOUND.into_response()
        } else {
            r
        }
    };
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store, must-revalidate"));
    h.insert(header::EXPIRES, HeaderValue::from_static("0"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    res
}
