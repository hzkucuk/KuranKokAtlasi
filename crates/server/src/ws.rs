//! WebSocket (/ws?token=...): cevrimici kullanicilar ve yayinlar (API.md 2A).
//!
//! v1 ayri bir portta (port+1) elle yazilmis bir sunucuydu; burada HTTP ile ayni porttadir,
//! /api/info wsPort'u ayni port olarak bildirir. Iletiler v1 ile ayni JSON bicimleridir.

use crate::{http, Shared};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        ConnectInfo, State,
    },
    http::{HeaderMap, Uri},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::mpsc;

struct Client {
    id: u64,
    tx: mpsc::UnboundedSender<String>,
    username: String,
    ip: String,
    hostname: String,
    connected_at: String,
}

#[derive(Default)]
pub struct Hub {
    clients: Mutex<Vec<Client>>,
    next: AtomicU64,
}

impl Hub {
    /// Herkese gonderir (tetikleyen dahil). Gonderilemeyen istemci listeden duser.
    pub fn broadcast(&self, msg: Value) {
        self.send_except(msg, None);
    }

    fn send_except(&self, msg: Value, skip: Option<u64>) {
        let text = msg.to_string();
        self.clients.lock().retain(|c| Some(c.id) == skip || c.tx.send(text.clone()).is_ok());
    }

    /// Farkli kullanici adlari, ilk baglanti sirasiyla.
    pub fn online_users(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for c in self.clients.lock().iter() {
            if !out.contains(&c.username) {
                out.push(c.username.clone());
            }
        }
        out
    }

    /// Kullanici basina ilk baglantinin ayrintilari.
    pub fn details(&self) -> Vec<Value> {
        let mut seen = Vec::new();
        let mut out = Vec::new();
        for c in self.clients.lock().iter() {
            if seen.contains(&c.username) {
                continue;
            }
            seen.push(c.username.clone());
            out.push(json!({"username": c.username, "ip": c.ip, "hostname": c.hostname, "connected_at": c.connected_at}));
        }
        out
    }

    fn add(&self, c: Client) {
        self.clients.lock().push(c);
    }

    fn remove(&self, id: u64) {
        self.clients.lock().retain(|c| c.id != id);
    }
}

pub fn now_iso_micro() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.6f").to_string()
}

pub fn routes() -> Router<Shared> {
    Router::new().route("/ws", get(upgrade))
}

async fn upgrade(
    State(st): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    uri: Uri,
    h: HeaderMap,
    ws: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Response {
    let Ok(ws) = ws else {
        return http::bad_request("WebSocket bekleniyor").finish(&h);
    };
    let q = crate::util::query(uri.query());
    let Some(sess) = q.get("token").and_then(|t| st.auth.lookup(t)) else {
        return http::unauthorized().finish(&h);
    };
    ws.on_upgrade(move |sock| run(st, sock, sess.username, peer)).into_response()
}

async fn run(st: Shared, sock: WebSocket, username: String, peer: SocketAddr) {
    let (mut sink, mut stream) = sock.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let id = st.ws.next.fetch_add(1, Ordering::Relaxed);
    let ip = peer.ip().to_string();
    st.ws.add(Client { id, tx, username: username.clone(), hostname: ip.clone(), ip: ip.clone(), connected_at: now_iso_micro() });
    tracing::info!(user = %username, %ip, "WebSocket baglandi");
    st.ws.send_except(json!({"type": "user_joined", "username": username, "online": st.ws.online_users()}), Some(id));

    let writer = tokio::spawn(async move {
        while let Some(text) = rx.recv().await {
            if sink.send(Message::Text(text.into())).await.is_err() {
                break;
            }
        }
    });
    // Istemciden gelen metin iletileri yok sayilir; ping'e axum pong ile yanit verir.
    while let Some(Ok(msg)) = stream.next().await {
        if matches!(msg, Message::Close(_)) {
            break;
        }
    }
    st.ws.remove(id);
    writer.abort();
    tracing::info!(user = %username, %ip, "WebSocket ayrildi");
    st.ws.broadcast(json!({"type": "user_left", "username": username, "online": st.ws.online_users()}));
}
