//! Kur'an-ı Kerim Kök Atlası — masaustu kabugu.
//!
//! Sunucu modu: kka-server ayni surecte acilir, pencere http://127.0.0.1:PORT'u gosterir.
//! Terminal modu: sunucu acilmaz, pencere config.json'daki sunucuya baglanir.

mod bridge;
mod updater;

use kka_server::{config::{Config, RunMode}, paths, AppState};
use std::path::PathBuf;
use tauri::{
    ipc::{CapabilityBuilder},
    Manager, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

const TITLE: &str = "Kur'an-ı Kerim Kök Atlası";

/// pywebview'in `window.pywebview.api` nesnesini taklit eder: arayuz (JS) degismeden
/// ayni adlarla Tauri komutlarini cagirir.
const PYWEBVIEW_SHIM: &str = r#"
(function () {
  if (window.pywebview) return;
  var inv = function (cmd, args) { return window.__TAURI_INTERNALS__.invoke(cmd, args || {}); };
  window.pywebview = { api: {
    save_file: function (content, filename) { return inv('save_file', { content: content, filename: filename }); },
    save_lang_pref: function (code) { return inv('save_lang_pref', { code: code }); },
    do_update: function () { return inv('do_update'); }
  } };
  window.addEventListener('DOMContentLoaded', function () {
    window.dispatchEvent(new Event('pywebviewready'));
  });
})();
"#;

pub struct Ctx {
    pub paths: paths::AppPaths,
    pub mode: RunMode,
}

fn resource(app: &tauri::App, rel: &str) -> Option<PathBuf> {
    app.path().resource_dir().ok().map(|d| d.join(rel)).filter(|p| p.exists())
}

/// Terminal paketi KKA_CLIENT_BUILD=1 ile derlenir: varsayilan mod terminal.
const CLIENT_BUILD: bool = option_env!("KKA_CLIENT_BUILD").is_some();

/// Ilk acilista duzenlenebilir config.json (v1'deki dosyanin aynisi).
fn write_default_config(path: &std::path::Path) {
    if path.exists() {
        return;
    }
    let mode = if CLIENT_BUILD { "client" } else { "server" };
    let body = format!(
        "{{\n  \"mode\": \"{mode}\",\n  \"port\": 8080,\n  \"host\": \"127.0.0.1\",\n  \"auto_port\": false,\n  \"server_ip\": \"127.0.0.1\",\n  \"server_port\": 8080,\n  \"allowed_hosts\": []\n}}\n"
    );
    let _ = std::fs::write(path, body);
}

pub fn run() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if CLIENT_BUILD {
        // Terminal paketi sunucu acmaz; komut satiri yine de onceliklidir.
        args.insert(0, "client".into());
        args.insert(0, "--mode".into());
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![bridge::save_file, bridge::save_lang_pref, bridge::do_update])
        .setup(move |app| {
            let data_dir = paths::default_data_dir();
            kka_server::logging::init(&data_dir.join("logs"));
            // Gelistirmede (kaynak klasoru yokken) calisma klasorundeki Frontend/ kullanilir.
            let web_root = resource(app, "Frontend").unwrap_or_else(|| PathBuf::from("Frontend"));
            let bundled_db = resource(app, "quran.db").or_else(|| Some(PathBuf::from("DataEngine/quran.db")));
            let p = paths::AppPaths::new(data_dir, web_root);
            let _ = std::fs::create_dir_all(&p.data_dir);
            write_default_config(&p.config_file());
            let cfg = Config::load(&p.config_file(), &args);
            let mode = cfg.mode;

            let url = match mode {
                RunMode::Server => {
                    if let Err(e) = p.ensure_db(bundled_db.as_deref()) {
                        tracing::error!(error = %e, "Veritabani hazirlanamadi");
                    }
                    let st = AppState::new(cfg.clone(), p.clone());
                    let bound = tauri::async_runtime::block_on(kka_server::bind(&st));
                    match bound {
                        Ok(listener) => {
                            let port = st.port();
                            tauri::async_runtime::spawn(async move {
                                if let Err(e) = kka_server::serve(listener, st).await {
                                    tracing::error!(error = %e, "Sunucu durdu");
                                }
                            });
                            format!("http://127.0.0.1:{port}/index.html")
                        }
                        Err(e) => {
                            // Port alinamadi: o portta baska bir surec olabilir; pencere ona acilmamali.
                            app.dialog()
                                .message(format!(
                                    "Port {} kullanımda. config.json'da başka bir port seçin ya da \"auto_port\": true yapın.\n\n{e}",
                                    cfg.port
                                ))
                                .title("Sunucu başlatılamadı")
                                .kind(MessageDialogKind::Error)
                                .blocking_show();
                            std::process::exit(1);
                        }
                    }
                }
                RunMode::Client => format!("http://{}:{}/index.html", cfg.server_ip, cfg.server_port),
            };

            let parsed: tauri::Url = url.parse()?;
            let origin = parsed.origin().ascii_serialization();
            // Uzak (http) sayfanin yalniz bu kokenden kopru komutlarini cagirabilmesi.
            app.add_capability(
                CapabilityBuilder::new("arayuz")
                    .window("main")
                    .remote(format!("{origin}/*"))
                    .permission("core:default")
                    .permission("dialog:default")
                    .permission("allow-save-file")
                    .permission("allow-save-lang-pref")
                    .permission("allow-do-update"),
            )?;

            let title = if mode == RunMode::Client { format!("{TITLE} (Terminal)") } else { TITLE.to_string() };
            #[allow(unused_mut)]
            let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(parsed))
                .title(title)
                .maximized(true)
                .resizable(true)
                .background_color(tauri::window::Color(0, 0, 0, 255))
                .initialization_script(PYWEBVIEW_SHIM);
            #[cfg(windows)]
            {
                // v1 ile ayni WebView2 veri klasoru: localStorage (API anahtarlari, ayarlar) korunur.
                builder = builder
                    .data_directory(p.webview_dir())
                    .additional_browser_args("--autoplay-policy=no-user-gesture-required");
            }
            let win = builder.build()?;

            // Kurulu (Windows, surum derlemesi) uygulamada arka planda guncelleme denetimi.
            if cfg!(windows) && !cfg!(debug_assertions) {
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    match updater::check(mode).await {
                        Ok(Some(u)) => {
                            let js = updater::toast_js(&u);
                            *updater::PENDING.lock() = Some(u);
                            let _ = win.eval(js);
                        }
                        Ok(None) => {}
                        Err(e) => tracing::warn!(error = %e, "Guncelleme denetlenemedi"),
                    }
                });
            }

            app.manage(Ctx { paths: p, mode });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("uygulama baslatilamadi");
}
