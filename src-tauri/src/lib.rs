mod commands;

use commands::{
    build_exe, get_app_info, get_file_metadata, inspect_icon_preview, load_project,
    open_external_url, open_in_explorer, read_script_file, save_project, start_test_run,
    stop_test_run, AppState,
};
use tauri::Manager;
use window_vibrancy::apply_mica;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter("batshift=info")
        .try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let mica_ok = apply_mica(&window, Some(true)).is_ok();
                let state = app.state::<AppState>();
                let mut guard = state.mica_applied.blocking_lock();
                *guard = mica_ok;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            load_project,
            save_project,
            read_script_file,
            get_file_metadata,
            inspect_icon_preview,
            build_exe,
            open_external_url,
            open_in_explorer,
            start_test_run,
            stop_test_run,
        ])
        .run(tauri::generate_context!())
        .expect("error while running BatShift desktop application");
}
