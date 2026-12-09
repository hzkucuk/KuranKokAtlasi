//! Gunluk.
//!
//! - logs/{system,auth,crud}.log: v1 ile ayni satir bicimi
//!   `2026-12-09 23:53:30 | AUTH | INFO    | Giris basarili | user=x ip=y` (5 MB x 5 doner).
//!   Hedefi "auth" ya da "crud" olan olaylar o dosyaya, uygulamanin digerleri system'e yazilir.
//!   /api/logs bu dosyalari okur.
//! - Standart hata: gelistirme icin her sey. Seviye `RUST_LOG` ile degisir (varsayilan info).

use parking_lot::Mutex;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::{fmt, layer::Context, prelude::*, EnvFilter, Layer};

const MAX_BYTES: u64 = 5 * 1024 * 1024;
const BACKUPS: u32 = 5;
pub const CATEGORIES: [&str; 3] = ["system", "auth", "crud"];

struct Sink {
    path: PathBuf,
    file: Option<File>,
}

impl Sink {
    fn write(&mut self, line: &str) {
        if self.file.is_none() {
            self.file = OpenOptions::new().create(true).append(true).open(&self.path).ok();
        }
        let Some(f) = self.file.as_mut() else { return };
        let _ = f.write_all(line.as_bytes());
        if f.metadata().map(|m| m.len() >= MAX_BYTES).unwrap_or(false) {
            self.file = None;
            for i in (1..BACKUPS).rev() {
                let _ = std::fs::rename(self.path.with_extension(format!("log.{i}")), self.path.with_extension(format!("log.{}", i + 1)));
            }
            let _ = std::fs::rename(&self.path, self.path.with_extension("log.1"));
        }
    }
}

struct CategoryLayer {
    sinks: Mutex<[Sink; 3]>,
}

#[derive(Default)]
struct Fields {
    message: String,
    kv: String,
}

impl Visit for Fields {
    fn record_str(&mut self, f: &Field, v: &str) {
        if f.name() == "message" {
            self.message = v.to_string();
        } else {
            let _ = write!(self.kv, " {}={}", f.name(), v);
        }
    }
    fn record_debug(&mut self, f: &Field, v: &dyn std::fmt::Debug) {
        if f.name() == "message" {
            self.message = format!("{v:?}");
        } else {
            let _ = write!(self.kv, " {}={:?}", f.name(), v);
        }
    }
}

fn category(target: &str) -> Option<usize> {
    match target {
        "auth" => Some(1),
        "crud" => Some(2),
        t if t.starts_with("kka_server") || t.starts_with("kuran_kok_atlasi") || t == "system" => Some(0),
        _ => None,
    }
}

impl<S: Subscriber> Layer<S> for CategoryLayer {
    fn on_event(&self, ev: &Event<'_>, _: Context<'_, S>) {
        let meta = ev.metadata();
        if *meta.level() > Level::INFO {
            return;
        }
        let Some(idx) = category(meta.target()) else { return };
        let mut f = Fields::default();
        ev.record(&mut f);
        let level = match *meta.level() {
            Level::ERROR => "ERROR",
            Level::WARN => "WARNING",
            _ => "INFO",
        };
        let mut line = format!(
            "{} | {} | {:<7} | {}",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            CATEGORIES[idx].to_uppercase(),
            level,
            f.message
        );
        if !f.kv.is_empty() {
            line.push_str(" |");
            line.push_str(&f.kv);
        }
        line.push('\n');
        self.sinks.lock()[idx].write(&line);
    }
}

/// Donen deger program boyunca tutulur (ileride arabellekli yaziciya gecilirse diye).
pub fn init(logs_dir: &Path) -> Option<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let cat = std::fs::create_dir_all(logs_dir).ok().map(|()| CategoryLayer {
        sinks: Mutex::new(CATEGORIES.map(|c| Sink { path: logs_dir.join(format!("{c}.log")), file: None })),
    });
    let ok = cat.is_some();
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(cat)
        .with(fmt::layer().with_writer(std::io::stderr))
        .try_init();
    ok.then_some(())
}

/// v1 `read_logs`: her dosyanin son limit*2 satiri, zamana gore azalan, ilk `limit`.
pub fn read_logs(logs_dir: &Path, category: &str, limit: usize, level: Option<&str>) -> Vec<serde_json::Value> {
    let targets: Vec<&str> = match category {
        "all" => CATEGORIES.to_vec(),
        c if CATEGORIES.contains(&c) => vec![c],
        _ => return vec![],
    };
    let mut out = Vec::new();
    for t in targets {
        let Ok(text) = std::fs::read_to_string(logs_dir.join(format!("{t}.log"))) else { continue };
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(limit * 2);
        for line in &lines[start..] {
            let line = line.trim();
            let parts: Vec<&str> = line.splitn(4, " | ").collect();
            if parts.len() < 4 {
                continue;
            }
            if level.is_some_and(|l| parts[2].trim() != l) {
                continue;
            }
            out.push(serde_json::json!({
                "timestamp": parts[0].trim(), "category": parts[1].trim(),
                "level": parts[2].trim(), "message": parts[3].trim(),
            }));
        }
    }
    // Kararli siralama: esitlerde dosya sirasi korunur (v1 gibi).
    out.sort_by(|a, b| b["timestamp"].as_str().cmp(&a["timestamp"].as_str()));
    out.truncate(limit);
    out
}
