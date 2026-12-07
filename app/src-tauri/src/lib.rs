//! Etudition のアプリ（Tauri の殻）の部品。配線だけを置く（採点と記録は `core` と `engine`）。

pub mod device;
pub mod practice;
pub mod recent;
pub mod ui_time;
pub mod view;
pub mod window_size;

/// 状態とコマンドを登録する。流し込みのコマンドは、開発用のビルド（feature `dev-feed`）だけに登録する（REQ-106、AC-23）。
pub fn register<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    // ファイルの選択の窓（楽譜を開く。Q-57、ADR-0001 の追記 2026-12-05）
    let builder = builder
        .plugin(tauri_plugin_dialog::init())
        .manage(practice::AppState::default());
    #[cfg(feature = "dev-feed")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        practice::load_score,
        practice::start_practice,
        practice::stop_practice,
        practice::feed_midi_file,
        recent::recent_scores,
        recent::remember_score,
        device::device_status,
        device::start_trial,
        device::stop_trial,
    ]);
    #[cfg(not(feature = "dev-feed"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        practice::load_score,
        practice::start_practice,
        practice::stop_practice,
        recent::recent_scores,
        recent::remember_score,
        device::device_status,
        device::start_trial,
        device::stop_trial,
    ]);
    builder
}

/// アプリを起動する。
pub fn run_app() {
    use tauri::Manager;
    register(tauri::Builder::default())
        .setup(|app| {
            // 窓は隠して作る（tauri.conf.json の visible:false）。出せないときは起動の失敗にする
            let window = app
                .get_webview_window("main")
                .ok_or("窓（main）が見つからない")?;
            window_size::fit_outer(&window)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Tauri のアプリを起動できなかった");
}
