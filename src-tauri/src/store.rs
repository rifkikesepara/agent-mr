use rusqlite::Connection;
use std::sync::Mutex;
pub struct Db(pub Mutex<Connection>);
#[tauri::command]
pub fn save(db: tauri::State<Db>, value: String) -> Result<(), String> {
    db.0.lock()
        .map_err(|_| "Kilit")?
        .execute(
            "INSERT OR REPLACE INTO workspace(id,data) VALUES(1,?1)",
            [value],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
pub fn load(db: tauri::State<Db>) -> Result<String, String> {
    use rusqlite::OptionalExtension;
    let r: Option<String> =
        db.0.lock()
            .map_err(|_| "Kilit")?
            .query_row("SELECT data FROM workspace WHERE id=1", [], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
    Ok(r.unwrap_or_else(|| "{}".into()))
}
