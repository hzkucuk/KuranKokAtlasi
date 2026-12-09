//! Yapay zeka yedegi (ai_parser.py): yalniz JSON cikarma, URL kesfi ve anahtar denemesi.
//! Modelin yazdigi hicbir sey calistirilmaz; cikti yalniz JSON olarak ayristirilir.

use super::SiteVerse;
use parking_lot::Mutex;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

const API_URL: &str = "https://api.anthropic.com/v1/messages";
const API_VERSION: &str = "2023-06-01";
pub const DEFAULT_MODEL: &str = "claude-sonnet-4-20250514";
const MAX_TOKENS: u32 = 8192;

/// Surec bellegindeki anahtar (diske yazilmaz): (anahtar, model).
static KEY: Mutex<Option<(String, Option<String>)>> = Mutex::new(None);

pub fn set_key(api_key: &str, model: Option<&str>) {
    *KEY.lock() = Some((api_key.to_string(), model.filter(|m| !m.is_empty()).map(String::from)));
}

pub fn current() -> Option<AiParser> {
    KEY.lock().as_ref().map(|(k, m)| AiParser::new(k, m.as_deref()))
}

static INJECTION: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"(?i)ignore\s+(all\s+)?previous\s+instructions",
        r"(?i)ignore\s+(all\s+)?above\s+instructions",
        r"(?i)disregard\s+(all\s+)?previous",
        r"(?i)forget\s+(all\s+)?previous",
        r"(?i)you\s+are\s+now\s+a",
        r"(?i)act\s+as\s+(a|an|if)",
        r"(?i)new\s+system\s*prompt",
        r"(?i)system\s*:\s*you",
        r"(?i)\[system\]",
        r"(?i)\[instruction\]",
        r"(?i)override\s+(system|safety|instructions)",
        r"(?i)jailbreak",
        r"(?i)DAN\s+mode",
        r"(?i)do\s+anything\s+now",
        r"(?i)pretend\s+you\s+are",
        r"(?i)respond\s+as\s+if",
        r"(?i)bypass\s+(filter|safety|restriction)",
    ]
    .iter()
    .map(|p| Regex::new(p).expect("regex"))
    .collect()
});

static RE_HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<head.*?</head>").unwrap());
static RE_SCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<script.*?</script>").unwrap());
static RE_STYLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<style.*?</style>").unwrap());
static RE_COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->").unwrap());
static RE_BLANK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n\s*\n").unwrap());
static RE_SK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"sk-ant-[a-zA-Z0-9_-]{20,}").unwrap());
static RE_AIZA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"AIzaSy[a-zA-Z0-9_-]{30,}").unwrap());
static RE_JSON_GREEDY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\{.*\}").unwrap());
static RE_JSON_LAZY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\{.*?\}").unwrap());

/// `first4****last4`; 12 karakterden kisaysa `****`.
pub fn mask_key(key: &str) -> String {
    let c: Vec<char> = key.chars().collect();
    if c.len() >= 12 {
        format!("{}****{}", c[..4].iter().collect::<String>(), c[c.len() - 4..].iter().collect::<String>())
    } else {
        "****".into()
    }
}

pub fn sanitize_injection(text: &str) -> String {
    let mut t = text.to_string();
    for re in INJECTION.iter() {
        t = re.replace_all(&t, "[BLOCKED]").into_owned();
    }
    t
}

/// HTML'i modele gondermeden once kisaltir ve temizler.
pub fn trim_html(html: &str) -> String {
    if html.is_empty() {
        return String::new();
    }
    let mut h = RE_HEAD.replace_all(html, "").into_owned();
    h = RE_SCRIPT.replace_all(&h, "").into_owned();
    h = RE_STYLE.replace_all(&h, "").into_owned();
    h = RE_COMMENT.replace_all(&h, "").into_owned();
    h = sanitize_injection(&h);
    h = RE_BLANK.replace_all(&h, "\n").into_owned();
    if h.chars().count() > 60000 {
        h = h.chars().take(60000).collect::<String>() + "\n<!-- ... truncated ... -->";
    }
    h
}

pub struct AiParser {
    key: String,
    model: String,
}

impl AiParser {
    pub fn new(key: &str, model: Option<&str>) -> Self {
        Self { key: key.to_string(), model: model.filter(|m| !m.is_empty()).unwrap_or(DEFAULT_MODEL).to_string() }
    }

    /// Hata iletilerinden anahtari ve bilinen anahtar kaliplarini siler.
    pub fn scrub(&self, text: &str) -> String {
        let mut t = text.to_string();
        if !self.key.is_empty() && t.contains(&self.key) {
            t = t.replace(&self.key, &mask_key(&self.key));
        }
        t = RE_SK.replace_all(&t, "sk-ant-****").into_owned();
        RE_AIZA.replace_all(&t, "AIzaSy****").into_owned()
    }

    fn request(&self, payload: Value, timeout: u64) -> reqwest::RequestBuilder {
        super::client()
            .post(API_URL)
            .header("x-api-key", &self.key)
            .header("anthropic-version", API_VERSION)
            .header("content-type", "application/json")
            .timeout(Duration::from_secs(timeout))
            .json(&payload)
    }

