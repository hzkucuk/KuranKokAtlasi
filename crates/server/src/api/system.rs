//! /api/online-users (E24) ve /api/logs (E25).

use super::common::{need_admin_g403, need_session, blocking};
use crate::{http, logging, util, Shared};
use axum::{
    extract::{ConnectInfo, State},
    http::{HeaderMap, Uri},
    response::Response,
    routing::get,
    Router,
};
use serde_json::{json, Value};
use std::net::SocketAddr;

pub fn routes() -> Router<Shared> {
    Router::new().route("/api/online-users", get(online_users)).route("/api/logs", get(logs))
}

async fn online_users(State(st): State<Shared>, ConnectInfo(peer): ConnectInfo<SocketAddr>, h: HeaderMap) -> Response {
    let sess = match need_session(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let mut details = st.ws.details();
    if !details.iter().any(|d| d["username"] == sess.username.as_str()) {
        let ip = peer.ip().to_string();
        details.push(json!({"username": sess.username, "ip": ip, "hostname": ip, "connected_at": crate::ws::now_iso_micro()}));
    }
    let users: Vec<Value> = details.iter().map(|d| d["username"].clone()).collect();
    http::value(json!({"users": users, "details": details})).finish(&h)
}

async fn logs(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    if let Err(j) = need_admin_g403(&st, &h) {
        return j.finish(&h);
    }
    let q = util::query(uri.query());
    let category = q.get("category").cloned().unwrap_or_else(|| "all".into());
    let limit = match util::q_int(&q, "limit", 200) {
        Ok(n) => n.max(0) as usize,
        Err(e) => return http::bad_request(&e).finish(&h),
    };
    let level = q.get("level").cloned();
    let dir = st.paths.logs_dir();
    blocking(move || {
        let entries = logging::read_logs(&dir, &category, limit, level.as_deref());
        http::value(json!({"entries": entries, "total": entries.len(), "logDir": dir.display().to_string()}))
    })
    .await
    .finish(&h)
}
