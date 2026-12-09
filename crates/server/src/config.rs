//! config.json + ortam degiskenleri + komut satiri.
//! Oncelik (v1 ile ayni): varsayilan < config.json < SGX_PORT/SGX_HOST < --port/--host/--mode.

use serde_json::{Map, Value};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMode {
    Server,
    Client,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub host: String,
    pub auto_port: bool,
    pub mode: RunMode,
    pub server_ip: String,
    pub server_port: u16,
    pub allowed_hosts: Vec<String>,
    /// Dosyadaki ham anahtarlar (bilinmeyenler dahil) — yazarken korunur.
    pub raw: Map<String, Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            port: 8080,
            // Varsayilan yalniz bu bilgisayar; ag icin config.json'da "host": "0.0.0.0"
            host: "127.0.0.1".into(),
            auto_port: true,
            mode: RunMode::Server,
            server_ip: "127.0.0.1".into(),
            server_port: 8080,
            allowed_hosts: Vec::new(),
            raw: Map::new(),
        }
    }
}

fn as_u16(v: &Value) -> Option<u16> {
    match v {
        Value::Number(n) => n.as_u64().and_then(|n| u16::try_from(n).ok()),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

impl Config {
    pub fn load(config_file: &Path, args: &[String]) -> Self {
        let mut cfg = Config::default();
        if let Ok(text) = std::fs::read_to_string(config_file) {
            if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
                cfg.apply_map(&map);
                cfg.raw = map;
            }
        }
        if let Ok(p) = std::env::var("SGX_PORT") {
            if let Ok(p) = p.trim().parse() {
                cfg.port = p;
            }
        }
        if let Ok(h) = std::env::var("SGX_HOST") {
            if !h.is_empty() {
                cfg.host = h;
            }
        }
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--port" => {
                    if let Some(p) = it.next().and_then(|v| v.parse().ok()) {
                        cfg.port = p;
                    }
                }
                "--host" => {
                    if let Some(h) = it.next() {
                        cfg.host = h.clone();
                    }
                }
                "--mode" => {
                    if let Some(m) = it.next() {
                        cfg.mode = parse_mode(m);
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    fn apply_map(&mut self, map: &Map<String, Value>) {
        if let Some(p) = map.get("port").and_then(as_u16) {
            self.port = p;
        }
        if let Some(Value::String(h)) = map.get("host") {
            self.host = h.clone();
        }
        if let Some(Value::Bool(b)) = map.get("auto_port") {
            self.auto_port = *b;
        }
        if let Some(Value::String(m)) = map.get("mode") {
            self.mode = parse_mode(m);
        }
        if let Some(Value::String(s)) = map.get("server_ip") {
            self.server_ip = s.clone();
        }
        if let Some(p) = map.get("server_port").and_then(as_u16) {
            self.server_port = p;
        }
        if let Some(Value::Array(a)) = map.get("allowed_hosts") {
            self.allowed_hosts = a
                .iter()
                .filter_map(|v| v.as_str())
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect();
        }
    }
}

fn parse_mode(s: &str) -> RunMode {
    if s.eq_ignore_ascii_case("client") {
        RunMode::Client
    } else {
        RunMode::Server
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_then_args_override() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("config.json");
        std::fs::write(&f, r#"{"port": 9000, "mode": "client", "server_ip": "10.0.0.5", "allowed_hosts": ["Sunucu"]}"#).unwrap();
        let c = Config::load(&f, &["--port".into(), "9100".into()]);
        assert_eq!(c.port, 9100);
        assert_eq!(c.mode, RunMode::Client);
        assert_eq!(c.server_ip, "10.0.0.5");
        assert_eq!(c.allowed_hosts, vec!["sunucu".to_string()]);
        assert_eq!(c.host, "127.0.0.1");
    }

    #[test]
    fn missing_file_gives_defaults() {
        let c = Config::load(Path::new("/yok/config.json"), &[]);
        assert_eq!(c.port, 8080);
        assert!(c.auto_port);
        assert_eq!(c.mode, RunMode::Server);
    }
}
