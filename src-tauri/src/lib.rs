mod integrity;
mod storage;
mod companion;

use integrity::{check_companion_integrity, restore_windows_shell};
use storage::get_system_drives;
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_system_drives,
            check_companion_integrity,
            restore_windows_shell
        ])
        .setup(|app| {
            integrity::start_integrity_watchdog(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running StorageXD");
}

pub fn run_companion() {
    companion::run();
}
