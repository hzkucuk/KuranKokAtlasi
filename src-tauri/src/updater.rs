//! Otomatik guncelleme (v1 updater.py karsiligi).
//!
//! Acilistan 5 sn sonra GitHub'daki son surume bakilir. Kurulu paketle ayni turdeki
//! (server/client) MSI ve surumdeki SHA256SUMS.txt ozeti bulunursa pencerede bildirim
//! gosterilir. "Guncelle": kullanici verisi ZIP yedegi -> MSI indirilir -> SHA-256
//! dogrulanir -> msiexec baslatilir -> uygulama kapanir. Adres sayfadan alinmaz.

use kka_server::{config::RunMode, paths::AppPaths};
use parking_lot::Mutex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

const REPOS: [&str; 2] = ["hzkucuk/KuranKokAtlasi", "hzkucuk/SemantikGalaksi"];
const API_URL: &str = "https://api.github.com/repos/hzkucuk/KuranKokAtlasi/releases/latest";
const CHECKSUMS_ASSET: &str = "SHA256SUMS.txt";
const MAX_MSI_BYTES: u64 = 500 * 1024 * 1024;
const UA: &str = "KuranKokAtlasi-Updater";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct Update {
    pub latest: String,
    pub msi_url: String,
    pub msi_name: String,
    pub msi_size: u64,
    pub sha256: String,
}

/// Dogrulanmis bekleyen guncelleme (do_update yalniz bunu kurar).
pub static PENDING: Mutex<Option<Update>> = Mutex::new(None);

fn parse_version(v: &str) -> (u64, u64, u64) {
    let p: Vec<u64> = v.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    if p.len() != 3 {
        return (0, 0, 0);
    }
    (p[0], p[1], p[2])
}

/// `KuranKokAtlasi-X.Y.Z-(server|client)-win64.msi`
fn msi_name_ok(name: &str, mode: &str) -> bool {
    let Some(rest) = name.strip_prefix("KuranKokAtlasi-") else { return false };
    let Some(rest) = rest.strip_suffix(&format!("-{mode}-win64.msi")) else { return false };
    let parts: Vec<&str> = rest.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

fn url_ok(url: &str) -> bool {
    REPOS.iter().any(|r| url.starts_with(&format!("https://github.com/{r}/releases/download/")))
}

fn parse_checksums(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let parts: Vec<&str> = l.split_whitespace().collect();
            match parts.as_slice() {
                [h, n] if h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()) => {
                    Some((n.trim_start_matches('*').to_string(), h.to_lowercase()))
                }
                _ => None,
            }
        })
        .collect()
}

fn client() -> reqwest::Result<reqwest::Client> {
    // Toplam sure siniri yok (yavas baglantida buyuk MSI de insin); baglanti ve okuma ayri sinirli.
    reqwest::Client::builder()
        .user_agent(UA)
        .connect_timeout(std::time::Duration::from_secs(30))
        .read_timeout(std::time::Duration::from_secs(60))
        .build()
}

pub async fn check(mode: RunMode) -> Result<Option<Update>, String> {
    let mode = if mode == RunMode::Client { "client" } else { "server" };
    let c = client().map_err(|e| e.to_string())?;
    let rel: Value = c
        .get(API_URL)
        .header("Accept", "application/vnd.github.v3+json")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let latest = rel["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    if parse_version(&latest) <= parse_version(CURRENT) {
        return Ok(None);
    }
    let assets = rel["assets"].as_array().cloned().unwrap_or_default();
    let name_of = |a: &Value| a["name"].as_str().unwrap_or("").to_string();
    let msi = assets.iter().find(|a| msi_name_ok(&name_of(a), mode)).ok_or("Surumde uygun MSI yok")?;
    let sums = assets.iter().find(|a| name_of(a) == CHECKSUMS_ASSET).ok_or("Surumde SHA256SUMS.txt yok")?;
    let msi_url = msi["browser_download_url"].as_str().unwrap_or("").to_string();
    let sums_url = sums["browser_download_url"].as_str().unwrap_or("").to_string();
    if !url_ok(&msi_url) || !url_ok(&sums_url) {
        return Err("Beklenmeyen indirme adresi".into());
    }
    let text = c.get(&sums_url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())?;
    let msi_name = name_of(msi);
    let sha256 = parse_checksums(&text).into_iter().find(|(n, _)| *n == msi_name).map(|(_, h)| h).ok_or("MSI icin SHA-256 ozeti bulunamadi")?;
    Ok(Some(Update { latest, msi_url, msi_size: msi["size"].as_u64().unwrap_or(0), msi_name, sha256 }))
}

