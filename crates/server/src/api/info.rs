//! GET /api/info — sunucu adresi (oturum gerekir).

use crate::{hosts, http, Shared};
use axum::{extract::State, http::HeaderMap, response::Response, routing::get, Router};
use serde_json::json;

pub fn routes() -> Router<Shared> {
    Router::new().route("/api/info", get(info))
}

async fn info(State(st): State<Shared>, headers: HeaderMap) -> Response {
    // Oturum denetimi 4. asamada (auth modulu) baglanacak; o zamana dek kapali.
    let _ = &headers;
    let has_session = false;
    if !has_session {
        return http::unauthorized().finish(&headers);
    }
    let ip = hosts::local_ip();
    let port = st.port();
    // WebSocket ayni portta (/ws); arayuz wsPort'u buradan okur.
    http::value(json!({ "ip": ip, "port": port, "wsPort": port, "url": format!("http://{ip}:{port}") })).finish(&headers)
}
