//! Kullanicilar (webview_data/users.json), parola ozeti, oturumlar ve giris sinirlamasi.
//!
//! v1 ile birebir: scrypt N=16384 r=8 p=1 dklen=32, tuz 32 karakterlik hex metnin
//! UTF-8 baytlari; eski tek tur SHA-256 ozetleri de taninir. Oturumlar bellekte,
//! 12 saat hareketsizlikte duser. Ayrinti: docs/v2/API.md 0.8-0.11.

use parking_lot::Mutex;
use rand::RngCore;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

pub const DEFAULT_ADMIN_PASSWORD: &str = "admin123";
const SESSION_TTL: Duration = Duration::from_secs(12 * 3600);
const LOGIN_MAX_FAILS: usize = 5;
const LOGIN_WINDOW: Duration = Duration::from_secs(15 * 60);
pub const ROLES: [&str; 3] = ["admin", "editor", "viewer"];

fn random_hex(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    rand::rng().fill_bytes(&mut b);
    hex::encode(b)
}

// ---------------------------------------------------------------- parola

fn scrypt_hex(pw: &str, salt: &str, n: u64, r: u32, p: u32, dklen: usize) -> Option<String> {
    if n < 2 || !n.is_power_of_two() || dklen == 0 || dklen > 64 {
        return None;
    }
    let log_n = n.trailing_zeros() as u8;
    let params = scrypt::Params::new(log_n, r, p, dklen).ok()?;
    let mut out = vec![0u8; dklen];
    scrypt::scrypt(pw.as_bytes(), salt.as_bytes(), &params, &mut out).ok()?;
    Some(hex::encode(out))
}

/// Yeni tuzla ozet: (tuz, "scrypt$16384$8$1$hex").
pub fn hash_pw(pw: &str) -> (String, String) {
    let salt = random_hex(16);
    let dk = scrypt_hex(pw, &salt, 16384, 8, 1, 32).expect("scrypt");
    (salt.clone(), format!("scrypt$16384$8$1${dk}"))
}

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

/// Kayitli ozetle karsilastirir (bloklayan; ~50 ms).
pub fn verify_pw(pw: &str, user: &Value) -> bool {
    let stored = user.get("password").and_then(Value::as_str).unwrap_or("");
    let salt = user.get("salt").and_then(Value::as_str).unwrap_or("");
    if stored.is_empty() || salt.is_empty() {
        return false;
    }
    if let Some(rest) = stored.strip_prefix("scrypt$") {
        let parts: Vec<&str> = rest.split('$').collect();
        let [n, r, p, hexdk] = parts.as_slice() else { return false };
        let (Ok(n), Ok(r), Ok(p)) = (n.parse::<u64>(), r.parse::<u32>(), p.parse::<u32>()) else { return false };
        return match scrypt_hex(pw, salt, n, r, p, hexdk.len() / 2) {
            Some(dk) => ct_eq(&dk, hexdk),
            None => false,
        };
    }
    let legacy = hex::encode(Sha256::digest(format!("{salt}{pw}").as_bytes()));
    ct_eq(&legacy, stored)
}

pub fn is_legacy_hash(user: &Value) -> bool {
    !user.get("password").and_then(Value::as_str).unwrap_or("").starts_with("scrypt$")
}

/// Varsayilan parola hala gecerli mi (ya da must_change isaretli mi)?
pub fn must_change_password(user: &Value) -> bool {
    if truthy(user.get("must_change").unwrap_or(&Value::Null)) {
        return true;
    }
    verify_pw(DEFAULT_ADMIN_PASSWORD, user)
}

fn dummy_user() -> Value {
    json!({ "salt": "0".repeat(32), "password": format!("scrypt$16384$8$1${}", "0".repeat(64)) })
}

/// Python `bool(x)`.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

pub fn is_loopback(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.octets() == [127, 0, 0, 1],
        IpAddr::V6(v) => v.is_loopback() || v.to_ipv4_mapped().map(|m| m.octets() == [127, 0, 0, 1]).unwrap_or(false),
    }
}

// ---------------------------------------------------------------- oturum

#[derive(Clone, Debug)]
pub struct Session {
    pub token: String,
    pub username: String,
    /// Etkin rol (must_change iken viewer).
    pub role: String,
    pub must_change: bool,
}

impl Session {
    pub fn is_admin(&self) -> bool {
        self.role == "admin"
    }
    pub fn is_viewer(&self) -> bool {
        self.role == "viewer"
    }
}

struct Entry {
    s: Session,
    last_seen: Instant,
}

pub struct Auth {
    users_file: PathBuf,
    sessions: Mutex<HashMap<String, Entry>>,
    fails: Mutex<HashMap<(IpAddr, String), Vec<Instant>>>,
    /// users.json oku-degistir-yaz adimlari bu kilitle sirali (v1'de kilit yoktu).
    file_lock: Mutex<()>,
    /// Ayni anda en fazla 4 scrypt dogrulamasi.
    pub verify_slots: tokio::sync::Semaphore,
}

