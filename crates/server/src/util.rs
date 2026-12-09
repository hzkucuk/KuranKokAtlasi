//! Kucuk yardimcilar: Python uyumlu JSON yazimi, dosya adi dogrulama, sorgu/yol ayrisimi.

use percent_encoding::percent_decode_str;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

/// `json.dump(..., ensure_ascii=False, indent=2)` ile ayni bicim.
pub fn to_json_pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_else(|_| "null".into())
}

/// `urllib.parse.unquote`: yalniz %xx cozulur, `+` kalir, gecersiz UTF-8 -> U+FFFD.
pub fn unquote(s: &str) -> String {
    percent_decode_str(s).decode_utf8_lossy().into_owned()
}

/// `parse_qs`: form cozumu (`+` -> bosluk), bos degerler atilir, ilk deger kullanilir.
pub fn query(q: Option<&str>) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for part in q.unwrap_or("").split(['&', ';']) {
        if part.is_empty() {
            continue;
        }
        let (k, v) = part.split_once('=').unwrap_or((part, ""));
        let dec = |s: &str| unquote(&s.replace('+', " "));
        let (k, v) = (dec(k), dec(v));
        if v.is_empty() {
            continue;
        }
        out.entry(k).or_insert(v);
    }
    out
}

/// Python `int(s)`: bosluk ve isaret kabul edilir.
pub fn py_int(s: &str) -> Result<i64, String> {
    let t = s.trim();
    let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
    let clean: String = digits.chars().filter(|c| *c != '_').collect();
    if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_digit()) || digits.starts_with('_') || digits.ends_with('_') || digits.contains("__") {
        return Err(format!("invalid literal for int() with base 10: '{s}'"));
    }
    let n: i64 = clean.parse().map_err(|_| format!("invalid literal for int() with base 10: '{s}'"))?;
    Ok(if t.starts_with('-') { -n } else { n })
}

/// Sorgudan tamsayi (yoksa varsayilan).
pub fn q_int(q: &HashMap<String, String>, key: &str, default: i64) -> Result<i64, String> {
    match q.get(key) {
        Some(v) => py_int(v),
        None => Ok(default),
    }
}

const WIN_RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1",
    "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Python `str.isalnum()` yaklasigi: harf ve sayi kategorileri; birlesik isaretler (harekeler) haric.
fn py_isalnum(c: char) -> bool {
    c.is_alphanumeric() && !unicode_normalization::char::is_combining_mark(c)
}

/// v1 `_safe_name`: gecerliyse NFC'ye cevrilmis adi dondurur.
pub fn safe_name(name: &str, ext: Option<&str>) -> Option<String> {
    let name: String = name.trim().nfc().collect();
    if name.is_empty() || name.chars().count() > 200 || name.starts_with('.') {
        return None;
    }
    if name.contains(['/', '\\', '\0']) || name.contains("..") {
        return None;
    }
    if let Some(ext) = ext {
        if !name.to_lowercase().ends_with(ext) {
            return None;
        }
    }
    if !name.chars().all(|c| py_isalnum(c) || "-_. ()".contains(c)) {
        return None;
    }
    let stem = name.split('.').next().unwrap_or("").to_uppercase();
    if WIN_RESERVED.contains(&stem.as_str()) {
        return None;
    }
    Some(name)
}

/// v1 `_safe_join`: klasor icindeki dosya yolu; ad gecersizse None.
pub fn safe_join(base: &Path, name: &str, ext: Option<&str>) -> Option<PathBuf> {
    let name = safe_name(name, ext)?;
    // safe_name ayirici ve '..' kabul etmedigi icin birlestirme klasor disina cikamaz.
    Some(base.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(safe_name(" kök listesi (1).json ", Some(".json")).as_deref(), Some("kök listesi (1).json"));
        assert!(safe_name("../x.json", Some(".json")).is_none());
        assert!(safe_name("con.json", Some(".json")).is_none());
        assert!(safe_name("a.txt", Some(".json")).is_none());
        assert!(safe_name("a$b.json", Some(".json")).is_none());
        assert!(safe_name("ali.veli", None).is_some());
        assert!(safe_name("كتب.json", Some(".json")).is_some());
        assert!(safe_name("كَتَبَ.json", Some(".json")).is_none());
    }

    #[test]
    fn query_and_int() {
        let q = query(Some("search=a+b&page=&limit=%2B5&search=z"));
        assert_eq!(q.get("search").map(String::as_str), Some("a b"));
        assert!(!q.contains_key("page"));
        assert_eq!(q_int(&q, "limit", 50), Ok(5));
        assert_eq!(py_int(" -3 "), Ok(-3));
        assert!(py_int("x").is_err());
    }
}