    /// Yanit metni; hata olursa None.
    async fn call(&self, system: &str, user: &str, max_tokens: u32) -> Option<String> {
        let payload = json!({
            "model": self.model, "max_tokens": max_tokens, "system": system,
            "messages": [{"role": "user", "content": user}],
        });
        match self.request(payload, 120).send().await {
            Ok(resp) => {
                if resp.status() != reqwest::StatusCode::OK {
                    let code = resp.status().as_u16();
                    let body = resp.text().await.unwrap_or_default();
                    let head: String = body.chars().take(300).collect();
                    tracing::warn!("AI istegi basarisiz: {}", self.scrub(&format!("HTTP {code}: {head}")));
                    return None;
                }
                let data: Value = resp.json().await.ok()?;
                let first = data.get("content")?.as_array()?.first()?;
                if first.get("type").and_then(Value::as_str) == Some("text") {
                    return first.get("text").and_then(Value::as_str).map(String::from);
                }
                None
            }
            Err(e) => {
                tracing::warn!("AI istegi hatasi: {}", self.scrub(&e.to_string()));
                None
            }
        }
    }

    /// Anahtar gecerli mi: (ok, ileti). Iletiler anahtarsiz.
    pub async fn test_key(&self) -> (bool, String) {
        let payload = json!({
            "model": self.model, "max_tokens": 32,
            "messages": [{"role": "user", "content": "Merhaba, test. Sadece 'OK' yaz."}],
        });
        match self.request(payload, 30).send().await {
            Ok(resp) => {
                let code = resp.status().as_u16();
                if code == 200 {
                    return (true, "OK".into());
                }
                let msg = match resp.json::<Value>().await {
                    Ok(v) => v
                        .pointer("/error/message")
                        .and_then(Value::as_str)
                        .map(String::from)
                        .unwrap_or_else(|| format!("HTTP {code}")),
                    Err(_) => "Expecting value: line 1 column 1 (char 0)".into(),
                };
                (false, self.scrub(&msg))
            }
            Err(e) => (false, self.scrub(&e.to_string())),
        }
    }

    /// Sayfadan ayet verisi cikarir: {ayet_no: SiteVerse} ya da None.
    pub async fn extract_verses(&self, html: &str, sure_no: i64) -> Option<HashMap<i64, SiteVerse>> {
        let trimmed = trim_html(html);
        let system = format!("{EXTRACT_HEAD}{sure_no}{EXTRACT_TAIL}");
        let user = format!("Sure {sure_no} icin asagidaki HTML sayfasindan tum ayetleri cikar:\n\n{trimmed}");
        let text = self.call(&system, &user, MAX_TOKENS).await?;
        parse_extract(&text)
    }

    /// Site adresi degistiyse modelden yenisini ister.
    pub async fn discover_new_url(&self, old_domain: &str, sure_no: i64, slug: &str) -> Option<Value> {
        let user = format!(
            "Eski site: {old_domain}\nSure slug: {slug}\nSure no: {sure_no}\n\nSueleymaniye Vakfi meali sitesinin guncel adresini bul."
        );
        let text = self.call(DISCOVER_SYSTEM, &user, 1024).await?;
        serde_json::from_str(RE_JSON_LAZY.find(&text)?.as_str()).ok()
    }
}

/// Model yanitindan ayet sozlugu (JSON blogu, `verses` anahtari ya da kok nesne).
pub fn parse_extract(text: &str) -> Option<HashMap<i64, SiteVerse>> {
    let data: Value = serde_json::from_str(RE_JSON_GREEDY.find(text)?.as_str()).ok()?;
    let verses = match data.get("verses") {
        Some(v) => v,
        None => &data,
    };
    let mut out = HashMap::new();
    for (k, v) in verses.as_object()? {
        let no = crate::util::py_int(k).ok()?;
        let Some(o) = v.as_object().filter(|o| !o.is_empty()) else { continue };
        let s = |key: &str| o.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        out.insert(
            no,
            SiteVerse {
                ayet: s("ayet"),
                meal: s("meal"),
                dipnot: s("dipnot"),
                has_tefsir: o.get("has_tefsir").is_some_and(crate::auth::truthy),
            },
        );
    }
    Some(out)
}

const EXTRACT_HEAD: &str = r##"Sen bir Kuran ayeti veri cikartma uzmanisin.
Sana bir HTML sayfasi verilecek. Bu sayfa Sueleymaniye Vakfi meali sitesinden alinmistir.
Sayfada Arapca ayet metinleri, Turkce meal cevirileri, dipnotlar ve bazi ayetler icin tefsir bilgileri bulunur.

Gorev: Sayfadaki TUM ayetleri yapilandirilmis JSON olarak cikar.

Cikti formati (sadece JSON, baska bir sey yazma):
{
  "verses": {
    "1": {"ayet": "Arapca metin", "meal": "Turkce ceviri", "dipnot": "dipnot metni veya bos", "has_tefsir": true/false},
    "2": {"ayet": "...", "meal": "...", "dipnot": "...", "has_tefsir": false},
    ...
  }
}

Kurallar:
- ayet: Arapca metin (hareke dahil, oldugu gibi)
- meal: Turkce ceviri (dipnot oncesi kisim)
- dipnot: [*] veya [1*] gibi isaretlerle baslayan aciklama metni. Yoksa bos string.
- has_tefsir: Sayfa basliginda veya yapisinda bu ayet icin tefsir/aciklama olduguna dair isaret varsa true
- Besmele satirini atla (ayet numarasi olmayan ilk giris)
- Sure numarasi: "##;

const EXTRACT_TAIL: &str = "\n- SADECE JSON don, aciklama yazma";

const DISCOVER_SYSTEM: &str = r##"Sen bir web arastirmaci ve URL tespit uzmanisin.
Sana eski bir web sitesi adresi ve sure bilgisi verilecek.
Sueleymaniye Vakfi Kuran meali sitesinin guncel adresini bul.

Cikti formati (sadece JSON):
{"domain": "https://yeni-adres.com", "url_pattern": "{domain}/path/{slug}.htm", "verified": true/false, "notes": "aciklama"}

Eger bulamazsan: {"domain": null, "verified": false, "notes": "sebep"}"##;
