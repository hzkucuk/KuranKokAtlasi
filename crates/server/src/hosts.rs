//! Host basligi izin listesi (DNS rebinding'e karsi) ve LAN IP tespiti.

use parking_lot::Mutex;
use std::collections::HashSet;
use std::net::{IpAddr, UdpSocket};
use std::time::{Duration, Instant};

static LOCAL_IP: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// LAN IP adresi (60 sn onbellekli). Paket gondermez; yalniz yonlendirme tablosuna bakar.
pub fn local_ip() -> String {
    let mut g = LOCAL_IP.lock();
    if let Some((ip, t)) = g.as_ref() {
        if t.elapsed() < Duration::from_secs(60) {
            return ip.clone();
        }
    }
    let ip = detect_local_ip();
    *g = Some((ip.clone(), Instant::now()));
    ip
}

fn detect_local_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".into())
}

pub fn hostname() -> String {
    gethostname::gethostname().to_string_lossy().into_owned()
}

pub struct HostPolicy {
    pub bind_host: String,
    pub server_ip: String,
    pub extra: Vec<String>,
}

impl HostPolicy {
    pub fn allowed(&self) -> HashSet<String> {
        let hn = hostname();
        let mut set: HashSet<String> = [
            "127.0.0.1".to_string(),
            "localhost".into(),
            "[::1]".into(),
            self.server_ip.clone(),
            local_ip(),
            format!("{hn}.local"),
            hn,
        ]
        .into_iter()
        .collect();
        if !matches!(self.bind_host.as_str(), "0.0.0.0" | "::" | "") {
            set.insert(self.bind_host.clone());
        }
        set.extend(self.extra.iter().cloned());
        set.into_iter().filter(|h| !h.is_empty()).map(|h| h.to_lowercase()).collect()
    }

    /// `Host` basligindaki ad (port atilarak) izinli mi?
    pub fn host_allowed(&self, host_header: &str) -> bool {
        let host = host_header.trim().to_lowercase();
        if host.is_empty() {
            return false;
        }
        let name = if host.starts_with('[') {
            match host.find(']') {
                Some(i) => host[..=i].to_string(),
                None => return false,
            }
        } else {
            match host.rsplit_once(':') {
                Some((h, _)) => h.to_string(),
                None => host,
            }
        };
        self.allowed().contains(&name)
    }
}

pub fn is_loopback(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback(),
        IpAddr::V6(v6) => v6.is_loopback() || v6.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> HostPolicy {
        HostPolicy { bind_host: "127.0.0.1".into(), server_ip: "10.1.2.3".into(), extra: vec!["atlas.ofis".into()] }
    }

    #[test]
    fn allows_known_rejects_rebinding() {
        let p = policy();
        assert!(p.host_allowed("127.0.0.1:8080"));
        assert!(p.host_allowed("LOCALHOST:8080"));
        assert!(p.host_allowed("[::1]:8080"));
        assert!(p.host_allowed("10.1.2.3:8080"));
        assert!(p.host_allowed("atlas.ofis:8080"));
        assert!(!p.host_allowed("evil.example:8080"));
        assert!(!p.host_allowed(""));
    }

    #[test]
    fn loopback_detection() {
        assert!(is_loopback(&"127.0.0.1".parse().unwrap()));
        assert!(is_loopback(&"::1".parse().unwrap()));
        assert!(is_loopback(&"::ffff:127.0.0.1".parse().unwrap()));
        assert!(!is_loopback(&"192.168.1.5".parse().unwrap()));
    }
}