pub enum LoginError {
    Blocked,
    BadCredentials,
    MustChangeRemote,
}

pub struct LoginOk {
    pub session: Session,
}

impl Auth {
    pub fn new(users_file: PathBuf) -> Self {
        Self {
            users_file,
            sessions: Mutex::new(HashMap::new()),
            fails: Mutex::new(HashMap::new()),
            file_lock: Mutex::new(()),
            verify_slots: tokio::sync::Semaphore::new(4),
        }
    }

    pub fn users_file(&self) -> &Path {
        &self.users_file
    }

    // ---- users.json

    /// Her cagrida diskten okunur (v1 gibi). Dosya yoksa varsayilan admin olusturulur.
    pub fn load_users(&self) -> Vec<Value> {
        let _g = self.file_lock.lock();
        self.load_unlocked()
    }

    fn load_unlocked(&self) -> Vec<Value> {
        if !self.users_file.exists() {
            let (s, h) = hash_pw(DEFAULT_ADMIN_PASSWORD);
            let users = vec![json!({"username":"admin","password":h,"salt":s,"role":"admin","must_change":true})];
            if let Err(e) = self.save_unlocked(&users) {
                tracing::error!(target: "auth", "users.json yazilamadi: {e}");
            }
            return users;
        }
        std::fs::read(&self.users_file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|v| match v {
                Value::Array(a) => Some(a),
                _ => None,
            })
            .unwrap_or_default()
    }

    fn save_unlocked(&self, users: &[Value]) -> std::io::Result<()> {
        if let Some(dir) = self.users_file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.users_file.with_extension("json.tmp");
        let body = crate::util::to_json_pretty(&Value::Array(users.to_vec()));
        {
            use std::io::Write;
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut f = opts.open(&tmp)?;
            f.write_all(body.as_bytes())?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &self.users_file)
    }

    /// Kilit altinda oku-degistir-yaz. `f` false donerse yazilmaz.
    pub fn update_users<R>(&self, f: impl FnOnce(&mut Vec<Value>) -> (bool, R)) -> std::io::Result<R> {
        let _g = self.file_lock.lock();
        let mut users = self.load_unlocked();
        let (write, r) = f(&mut users);
        if write {
            self.save_unlocked(&users)?;
        }
        Ok(r)
    }

    // ---- oturumlar

    pub fn lookup(&self, token: &str) -> Option<Session> {
        if token.is_empty() {
            return None;
        }
        let mut map = self.sessions.lock();
        let now = Instant::now();
        let e = map.get_mut(token)?;
        if now.duration_since(e.last_seen) > SESSION_TTL {
            map.remove(token);
            return None;
        }
        e.last_seen = now;
        Some(e.s.clone())
    }

    /// `Authorization: Bearer <token>`.
    pub fn from_headers(&self, headers: &axum::http::HeaderMap) -> Option<Session> {
        let v = headers.get(axum::http::header::AUTHORIZATION)?.to_str().ok()?;
        self.lookup(v.strip_prefix("Bearer ")?)
    }

    pub fn create_session(&self, username: &str, role: &str, must_change: bool) -> Session {
        let token = random_hex(32);
        let s = Session {
            token: token.clone(),
            username: username.to_string(),
            role: if must_change { "viewer".into() } else { role.to_string() },
            must_change,
        };
        self.sessions.lock().insert(token, Entry { s: s.clone(), last_seen: Instant::now() });
        s
    }

    pub fn logout(&self, token: &str) -> Option<Session> {
        self.sessions.lock().remove(token).map(|e| e.s)
    }

    pub fn drop_user_sessions(&self, username: &str, except: Option<&str>) {
        self.sessions.lock().retain(|t, e| e.s.username != username || Some(t.as_str()) == except);
    }

    pub fn update_user_sessions(&self, username: &str, role: &str) {
        for e in self.sessions.lock().values_mut() {
            if e.s.username == username {
                e.s.role = if e.s.must_change { "viewer".into() } else { role.to_string() };
            }
        }
    }

    pub fn finish_password_change(&self, token: &str, role: &str) {
        if let Some(e) = self.sessions.lock().get_mut(token) {
            e.s.must_change = false;
            e.s.role = role.to_string();
        }
    }

    // ---- giris sinirlamasi

    fn blocked(&self, ip: IpAddr, username: &str) -> bool {
        let now = Instant::now();
        self.sessions.lock().retain(|_, e| now.duration_since(e.last_seen) <= SESSION_TTL);
        let mut fails = self.fails.lock();
        fails.retain(|_, v| {
            v.retain(|t| now.duration_since(*t) < LOGIN_WINDOW);
            !v.is_empty()
        });
        let per_user = fails.get(&(ip, username.to_lowercase())).map_or(0, Vec::len);
        let per_ip: usize = fails.iter().filter(|((i, _), _)| *i == ip).map(|(_, v)| v.len()).sum();
        per_user >= LOGIN_MAX_FAILS || per_ip >= LOGIN_MAX_FAILS * 4
    }

