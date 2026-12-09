//! Ekransiz sunucu: pencere olmadan calistirir (testler, uyum betigi, ileride ag sunucusu).
//!
//!   kka-server [--data-dir DIR] [--web-root DIR] [--bundled-db FILE] [--port N] [--host H]

use kka_server::{config::Config, paths, AppState};
use std::path::PathBuf;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let data_dir = arg(&args, "--data-dir").map(PathBuf::from).unwrap_or_else(paths::default_data_dir);
    let _log = kka_server::logging::init(&data_dir.join("logs"));
    let web_root = arg(&args, "--web-root").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("Frontend"));
    let p = paths::AppPaths::new(data_dir, web_root);
    p.ensure_db(arg(&args, "--bundled-db").map(PathBuf::from).as_deref())?;
    let cfg = Config::load(&p.config_file(), &args);
    let st = AppState::new(cfg, p);
    let listener = kka_server::bind(&st).await?;
    tracing::info!(addr = %listener.local_addr()?, veri = %st.paths.data_dir.display(), "Sunucu hazir");
    kka_server::serve(listener, st).await?;
    Ok(())
}
