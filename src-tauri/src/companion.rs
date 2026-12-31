use std::process::Command;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

#[cfg(windows)]
fn restore_shell() -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon",
            winreg::enums::KEY_READ | winreg::enums::KEY_SET_VALUE,
        )
        .map_err(|error| format!("Cannot open per-user Winlogon key: {error}"))?;
    let _ = key.delete_value("Shell");
    Command::new("explorer.exe")
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Cannot start Windows Explorer: {error}"))
}

#[cfg(not(windows))]
fn restore_shell() -> Result<(), String> {
    Err("Windows shell restoration is only available on Windows".to_string())
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let open = MenuItem::with_id(app, "open", "Open StorageXD", true, None::<&str>)?;
            let restore = MenuItem::with_id(
                app,
                "restore",
                "Return to Windows OS",
                true,
                None::<&str>,
            )?;
            let menu = Menu::with_items(app, &[&open, &restore])?;
            TrayIconBuilder::new()
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => {
                        let _ = std::env::current_exe()
                            .ok()
                            .and_then(|path| path.parent().map(|directory| directory.join("StorageXD.exe")))
                            .and_then(|path| Command::new(path).spawn().ok());
                    }
                    "restore" => {
                        let _ = restore_shell();
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("HybridBrain failed");
}
