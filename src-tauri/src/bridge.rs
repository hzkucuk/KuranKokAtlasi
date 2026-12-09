//! v1'in pywebview koprusundeki uclarin karsiliklari.

use crate::Ctx;
use tauri::State;
use tauri_plugin_dialog::DialogExt;

/// Isletim sisteminin "Farkli Kaydet" penceresiyle dosya yazar. Iptal: false.
#[tauri::command]
pub async fn save_file(app: tauri::AppHandle, content: String, filename: String) -> bool {
    let name = std::path::Path::new(&filename)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "dosya.txt".into());
    let mut dlg = app.dialog().file().set_file_name(&name);
    if name.ends_with(".csv") {
        dlg = dlg.add_filter("CSV Dosyaları", &["csv"]);
    } else if name.ends_with(".json") {
        dlg = dlg.add_filter("JSON Dosyaları", &["json"]);
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    dlg.save_file(move |p| {
        let _ = tx.send(p);
    });
    match rx.await {
        Ok(Some(path)) => match path.into_path() {
            Ok(p) => std::fs::write(p, content.as_bytes()).is_ok(),
            Err(_) => false,
        },
        _ => false,
    }
}

/// Secili arayuz dili (Besmele sesi secimi icin).
#[tauri::command]
pub fn save_lang_pref(ctx: State<'_, Ctx>, code: String) {
    let ok = code.len() == 5
        && code.as_bytes()[2] == b'-'
        && code.chars().enumerate().all(|(i, c)| i == 2 || c.is_ascii_alphabetic());
    if ok {
        let _ = std::fs::write(ctx.paths.data_dir.join(".last_lang"), code);
    }
}

/// Bekleyen dogrulanmis guncellemeyi kurar: yedek -> indir -> dogrula -> msiexec -> kapan.
/// Sayfadan adres alinmaz; yalniz updater::check'in buldugu surum kurulur.
#[tauri::command]
pub async fn do_update(app: tauri::AppHandle, ctx: State<'_, Ctx>) -> Result<serde_json::Value, ()> {
    let Some(u) = crate::updater::PENDING.lock().clone() else {
        return Ok(serde_json::json!({ "error": "Bekleyen güncelleme yok" }));
    };
    match crate::updater::download_and_install(&ctx.paths, &u).await {
        Ok(()) => {
            tracing::info!(surum = %u.latest, "Guncelleme baslatildi, uygulama kapaniyor");
            app.exit(0);
            Ok(serde_json::json!({ "ok": true }))
        }
        Err(e) => {
            tracing::error!(error = %e, "Guncelleme basarisiz");
            Ok(serde_json::json!({ "error": e }))
        }
    }
}
