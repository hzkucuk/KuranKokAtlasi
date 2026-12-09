//! SQLite erisimi (v1 db.py + db_schema.py karsiligi).
//!
//! - Baglanti havuzu: her istek havuzdan bir baglanti alir, bitince geri verir.
//! - Ayarlar v1 ile ayni: busy_timeout 10 sn, foreign_keys, WAL.
//! - Tam veri / kok sozlugu onbellegi: PRAGMA data_version (hic yazmayan gozcu
//!   baglantida) degismedikce JSON baytlari yeniden uretilmez.

pub mod migrations;
pub mod read;
pub mod write;

use parking_lot::Mutex;
use rusqlite::{Connection, OpenFlags};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const SCHEMA_SQL: &str = include_str!("schema.sql");
const POOL_MAX: usize = 8;

/// Ad -> (data_version, JSON baytlari).
type Cache = HashMap<&'static str, (i64, Cached)>;

/// Onbellekteki yanit: ham JSON ve (varsa) gzip hali; kopyalamak ucuzdur.
#[derive(Clone)]
pub struct Cached {
    pub raw: axum::body::Bytes,
    pub gz: Option<axum::body::Bytes>,
}

pub type DbResult<T> = Result<T, rusqlite::Error>;

pub struct Db {
    path: PathBuf,
    pool: Mutex<Vec<Connection>>,
    watcher: Mutex<Option<Connection>>,
    cache: Mutex<Cache>,
}

fn open(path: &Path) -> DbResult<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")?;
    Ok(conn)
}

