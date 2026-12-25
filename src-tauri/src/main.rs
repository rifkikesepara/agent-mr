#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod api;
mod desktop;
mod kit;
mod runner;
mod store;
use tauri::Manager;
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = rusqlite::Connection::open(dir.join("workspace.db"))?;
            db.execute_batch(
                "CREATE TABLE IF NOT EXISTS workspace(id INTEGER PRIMARY KEY,data TEXT NOT NULL);",
            )?;
            app.manage(store::Db(std::sync::Mutex::new(db)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            api::request,
            kit::scan_kit,
            api::forget,
            desktop::mesai_accounts,
            desktop::open_mesai,
            desktop::install_cli,
            desktop::update,
            runner::probe,
            runner::preview,
            runner::apply_edit,
            runner::analyze,
            store::save,
            store::load
        ])
        .run(tauri::generate_context!())
        .expect("AgentMR");
}
