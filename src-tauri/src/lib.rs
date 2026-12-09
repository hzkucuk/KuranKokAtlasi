//! Kur'an-ı Kerim Kök Atlası — masaustu kabugu.
//!
//! Sunucu modu: kka-server ayni surecte acilir, pencere http://127.0.0.1:PORT'u gosterir.
//! Terminal modu: sunucu acilmaz, pencere config.json'daki sunucuya baglanir.

mod bridge;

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
    _log: Option<tracing_appender::non_blocking::WorkerGuard>,
}

fn resource(app: &tauri::App, rel: &str) -> Option<PathBuf> {
    app.path().resource_dir().ok().map(|d| d.join(rel)).filter(|p| p.exists())
}

pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![bridge::save_file, bridge::save_lang_pref, bridge::do_update])
        .setup(move |app| {
            let data_dir = paths::default_data_dir();
            let log_guard = kka_server::logging::init(&data_dir.join("logs"));
            // Gelistirmede (kaynak klasoru yokken) calisma klasorundeki Frontend/ kullanilir.
            let web_root = resource(app, "Frontend").unwrap_or_else(|| PathBuf::from("Frontend"));
            let bundled_db = resource(app, "quran.db").or_else(|| Some(PathBuf::from("DataEngine/quran.db")));
            let p = paths::AppPaths::new(data_dir, web_root);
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
                    .permission("core:default"),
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
            builder.build()?;

            app.manage(Ctx { paths: p, mode, _log: log_guard });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("uygulama baslatilamadi");
}