// ---------------------------------------------------------------- yedek

fn add_dir(zip: &mut zip::ZipWriter<std::fs::File>, base: &Path, dir: &Path) -> std::io::Result<()> {
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            add_dir(zip, base, &p)?;
        } else if let Ok(bytes) = std::fs::read(&p) {
            let rel = p.strip_prefix(base).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            zip.start_file(rel, opts)?;
            zip.write_all(&bytes)?;
        }
    }
    Ok(())
}

/// Kullanici verisini backups/SGX_v<surum>_<zaman>.zip olarak yedekler; en fazla 5 yedek.
pub fn create_backup(paths: &AppPaths) -> std::io::Result<PathBuf> {
    let dir = paths.backups_dir();
    std::fs::create_dir_all(&dir)?;
    let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let zip_path = dir.join(format!("SGX_v{CURRENT}_{ts}.zip"));
    let base = &paths.data_dir;
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&zip_path)?);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for item in ["webview_data", "notes", "config.json", "datasets", "locales", "quran.db"] {
        let p = base.join(item);
        if item == "quran.db" && p.is_file() {
            let tmp = std::env::temp_dir().join(format!("kka_bak_{}.db", std::process::id()));
            kka_server::db::snapshot(&p, &tmp).map_err(std::io::Error::other)?;
            let bytes = std::fs::read(&tmp);
            let _ = std::fs::remove_file(&tmp);
            zip.start_file(item, opts)?;
            zip.write_all(&bytes?)?;
        } else if p.is_file() {
            zip.start_file(item, opts)?;
            zip.write_all(&std::fs::read(&p)?)?;
        } else if p.is_dir() {
            add_dir(&mut zip, base, &p)?;
        }
    }
    zip.start_file("VERSION", opts)?;
    zip.write_all(CURRENT.as_bytes())?;
    zip.finish()?;
    let mut olds: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "zip"))
        .collect();
    olds.sort();
    while olds.len() > 5 {
        let _ = std::fs::remove_file(olds.remove(0));
    }
    Ok(zip_path)
}

// ---------------------------------------------------------------- indir + kur

