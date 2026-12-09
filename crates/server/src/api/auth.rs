//! /api/auth/* (API.md 2.1, E01-E08).

use super::common::{blocking, done, need_admin_g403, need_session, s, Body, Reply};
use crate::{
    auth::{self, hash_pw, verify_pw, LoginError, ROLES},
    http::{self, error},
    util, Shared,
};
use axum::{
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, Uri},
    response::Response,
    routing::{delete, get, post, put},
    Router,
};
use serde_json::{json, Value};
use std::net::SocketAddr;

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .route("/api/auth/me", get(me))
        .route("/api/auth/users", get(list_users).post(create_user))
        .route("/api/auth/user/{*name}", put(set_role).merge(delete(delete_user)))
        .route("/api/auth/change-password", post(change_password))
}

fn uname(u: &Value) -> &str {
    u.get("username").and_then(Value::as_str).unwrap_or("")
}

async fn login(State(st): State<Shared>, ConnectInfo(peer): ConnectInfo<SocketAddr>, h: HeaderMap, body: Body) -> Response {
    let Some(o) = body.object() else {
        return http::bad_request("Geçersiz istek").finish(&h);
    };
    let username = s(o, "username").trim().to_string();
    let password = s(o, "password").to_string();
    let ip = peer.ip();
    let _slot = st.auth.verify_slots.acquire().await;
    let st2 = st.clone();
    let r = blocking(move || match st2.auth.login(ip, &username, &password) {
        Ok(ok) => http::value(json!({
            "token": ok.session.token,
            "username": ok.session.username,
            "role": ok.session.role,
            "mustChangePassword": ok.session.must_change,
        })),
        Err(LoginError::Blocked) => error(StatusCode::TOO_MANY_REQUESTS, "Çok fazla hatalı deneme. Biraz sonra tekrar deneyin."),
        Err(LoginError::BadCredentials) => error(StatusCode::UNAUTHORIZED, "Kullanıcı adı ya da şifre hatalı"),
        Err(LoginError::MustChangeRemote) => error(
            StatusCode::FORBIDDEN,
            "Bu hesabın şifresi henüz değiştirilmedi. İlk girişi sunucu bilgisayarında yapın.",
        ),
    })
    .await;
    r.finish(&h)
}

async fn logout(State(st): State<Shared>, h: HeaderMap) -> Response {
    if let Some(tok) = h.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")) {
        if let Some(s) = st.auth.logout(tok) {
            tracing::info!(target: "auth", user = %s.username, "Cikis yapildi");
        }
    }
    http::value(json!({"ok": true})).finish(&h)
}

async fn me(State(st): State<Shared>, h: HeaderMap) -> Response {
    let r: Reply = need_session(&st, &h)
        .map(|s| http::value(json!({"username": s.username, "role": s.role, "mustChangePassword": s.must_change})));
    done(r, &h)
}

async fn list_users(State(st): State<Shared>, h: HeaderMap) -> Response {
    if let Err(j) = need_admin_g403(&st, &h) {
        return j.finish(&h);
    }
    let st2 = st.clone();
    blocking(move || {
        let list: Vec<Value> = st2
            .auth
            .load_users()
            .iter()
            .map(|u| json!({"username": uname(u), "role": u.get("role").cloned().unwrap_or(Value::Null)}))
            .collect();
        http::value(Value::Array(list))
    })
    .await
    .finish(&h)
}

