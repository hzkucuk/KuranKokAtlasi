//! Sunucunun paylasilan durumu.

use crate::{auth::Auth, config::Config, db::Db, hosts::HostPolicy, paths::AppPaths};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::Arc;

pub type Shared = Arc<AppState>;

pub struct AppState {
    pub cfg: Config,
    pub paths: AppPaths,
    pub hosts: HostPolicy,
    /// Acilamadiysa None: /api/db/* 503 doner (v1 'SQLite modulu yuklu degil').
    pub db: Option<Db>,
    pub auth: Auth,
    pub ws: crate::ws::Hub,
    /// Gercekten baglanilan port (auto_port ile config'tekinden farkli olabilir).
    port: AtomicU16,
}

impl AppState {
    pub fn new(cfg: Config, paths: AppPaths) -> Shared {
        let hosts = HostPolicy {
            bind_host: cfg.host.clone(),
            server_ip: cfg.server_ip.clone(),
            extra: cfg.allowed_hosts.clone(),
        };
        let port = AtomicU16::new(cfg.port);
        let db = match Db::open(paths.db_path()) {
            Ok(d) => Some(d),
            Err(e) => {
                tracing::error!("Veritabani acilamadi: {e}");
                None
            }
        };
        let auth = Auth::new(paths.users_file());
        Arc::new(Self { cfg, paths, hosts, db, auth, ws: Default::default(), port })
    }

    pub fn port(&self) -> u16 {
        self.port.load(Ordering::Relaxed)
    }

    pub fn set_port(&self, p: u16) {
        self.port.store(p, Ordering::Relaxed);
    }
}
