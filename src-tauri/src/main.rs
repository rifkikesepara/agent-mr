#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod api;
mod runner;
mod store;
use tauri::Manager;
fn main() {
    tauri::Builder::default()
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
            api::forget,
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