async fn create_user(State(st): State<Shared>, h: HeaderMap, body: Body) -> Response {
    let admin = match need_admin_g403(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let Some(o) = body.object() else {
        return http::bad_request("Geçersiz istek").finish(&h);
    };
    let username = s(o, "username").trim().to_string();
    let password = s(o, "password").trim().to_string();
    let role = match o.get("role").and_then(Value::as_str) {
        Some(r) if ROLES.contains(&r) => r.to_string(),
        _ => "viewer".to_string(),
    };
    if username.is_empty() || password.is_empty() {
        return http::bad_request("Kullanıcı adı ve şifre gerekli").finish(&h);
    }
    if util::safe_name(&username, None).is_none() || username.chars().count() > 40 || username.ends_with('.') {
        return http::bad_request("Kullanıcı adı yalnız harf, rakam, - _ . içerebilir").finish(&h);
    }
    if password.chars().count() < 8 {
        return http::bad_request("Şifre en az 8 karakter olmalı").finish(&h);
    }
    let st2 = st.clone();
    blocking(move || {
        let (salt, hash) = hash_pw(&password);
        let lower = username.to_lowercase();
        let r = st2.auth.update_users(|us| {
            if us.iter().any(|u| uname(u).to_lowercase() == lower) {
                return (false, false);
            }
            us.push(json!({"username": username, "password": hash, "salt": salt, "role": role}));
            (true, true)
        });
        match r {
            Ok(false) => error(StatusCode::CONFLICT, "Bu kullanıcı zaten var"),
            Ok(true) => {
                tracing::info!(target: "auth", user = %username, role = %role, by = %admin.username, "Kullanici olusturuldu");
                http::value(json!({"ok": true, "username": username, "role": role}))
            }
            Err(e) => super::common::server_error(e),
        }
    })
    .await
    .finish(&h)
}

async fn set_role(State(st): State<Shared>, h: HeaderMap, uri: Uri, body: Body) -> Response {
    let admin = match need_admin_g403(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let target = super::common::tail(&uri, "/api/auth/user/");
    // v1 govdesiz istekte kullaniciyi sessizce viewer'a dusururdu; burada 400 (API.md 5.4).
    let Some(o) = body.object() else {
        return http::bad_request("Geçersiz istek").finish(&h);
    };
    let role = match o.get("role").and_then(Value::as_str) {
        Some(r) if ROLES.contains(&r) => r.to_string(),
        _ => "viewer".to_string(),
    };
    let st2 = st.clone();
    blocking(move || {
        let r = st2.auth.update_users(|us| {
            let mut hit = false;
            for u in us.iter_mut().filter(|u| uname(u) == target) {
                if let Some(o) = u.as_object_mut() {
                    o.insert("role".into(), Value::String(role.clone()));
                    hit = true;
                }
            }
            (hit, hit)
        });
        match r {
            Ok(hit) => {
                if hit {
                    st2.auth.update_user_sessions(&target, &role);
                    tracing::info!(target: "auth", user = %target, role = %role, by = %admin.username, "Rol degistirildi");
                }
                http::value(json!({"ok": true}))
            }
            Err(e) => super::common::server_error(e),
        }
    })
    .await
    .finish(&h)
}

async fn delete_user(State(st): State<Shared>, h: HeaderMap, uri: Uri) -> Response {
    let admin = match need_admin_g403(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let target = super::common::tail(&uri, "/api/auth/user/");
    if target == admin.username {
        return http::bad_request("Kendinizi silemezsiniz").finish(&h);
    }
    let st2 = st.clone();
    blocking(move || {
        let r = st2.auth.update_users(|us| {
            let before = us.len();
            us.retain(|u| uname(u) != target);
            (us.len() != before, ())
        });
        match r {
            Ok(()) => {
                st2.auth.drop_user_sessions(&target, None);
                tracing::info!(target: "auth", user = %target, by = %admin.username, "Kullanici silindi");
                http::value(json!({"ok": true}))
            }
            Err(e) => super::common::server_error(e),
        }
    })
    .await
    .finish(&h)
}

async fn change_password(State(st): State<Shared>, ConnectInfo(peer): ConnectInfo<SocketAddr>, h: HeaderMap, body: Body) -> Response {
    let sess = match need_session(&st, &h) {
        Ok(s) => s,
        Err(j) => return j.finish(&h),
    };
    let Some(o) = body.object() else {
        return http::bad_request("Geçersiz istek").finish(&h);
    };
    let old = s(o, "oldPassword").to_string();
    let new = s(o, "newPassword").to_string();
    if new.is_empty() {
        return http::bad_request("Yeni şifre gerekli").finish(&h);
    }
    let _slot = st.auth.verify_slots.acquire().await;
    let st2 = st.clone();
    let loopback = auth::is_loopback(peer.ip());
    blocking(move || {
        let users = st2.auth.load_users();
        let Some(user) = users.iter().find(|u| uname(u) == sess.username) else {
            return error(StatusCode::NOT_FOUND, "Kullanıcı bulunamadı");
        };
        if !verify_pw(&old, user) {
            return error(StatusCode::UNAUTHORIZED, "Mevcut şifre hatalı");
        }
        if sess.must_change && !loopback {
            return error(StatusCode::FORBIDDEN, "Varsayılan şifre yalnız sunucu bilgisayarında değiştirilebilir");
        }
        if new.chars().count() < 8 || new == auth::DEFAULT_ADMIN_PASSWORD {
            return http::bad_request("Yeni şifre en az 8 karakter olmalı ve varsayılan şifre olamaz");
        }
        let (salt, hash) = hash_pw(&new);
        let r = st2.auth.update_users(|us| {
            let mut role = None;
            for u in us.iter_mut().filter(|u| uname(u) == sess.username) {
                if let Some(o) = u.as_object_mut() {
                    o.insert("password".into(), Value::String(hash.clone()));
                    o.insert("salt".into(), Value::String(salt.clone()));
                    o.remove("must_change");
                    role = o.get("role").and_then(Value::as_str).map(str::to_string);
                }
            }
            (true, role)
        });
        match r {
            Ok(role) => {
                st2.auth.drop_user_sessions(&sess.username, Some(&sess.token));
                st2.auth.finish_password_change(&sess.token, role.as_deref().unwrap_or("viewer"));
                tracing::info!(target: "auth", user = %sess.username, "Sifre degistirildi");
                http::value(json!({"ok": true}))
            }
            Err(e) => super::common::server_error(e),
        }
    })
    .await
    .finish(&h)
}