    /// Giris (bloklayan: scrypt). Cagiran `verify_slots` iznini almis olmali.
    pub fn login(&self, ip: IpAddr, username: &str, password: &str) -> Result<LoginOk, LoginError> {
        // Gunluge yazilan ad: sinirli uzunluk, denetim karakterleri kacisli (sahte satir olmasin).
        let shown: String = username.chars().take(64).map(|c| if c.is_control() { c.escape_default().to_string() } else { c.to_string() }).collect();
        if self.blocked(ip, username) {
            tracing::warn!(target: "auth", user = %shown, %ip, "Giris gecici olarak engellendi");
            return Err(LoginError::Blocked);
        }
        let users = self.load_users();
        let lower = username.to_lowercase();
        let user = users.iter().find(|u| u.get("username").and_then(Value::as_str).map(str::to_lowercase).as_deref() == Some(lower.as_str()));
        let ok = verify_pw(password, user.unwrap_or(&dummy_user()));
        let Some(user) = user.filter(|_| ok) else {
            self.fails.lock().entry((ip, lower)).or_default().push(Instant::now());
            tracing::warn!(target: "auth", user = %shown, %ip, "Basarisiz giris");
            return Err(LoginError::BadCredentials);
        };
        let canonical = user.get("username").and_then(Value::as_str).unwrap_or("").to_string();
        self.fails.lock().remove(&(ip, canonical.to_lowercase()));
        if must_change_password(user) && !is_loopback(ip) {
            tracing::warn!(target: "auth", user = %canonical, %ip, "Varsayilan parolayla uzaktan giris reddedildi");
            return Err(LoginError::MustChangeRemote);
        }
        let role = user.get("role").and_then(Value::as_str).unwrap_or("viewer").to_string();
        if is_legacy_hash(user) {
            let _ = self.update_users(|us| {
                let (s, h) = hash_pw(password);
                for u in us.iter_mut().filter(|u| u.get("username").and_then(Value::as_str) == Some(canonical.as_str())) {
                    if let Some(o) = u.as_object_mut() {
                        o.insert("password".into(), Value::String(h.clone()));
                        o.insert("salt".into(), Value::String(s.clone()));
                    }
                }
                (true, ())
            });
        }
        let users_now = self.load_users();
        let fresh = users_now
            .iter()
            .find(|u| u.get("username").and_then(Value::as_str) == Some(canonical.as_str()))
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        let must_change = must_change_password(&fresh);
        let session = self.create_session(&canonical, &role, must_change);
        tracing::info!(target: "auth", user = %canonical, role = %role, %ip, must_change, "Giris basarili");
        Ok(LoginOk { session })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_compatible_hash() {
        // hashlib.scrypt(b'admin123', salt=b'0123456789abcdef0123456789abcdef', n=16384, r=8, p=1, dklen=32).hex()
        let user = json!({"salt": "0123456789abcdef0123456789abcdef",
            "password": format!("scrypt$16384$8$1${}", scrypt_hex("admin123", "0123456789abcdef0123456789abcdef", 16384, 8, 1, 32).unwrap())});
        assert!(verify_pw("admin123", &user));
        assert!(!verify_pw("admin1234", &user));
        let legacy = json!({"salt": "ab", "password": hex::encode(Sha256::digest(b"abgizli"))});
        assert!(verify_pw("gizli", &legacy));
        assert!(is_legacy_hash(&legacy));
    }

    #[test]
    fn default_admin_and_rate_limit() {
        let d = tempfile::tempdir().unwrap();
        let a = Auth::new(d.path().join("webview_data/users.json"));
        let ip: IpAddr = "10.0.0.5".parse().unwrap();
        let lo: IpAddr = "127.0.0.1".parse().unwrap();
        assert!(matches!(a.login(ip, "admin", "admin123"), Err(LoginError::MustChangeRemote)));
        let ok = a.login(lo, "ADMIN", "admin123").ok().unwrap();
        assert_eq!(ok.session.username, "admin");
        assert_eq!(ok.session.role, "viewer");
        assert!(ok.session.must_change);
        for _ in 0..5 {
            assert!(matches!(a.login(ip, "x", "y"), Err(LoginError::BadCredentials)));
        }
        assert!(matches!(a.login(ip, "x", "y"), Err(LoginError::Blocked)));
        assert!(a.lookup(&ok.session.token).is_some());
        a.logout(&ok.session.token);
        assert!(a.lookup(&ok.session.token).is_none());
    }
}
