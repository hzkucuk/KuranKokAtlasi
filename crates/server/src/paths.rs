//! Kullanici veri klasoru ve dosya yollari (v1 ile ayni yerler).
//!
//! Windows: %APPDATA%\KuranKokAtlasi. Eski adla kurulmus surumun klasoru
//! (%APPDATA%\SemantikGalaksi) ilk acilista yeni ada tasinir; tasinamazsa eskisiyle
//! devam edilir, veri kaybolmaz.

use std::path::{Path, PathBuf};

pub const APP_DIR_NAME: &str = "KuranKokAtlasi";
pub const LEGACY_DIR_NAME: &str = "SemantikGalaksi";

#[derive(Debug, Clone)]
pub struct AppPaths {
    /// Yazilabilir kullanici verisi.
    pub data_dir: PathBuf,
    /// Statik arayuz dosyalari (Frontend/).
    pub web_root: PathBuf,
}

impl AppPaths {
    pub fn new(data_dir: PathBuf, web_root: PathBuf) -> Self {
        Self { data_dir, web_root }
    }

    pub fn config_file(&self) -> PathBuf {
        self.data_dir.join("config.json")
    }
    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("quran.db")
    }
    pub fn webview_dir(&self) -> PathBuf {
        self.data_dir.join("webview_data")
    }
    pub fn users_file(&self) -> PathBuf {
        self.webview_dir().join("users.json")
    }
    pub fn keys_file(&self) -> PathBuf {
        self.webview_dir().join(".api_keys")
    }
    pub fn notes_dir(&self) -> PathBuf {
        self.data_dir.join("notes")
    }
    pub fn datasets_dir(&self) -> PathBuf {
        self.data_dir.join("datasets")
    }
    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }
    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }

    /// Ilk kurulum: veritabani kullanici klasorunde yoksa paketle gelen kopyadan alinir.
    pub fn ensure_db(&self, bundled_db: Option<&Path>) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.data_dir)?;
        let db = self.db_path();
        if !db.exists() {
            if let Some(src) = bundled_db.filter(|p| p.is_file()) {
                std::fs::copy(src, &db)?;
            }
        }
        Ok(())
    }
}

/// Platformun kullanici veri koku (Windows: %APPDATA%).
fn platform_base() -> PathBuf {
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("APPDATA") {
            return PathBuf::from(a);
        }
    }
    dirs::data_dir().unwrap_or_else(|| dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")))
}

/// Varsayilan veri klasoru; eski adli klasor varsa yeni ada tasir.
/// `KKA_DATA_DIR` ortam degiskeni verilirse o klasor kullanilir (gelistirme, deneme).
pub fn default_data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("KKA_DATA_DIR") {
        let d = PathBuf::from(d);
        let _ = std::fs::create_dir_all(&d);
        return d;
    }
    resolve_data_dir(&platform_base())
}

pub fn resolve_data_dir(base: &Path) -> PathBuf {
    let new = base.join(APP_DIR_NAME);
    let old = base.join(LEGACY_DIR_NAME);
    if !new.exists() && old.is_dir() {
        if std::fs::rename(&old, &new).is_err() {
            return old; // baska bir surec kullaniyor olabilir: eskisiyle devam
        }
    } else if new.exists() && old.is_dir() {
        tracing::warn!(eski = %old.display(), "Eski veri klasoru de var; yenisi kullaniliyor");
    }
    let _ = std::fs::create_dir_all(&new);
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_folder_is_renamed() {
        let t = tempfile::tempdir().unwrap();
        let old = t.path().join(LEGACY_DIR_NAME).join("notes");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("admin.json"), "{}").unwrap();
        let d = resolve_data_dir(t.path());
        assert_eq!(d, t.path().join(APP_DIR_NAME));
        assert!(d.join("notes/admin.json").exists());
        assert!(!t.path().join(LEGACY_DIR_NAME).exists());
    }

    #[test]
    fn new_folder_wins() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join(APP_DIR_NAME)).unwrap();
        std::fs::create_dir_all(t.path().join(LEGACY_DIR_NAME)).unwrap();
        assert_eq!(resolve_data_dir(t.path()), t.path().join(APP_DIR_NAME));
        assert!(t.path().join(LEGACY_DIR_NAME).exists());
    }

    #[test]
    fn bundled_db_copied_once() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("bundled.db");
        std::fs::write(&src, b"ilk").unwrap();
        let p = AppPaths::new(t.path().join("data"), t.path().join("web"));
        p.ensure_db(Some(&src)).unwrap();
        std::fs::write(p.db_path(), b"kullanici").unwrap();
        p.ensure_db(Some(&src)).unwrap();
        assert_eq!(std::fs::read(p.db_path()).unwrap(), b"kullanici");
    }
}