impl Db {
    /// Veritabanini acar ve semayi/gocleri uygular (v1 init_db).
    pub fn open(path: impl Into<PathBuf>) -> DbResult<Self> {
        let path = path.into();
        let conn = open(&path)?;
        init_schema(&conn)?;
        Ok(Self { path, pool: Mutex::new(vec![conn]), watcher: Mutex::new(None), cache: Mutex::new(HashMap::new()) })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Havuzdan bir baglantiyla `f`'yi calistirir (bloklayan is; spawn_blocking icinden cagrilmali).
    pub fn with<R>(&self, f: impl FnOnce(&Connection) -> DbResult<R>) -> DbResult<R> {
        let conn = match self.pool.lock().pop() {
            Some(c) => c,
            None => open(&self.path)?,
        };
        let out = f(&conn);
        // Yarim kalmis bir islem havuza donmesin.
        if !conn.is_autocommit() {
            let _ = conn.execute_batch("ROLLBACK");
        }
        let mut pool = self.pool.lock();
        if pool.len() < POOL_MAX {
            pool.push(conn);
        }
        out
    }

    /// Islem icinde calistirir: hata olursa geri alinir.
    pub fn tx<R>(&self, f: impl FnOnce(&Connection) -> DbResult<R>) -> DbResult<R> {
        self.with(|c| {
            c.execute_batch("BEGIN IMMEDIATE")?;
            match f(c) {
                Ok(v) => {
                    c.execute_batch("COMMIT")?;
                    Ok(v)
                }
                Err(e) => {
                    let _ = c.execute_batch("ROLLBACK");
                    Err(e)
                }
            }
        })
    }

    fn data_version(&self) -> DbResult<i64> {
        let mut w = self.watcher.lock();
        if w.is_none() {
            *w = Some(open(&self.path)?);
        }
        w.as_ref().unwrap().query_row("PRAGMA data_version", [], |r| r.get(0))
    }

    /// Ayni veritabani durumu icin JSON'u (ve gzip halini) bir kez uretir.
    pub fn cached_json(
        &self,
        name: &'static str,
        build: impl FnOnce(&Connection) -> DbResult<serde_json::Value>,
    ) -> DbResult<Cached> {
        // Once havuz baglantisi (ilk acilista sema yazabilir), sonra imza.
        let sig = self.data_version()?;
        if let Some((s, c)) = self.cache.lock().get(name) {
            if *s == sig {
                return Ok(c.clone());
            }
        }
        let value = self.with(build)?;
        let raw = serde_json::to_vec(&value).unwrap_or_default();
        let gz = crate::http::gzip(&raw);
        let c = Cached { raw: raw.into(), gz: gz.map(Into::into) };
        self.cache.lock().insert(name, (sig, c.clone()));
        Ok(c)
    }

    /// Bu surecteki bir yazmadan sonra onbellegi hemen bosaltir (data_version
    /// yalniz BASKA baglantilarin yazmasinda artar; havuz baglantilari ayri oldugu
    /// icin genelde gerekmez, yine de ucuz bir guvence).
    pub fn invalidate(&self) {
        self.cache.lock().clear();
    }

    /// Tutarli anlik yedek (sqlite yedek API'si). Hata olursa yarim dosya silinir.
    pub fn backup_to(&self, dest: &Path) -> DbResult<()> {
        let res = self.with(|src| {
            let mut dst = Connection::open(dest)?;
            let b = rusqlite::backup::Backup::new(src, &mut dst)?;
            b.run_to_completion(256, std::time::Duration::from_millis(0), None)
        });
        if res.is_err() {
            let _ = std::fs::remove_file(dest);
        }
        res
    }
}

/// Acik bir Db olmadan (ornegin guncelleme yedegi) tutarli anlik kopya.
pub fn snapshot(src: &Path, dest: &Path) -> DbResult<()> {
    let res = (|| {
        let s = open(src)?;
        let mut d = Connection::open(dest)?;
        let b = rusqlite::backup::Backup::new(&s, &mut d)?;
        b.run_to_completion(256, std::time::Duration::from_millis(0), None)?;
        Ok(())
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    res
}

fn init_schema(conn: &Connection) -> DbResult<()> {
    conn.execute_batch(SCHEMA_SQL)?;
    // Goc: local_overrides sutunu yoksa ekle
    let has_col: bool = conn
        .prepare("PRAGMA table_info(verses)")?
        .query_map([], |r| r.get::<_, String>(1))?
        .filter_map(Result::ok)
        .any(|c| c == "local_overrides");
    if !has_col {
        conn.execute("ALTER TABLE verses ADD COLUMN local_overrides TEXT DEFAULT NULL", [])?;
    }
    // Goc (v1.5.1): yeni arayuz metinleri ve uygulamanin yeni adi
    let mut ins = conn.prepare("INSERT OR IGNORE INTO ui_translations (lang, key, value) VALUES (?, ?, ?)")?;
    for (lang, key, value) in migrations::UI_SEEDS {
        ins.execute((lang, key, value))?;
    }
    let mut upd = conn.prepare("UPDATE ui_translations SET value = ? WHERE lang = ? AND key = ? AND value = ?")?;
    for (lang, key, old, new) in migrations::UI_RENAMES {
        upd.execute((new, lang, key, old))?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod testutil {
    use super::*;

    /// Depodaki quran.db'nin gecici bir kopyasi (gercek dosyaya yazilmaz).
    pub fn repo_db_copy() -> (tempfile::TempDir, Db) {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../DataEngine/quran.db");
        let dir = tempfile::tempdir().unwrap();
        let dst = dir.path().join("quran.db");
        std::fs::copy(src, &dst).unwrap();
        let db = Db::open(&dst).unwrap();
        (dir, db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_db_gets_schema_and_seeds() {
        let d = tempfile::tempdir().unwrap();
        let db = Db::open(d.path().join("q.db")).unwrap();
        let n: i64 = db.with(|c| c.query_row("SELECT COUNT(*) FROM ui_translations WHERE key='auth.mustChangePassword'", [], |r| r.get(0))).unwrap();
        assert_eq!(n, 4);
    }

    #[test]
    fn cache_sees_other_connection_writes() {
        let (_d, db) = testutil::repo_db_copy();
        let mut calls = 0;
        let a = db.cached_json("t", |_| { calls += 1; Ok(serde_json::json!(1)) }).unwrap();
        let b = db.cached_json("t", |_| { calls += 1; Ok(serde_json::json!(2)) }).unwrap();
        assert_eq!(a.raw, b.raw);
        let other = Connection::open(db.path()).unwrap();
        other.execute_batch("CREATE TABLE IF NOT EXISTS _t(x); INSERT INTO _t VALUES (1);").unwrap();
        let c = db.cached_json("t", |_| Ok(serde_json::json!(3))).unwrap();
        assert_eq!(&c.raw[..], b"3");
        assert_eq!(calls, 1);
    }
}
