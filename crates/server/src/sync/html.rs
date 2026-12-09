//! Kucuk HTML ayirici: v1'in BeautifulSoup(html.parser) davranisini, sync'in ihtiyaci kadar
//! taklit eder (etiket yigini, get_text, varlik cozumu). Yalniz span.qrHeader, div.qrText,
//! div.trText metinleri cikarilir.

use super::entities::ENTITIES;

const VOID: [&str; 24] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "keygen", "link", "menuitem", "meta", "param",
    "source", "track", "wbr", "basefont", "bgsound", "command", "frame", "image", "isindex", "nextid", "spacer",
];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Header,
    Qr,
    Tr,
}

struct Open {
    name: String,
    slot: Option<(Kind, usize)>,
    start: usize,
}

#[derive(Default)]
pub struct Parts {
    pub headers: Vec<String>,
    pub qr: Vec<String>,
    pub tr: Vec<String>,
}

impl Parts {
    fn list(&mut self, k: Kind) -> &mut Vec<String> {
        match k {
            Kind::Header => &mut self.headers,
            Kind::Qr => &mut self.qr,
            Kind::Tr => &mut self.tr,
        }
    }
}

fn cp1252(b: u32) -> Option<char> {
    let t: [u32; 32] = [
        0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017D, 0,
        0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
    ];
    match b {
        0x80..=0x9f => match t[(b - 0x80) as usize] {
            0 => None,
            c => char::from_u32(c),
        },
        _ => char::from_u32(b),
    }
}

/// `&` ile baslayan konumu cozer: (metin, tuketilen bayt).
fn decode_amp(s: &str) -> (String, usize) {
    let b = s.as_bytes();
    if b.get(1) == Some(&b'#') {
        let (radix, start) = match b.get(2) {
            Some(b'x') | Some(b'X') => (16, 3),
            _ => (10, 2),
        };
        let mut end = start;
        while end < b.len() && (b[end] as char).is_digit(radix) {
            end += 1;
        }
        let next = b.get(end).copied();
        let bad_next = next.is_some_and(|c| (c as char).is_ascii_hexdigit());
        if end > start && !bad_next {
            let consumed = end + usize::from(next == Some(b';'));
            let n = u32::from_str_radix(&s[start..end], radix).unwrap_or(u32::MAX);
            let ch = if n < 256 { cp1252(n) } else { None }.or_else(|| char::from_u32(n)).unwrap_or('\u{fffd}');
            return (ch.to_string(), consumed);
        }
        return ("&".into(), 1);
    }
    if b.get(1).is_some_and(|c| c.is_ascii_alphabetic()) {
        let mut end = 2;
        while end < b.len() && (b[end].is_ascii_alphanumeric() || b[end] == b'-' || b[end] == b'.') {
            end += 1;
        }
        if end < b.len() {
            let name = &s[1..end];
            let consumed = end + usize::from(b[end] == b';');
            let text = match ENTITIES.binary_search_by(|(n, _)| (*n).cmp(name)) {
                Ok(i) => char::from_u32(ENTITIES[i].1).map(String::from).unwrap_or_default(),
                Err(_) => format!("&{name}"),
            };
            return (text, consumed);
        }
    }
    ("&".into(), 1)
}

fn find_ci(hay: &str, needle: &str, from: usize) -> Option<usize> {
    let h = hay.as_bytes();
    let n = needle.as_bytes();
    if h.len() < n.len() {
        return None;
    }
    (from..=h.len() - n.len()).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
}

/// Etiket govdesi (`<` sonrasi): ad, sinif listesi, kendini kapatan mi, `>` sonrasi konum.
fn parse_start(s: &str, from: usize) -> (String, Option<String>, bool, usize) {
    let b = s.as_bytes();
    let mut i = from;
    while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'/' && b[i] != b'>' {
        i += 1;
    }
    let name = s[from..i].to_ascii_lowercase();
    let mut class = None;
    let mut selfclose = false;
    while i < b.len() {
        match b[i] {
            b'>' => return (name, class, selfclose, i + 1),
            b'/' => {
                selfclose = b.get(i + 1) == Some(&b'>');
                i += 1;
            }
            c if c.is_ascii_whitespace() => i += 1,
            _ => {
                let ks = i;
                while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
                    i += 1;
                }
                let key = s[ks..i].to_ascii_lowercase();
                let mut j = i;
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                let mut val = String::new();
                if b.get(j) == Some(&b'=') {
                    j += 1;
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    match b.get(j) {
                        Some(&q) if q == b'"' || q == b'\'' => {
                            let vs = j + 1;
                            let ve = s[vs..].find(q as char).map(|p| vs + p).unwrap_or(b.len());
                            val = s[vs..ve].to_string();
                            j = (ve + 1).min(b.len());
                        }
                        _ => {
                            let vs = j;
                            while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' {
                                j += 1;
                            }
                            val = s[vs..j].to_string();
                        }
                    }
                    i = j;
                }
                if key == "class" {
                    class = Some(val);
                }
            }
        }
    }
    (name, class, selfclose, b.len())
}

