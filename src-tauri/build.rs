fn main() {
    // Kopru komutlari uygulama izin bildirimine girer; yoksa Tauri uzak kokenden
    // (http://127.0.0.1:PORT) gelen cagrilari izin listesinde bulamayip reddeder.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["save_file", "save_lang_pref", "do_update"]),
    ))
    .expect("tauri build");
}