pub async fn download_and_install(paths: &AppPaths, u: &Update) -> Result<(), String> {
    if !url_ok(&u.msi_url) || !(msi_name_ok(&u.msi_name, "server") || msi_name_ok(&u.msi_name, "client")) {
        return Err("Gecersiz guncelleme kaynagi".into());
    }
    let p2 = paths.clone();
    tokio::task::spawn_blocking(move || create_backup(&p2)).await.map_err(|e| e.to_string())?.map_err(|e| format!("Yedek alinamadi: {e}"))?;
    let dir = std::env::temp_dir().join(format!("kka_update_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let msi_path = dir.join(&u.msi_name);
    let mut resp = client().map_err(|e| e.to_string())?.get(&u.msi_url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
    let mut f = std::fs::File::create(&msi_path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut total = 0u64;
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        total += chunk.len() as u64;
        if total > MAX_MSI_BYTES {
            let _ = std::fs::remove_dir_all(&dir);
            return Err("MSI beklenenden buyuk".into());
        }
        h.update(&chunk);
        f.write_all(&chunk).map_err(|e| e.to_string())?;
    }
    drop(f);
    if hex::encode(h.finalize()) != u.sha256 {
        let _ = std::fs::remove_dir_all(&dir);
        return Err("MSI SHA-256 ozeti uyusmuyor, kurulum iptal edildi".into());
    }
    launch_msi(&msi_path)
}

#[cfg(windows)]
fn launch_msi(msi: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let sys = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    std::process::Command::new(sys.join("System32").join("msiexec.exe"))
        .arg("/i")
        .arg(msi)
        .args(["/passive", "/norestart"])
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn launch_msi(_msi: &Path) -> Result<(), String> {
    Err("MSI kurulumu yalniz Windows'ta".into())
}

/// v1'deki bildirim kutusu (ayni gorunum, ayni dugmeler).
pub fn toast_js(u: &Update) -> String {
    let d = json!({"name": u.msi_name, "current": CURRENT, "latest": u.latest, "size": u.msi_size});
    format!(
        r#"(function() {{
    var d = {d};
    window._sgxUpdate = d;
    var c = document.getElementById('toast-container');
    if (!c || document.getElementById('update-toast')) return;
    var t = document.createElement('div');
    t.id = 'update-toast';
    t.style.cssText = 'pointer-events:auto;background:rgba(0,15,30,0.97);border:1px solid #22c55e;border-radius:16px;padding:18px 22px;min-width:300px;backdrop-filter:blur(20px);box-shadow:0 20px 60px rgba(0,0,0,0.7);';
    var sizeMB = d.size > 0 ? ' · ' + (d.size / 1024 / 1024).toFixed(1) + ' MB' : '';
    var h = document.createElement('div');
    h.style.cssText = 'display:flex;align-items:center;gap:10px;margin-bottom:12px;';
    h.innerHTML = '<span style="font-size:22px">🚀</span><div><div style="font-size:11px;font-weight:900;color:#22c55e;text-transform:uppercase;letter-spacing:0.12em">Güncelleme Mevcut</div><div style="font-size:10px;color:#64748b;margin-top:2px">v' + d.current + ' → v' + d.latest + sizeMB + '</div></div>';
    t.appendChild(h);
    var btns = document.createElement('div');
    btns.style.cssText = 'display:flex;gap:8px;';
    var ubtn = document.createElement('button');
    ubtn.textContent = 'Güncelle';
    ubtn.style.cssText = 'flex:1;padding:8px 12px;border-radius:10px;border:1px solid #22c55e;background:rgba(34,197,94,0.15);color:#22c55e;font-size:11px;font-weight:700;cursor:pointer;';
    ubtn.onclick = function() {{ ubtn.textContent = '⏳ İndiriliyor...'; ubtn.disabled = true; window.pywebview.api.do_update().then(function(r) {{ if (r && r.error) {{ ubtn.textContent = 'Hata: ' + r.error; }} }}); }};
    btns.appendChild(ubtn);
    var dbtn = document.createElement('button');
    dbtn.textContent = 'Sonra';
    dbtn.style.cssText = 'padding:8px 12px;border-radius:10px;border:1px solid rgba(255,255,255,0.1);background:rgba(255,255,255,0.05);color:#64748b;font-size:11px;cursor:pointer;';
    dbtn.onclick = function() {{ t.remove(); }};
    btns.appendChild(dbtn);
    t.appendChild(btns);
    c.appendChild(t);
}})();"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_versions_sums() {
        assert!(msi_name_ok("KuranKokAtlasi-2.0.1-server-win64.msi", "server"));
        assert!(!msi_name_ok("KuranKokAtlasi-2.0.1-client-win64.msi", "server"));
        assert!(!msi_name_ok("KuranKokAtlasi-Server-2.0.1-win64.msi", "server"));
        assert!(parse_version("2.0.1") > parse_version("2.0.0"));
        assert!(parse_version("1.5.3") < parse_version(CURRENT));
        assert!(url_ok("https://github.com/hzkucuk/KuranKokAtlasi/releases/download/v2.0.1/x.msi"));
        assert!(!url_ok("https://evil.example/hzkucuk/KuranKokAtlasi/releases/download/x.msi"));
        let s = parse_checksums(&format!("{}  KuranKokAtlasi-2.0.1-server-win64.msi\nbozuk satir\n", "A".repeat(64)));
        assert_eq!(s, vec![("KuranKokAtlasi-2.0.1-server-win64.msi".to_string(), "a".repeat(64))]);
    }
}