pub fn extract(html: &str) -> Parts {
    let b = html.as_bytes();
    let mut parts = Parts::default();
    let mut text = String::new();
    // Bekleyen metin dugumu: etiket sinirinda bosluk-only ise BeautifulSoup gibi "\n" ya da " " olur.
    let mut pending = String::new();
    let mut stack: Vec<Open> = Vec::new();
    let mut i = 0;

    fn flush(pending: &mut String, text: &mut String, stack: &[Open]) {
        if pending.is_empty() {
            return;
        }
        let keep = stack.iter().any(|o| o.name == "pre" || o.name == "textarea");
        if !keep && pending.chars().all(|c| matches!(c, ' ' | '\n' | '\t' | '\x0c' | '\r')) {
            text.push_str(if pending.contains('\n') { "\n" } else { " " });
        } else {
            text.push_str(pending);
        }
        pending.clear();
    }

    fn pop_to(stack: &mut Vec<Open>, name: &str, text: &str, parts: &mut Parts) {
        let Some(pos) = stack.iter().rposition(|o| o.name == name) else { return };
        while stack.len() > pos {
            let o = stack.pop().unwrap();
            if let Some((k, idx)) = o.slot {
                parts.list(k)[idx] = text[o.start..].to_string();
            }
        }
    }

    while i < b.len() {
        let c = b[i];
        if c == b'<' {
            let rest = &html[i..];
            if rest.starts_with("<!--") {
                flush(&mut pending, &mut text, &stack);
                i = html[i + 4..].find("-->").map(|p| i + 4 + p + 3).unwrap_or(b.len());
                continue;
            }
            if rest.starts_with("<!") || rest.starts_with("<?") {
                flush(&mut pending, &mut text, &stack);
                i = html[i..].find('>').map(|p| i + p + 1).unwrap_or(b.len());
                continue;
            }
            if rest.starts_with("</") {
                flush(&mut pending, &mut text, &stack);
                if b.get(i + 2).is_some_and(|c| c.is_ascii_alphabetic()) {
                    let end = html[i..].find('>').map(|p| i + p).unwrap_or(b.len());
                    let name: String = html[i + 2..end]
                        .chars()
                        .take_while(|c| !c.is_whitespace() && *c != '/')
                        .collect::<String>()
                        .to_ascii_lowercase();
                    pop_to(&mut stack, &name, &text, &mut parts);
                    i = (end + 1).min(b.len());
                } else {
                    i = html[i..].find('>').map(|p| i + p + 1).unwrap_or(b.len());
                }
                continue;
            }
            if b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) {
                flush(&mut pending, &mut text, &stack);
                let (name, class, selfclose, next) = parse_start(html, i + 1);
                i = next;
                let kind = class.as_deref().and_then(|cl| {
                    let has = |w: &str| cl.split_whitespace().any(|t| t == w);
                    match name.as_str() {
                        "span" if has("qrHeader") => Some(Kind::Header),
                        "div" if has("qrText") => Some(Kind::Qr),
                        "div" if has("trText") => Some(Kind::Tr),
                        _ => None,
                    }
                });
                let slot = kind.map(|k| {
                    let l = parts.list(k);
                    l.push(String::new());
                    (k, l.len() - 1)
                });
                stack.push(Open { name: name.clone(), slot, start: text.len() });
                if selfclose || VOID.contains(&name.as_str()) {
                    pop_to(&mut stack, &name, &text, &mut parts);
                } else if name == "script" || name == "style" {
                    let close = format!("</{name}");
                    i = find_ci(html, &close, i).unwrap_or(b.len());
                }
                continue;
            }
            pending.push('<');
            i += 1;
        } else if c == b'&' {
            let (t, n) = decode_amp(&html[i..]);
            pending.push_str(&t);
            i += n;
        } else {
            let end = html[i..].find(['<', '&']).map(|p| i + p).unwrap_or(b.len());
            pending.push_str(&html[i..end]);
            i = end;
        }
    }
    flush(&mut pending, &mut text, &stack);
    while let Some(o) = stack.pop() {
        if let Some((k, idx)) = o.slot {
            parts.list(k)[idx] = text[o.start..].to_string();
        }
    }
    parts
}
