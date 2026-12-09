//! Site senkronu (sync_check.py portu): sure sayfasini cek, ayristir, DB ile karsilastir, duzelt.
//! Yapay zeka yedegi `ai` altinda. Hicbir yerde arka plan isi yok; her istek tek sureyi isler.

pub mod ai;
pub mod compare;
mod entities;
mod html;
pub mod tables;

use regex::Regex;
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};
use std::time::Duration;

pub const DOMAIN: &str = "https://www.suleymaniyevakfimeali.com";
const BASE_URL: &str = "https://www.suleymaniyevakfimeali.com/Meal/";

/// Sitedeki bir ayet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SiteVerse {
    pub ayet: String,
    pub meal: String,
    pub dipnot: String,
    pub has_tefsir: bool,
}

static HEADER_PATTERN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d{1,3})[\s\x1c-\x1f]*/[\s\x1c-\x1f]*(\d{1,3})").unwrap());

pub(crate) fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder().user_agent("python-requests/2.32.3").build().unwrap_or_default()
    })
}

/// Python `urllib.parse.quote(s, safe='_-')`.
pub fn quote_slug(s: &str) -> String {
    use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
    const SET: &AsciiSet = &NON_ALPHANUMERIC.remove(b'_').remove(b'-').remove(b'.').remove(b'~');
    utf8_percent_encode(s, SET).to_string()
}

/// 200 ve 15000 karakterden uzunsa sayfa metni.
const MAX_PAGE_BYTES: usize = 20 * 1024 * 1024;

/// Yapay zekanin onerdigi adres yalniz https ve ayni site (alt alan adlari dahil) olabilir.
fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").split(':').next().unwrap_or("").to_ascii_lowercase();
    host == "suleymaniyevakfimeali.com" || host.ends_with(".suleymaniyevakfimeali.com")
}

async fn get_page(url: &str) -> Option<String> {
    let mut resp = match client().get(url).timeout(Duration::from_secs(30)).send().await {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("Sync sayfa hatasi: {e}");
            return None;
        }
    };
    if resp.status() != reqwest::StatusCode::OK {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await.ok()? {
        if bytes.len() + chunk.len() > MAX_PAGE_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    (text.chars().count() > 15000).then_some(text)
}

/// Sure sayfasini ceker; olmazsa (anahtar varsa) yapay zekayla yeni adres arar.
pub async fn fetch_surah_page(sure_no: i64) -> Option<String> {
    let slug = tables::slug(sure_no)?;
    let url = format!("{BASE_URL}{}.htm", quote_slug(slug));
    if let Some(t) = get_page(&url).await {
        return Some(t);
    }
    let ai = ai::current()?;
    let d = ai.discover_new_url(DOMAIN, sure_no, slug).await?;
    let domain = d.get("domain").filter(|v| crate::auth::truthy(v))?.as_str()?;
    let pattern = d.get("url_pattern").map(|v| v.as_str()).unwrap_or(Some(""))?;
    let new_url = pattern.replace("{domain}", domain).replace("{slug}", &quote_slug(slug));
    if !new_url.is_empty() && new_url != url {
        if !allowed_url(&new_url) {
            tracing::warn!(url = %new_url, "Onerilen adres site disinda, kullanilmadi");
            return None;
        }
        return get_page(&new_url).await;
    }
    None
}

/// Yerlesik ayristirici: bilinen site yapisi.
pub fn builtin_parse(page: &str, sure_no: i64) -> Option<HashMap<i64, SiteVerse>> {
    let p = html::extract(page);
    if p.headers.len() != p.tr.len() || p.headers.len() != p.qr.len() {
        return None;
    }
    let mut verses = HashMap::new();
    for (i, ((h, qr), tr)) in p.headers.iter().zip(&p.qr).zip(&p.tr).enumerate() {
        let ht = compare::py_strip(h);
        let up = ht.to_uppercase();
        if i == 0 && up.contains("TEF") && !ht.contains('/') {
            continue;
        }
        let Some(m) = HEADER_PATTERN.captures(ht) else { continue };
        let (Ok(ps), Ok(pa)) = (m[1].parse::<i64>(), m[2].parse::<i64>()) else { continue };
        if ps != sure_no {
            continue;
        }
        let raw = tr.replace('\u{a0}', " ");
        let (meal, dipnot) = compare::split_meal_dipnot(compare::py_strip(&raw));
        verses.insert(
            pa,
            SiteVerse {
                ayet: compare::py_strip(qr).to_string(),
                meal,
                dipnot,
                has_tefsir: up.contains("TEF") && ht.contains('/'),
            },
        );
    }
    Some(verses)
}

/// 2 katman: yerlesik, sonra (anahtar varsa) yapay zeka. Doner: (sonuc, yontem).
pub async fn parse_surah_page(page: &str, sure_no: i64) -> (Option<HashMap<i64, SiteVerse>>, &'static str) {
    let expected = tables::expected(sure_no) as f64;
    if let Some(r) = builtin_parse(page, sure_no) {
        if !r.is_empty() && r.len() as f64 >= expected * 0.9 {
            return (Some(r), "builtin");
        }
    }
    if let Some(ai) = ai::current() {
        if let Some(r) = ai.extract_verses(page, sure_no).await {
            if !r.is_empty() && r.len() as f64 >= expected * 0.5 {
                return (Some(r), "ai_extract");
            }
        }
    }
    (None, "failed")
}

#[cfg(test)]
mod tests;
