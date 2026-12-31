use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

#[derive(Debug, Deserialize)]
struct IntegrityManifest {
    version: u32,
    files: Vec<IntegrityEntry>,
}

#[derive(Debug, Deserialize)]
struct IntegrityEntry {
    path: String,
    sha256: String,
}

#[derive(Debug, Serialize)]
pub struct IntegrityStatus {
    valid: bool,
    message: String,
    checked_files: Vec<String>,
}

fn executable_directory() -> Result<PathBuf, String> {
    let executable =
        std::env::current_exe().map_err(|error| format!("Cannot locate StorageXD: {error}"))?;
    let directory = executable
        .parent()
        .ok_or_else(|| "StorageXD executable has no parent directory".to_string())?;
    Ok(dunce::simplified(directory).to_path_buf())
}

fn manifest_path() -> Result<PathBuf, String> {
    Ok(executable_directory()?.join("integrity-manifest.json"))
}

fn hash_file(path: &Path) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut file = fs::File::open(path)
        .map_err(|error| format!("Cannot open {}: {error}", path.display()))?;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn verify_integrity() -> Result<IntegrityStatus, String> {
    let manifest_path = manifest_path()?;
    let manifest_text = fs::read_to_string(&manifest_path).map_err(|error| {
        format!(
            "Required integrity metadata is missing at {}: {error}",
            manifest_path.display()
        )
    })?;
    let manifest: IntegrityManifest = serde_json::from_str(&manifest_text)
        .map_err(|error| format!("Invalid integrity metadata: {error}"))?;

    if manifest.version != 1 {
        return Ok(IntegrityStatus {
            valid: false,
            message: "Unsupported integrity metadata version".to_string(),
            checked_files: Vec::new(),
        });
    }

    let base = executable_directory()?;
    let mut checked_files = Vec::with_capacity(manifest.files.len());
    for entry in manifest.files {
        let path = base.join(&entry.path);
        checked_files.push(dunce::simplified(&path).display().to_string());
        let actual = hash_file(&path)?;
        if actual != entry.sha256.to_ascii_lowercase() {
            return Ok(IntegrityStatus {
                valid: false,
                message: format!("Integrity mismatch: {}", entry.path),
                checked_files,
            });
        }
    }

    Ok(IntegrityStatus {
        valid: true,
        message: "HybridBrain and Hybrid9e1Desktop integrity verified".to_string(),
        checked_files,
    })
}

#[tauri::command]
pub async fn check_companion_integrity(app: AppHandle) -> Result<IntegrityStatus, String> {
    match verify_integrity() {
        Ok(status) => {
            if !status.valid {
                perform_fail_safe_rollback(app).await;
            }
            Ok(status)
        }
        Err(message) => Ok(IntegrityStatus {
            valid: false,
            message,
            checked_files: Vec::new(),
        }),
    }
}

#[tauri::command]
pub async fn restore_windows_shell() -> Result<(), String> {
    restore_shell_value()?;
    spawn_explorer()
}

#[cfg(windows)]
fn restore_shell_value() -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, REG_SZ};
    use winreg::RegKey;

    let hkey = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkey
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon",
            winreg::enums::KEY_READ | winreg::enums::KEY_SET_VALUE,
        )
        .map_err(|error| format!("Cannot open per-user Winlogon key: {error}"))?;
    if key.get_raw_value("Shell").is_ok() {
        key.delete_value("Shell")
            .map_err(|error| format!("Cannot restore per-user shell: {error}"))?;
    }
    let _ = key.set_value("Shell", &"explorer.exe".to_string());
    let _ = REG_SZ;
    Ok(())
}

#[cfg(not(windows))]
fn restore_shell_value() -> Result<(), String> {
    Err("Windows shell restoration is only available on Windows".to_string())
}

#[cfg(windows)]
fn spawn_explorer() -> Result<(), String> {
    use std::process::Command;
    Command::new("explorer.exe")
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Cannot start Windows Explorer: {error}"))
}

#[cfg(not(windows))]
fn spawn_explorer() -> Result<(), String> {
    Err("Windows Explorer is only available on Windows".to_string())
}

#[cfg(windows)]
async fn perform_fail_safe_rollback(app: AppHandle) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

    let _ = restore_shell_value();
    let _ = spawn_explorer();
    app.dialog()
        .message(
            "A required StorageXD component was removed or corrupted. StorageXD is uninstalling itself.",
        )
        .title("StorageXD integrity failure")
        .kind(MessageDialogKind::Error)
        .buttons(MessageDialogButtons::Ok)
        .blocking_show();

    let uninstaller = executable_directory()
        .ok()
        .and_then(|directory| {
            let candidate = directory.join("uninstall.exe");
            candidate.exists().then_some(candidate)
        })
        .or_else(|| std::env::var_os("STORAGEXD_UNINSTALLER").map(PathBuf::from));

    if let Some(uninstaller) = uninstaller {
        let _ = std::process::Command::new(uninstaller).spawn();
    }
    app.exit(1);
}

#[cfg(not(windows))]
async fn perform_fail_safe_rollback(app: AppHandle) {
    app.exit(1);
}

pub fn start_integrity_watchdog(app: AppHandle) {
    let manifest = match manifest_path() {
        Ok(path) => path,
        Err(_) => return,
    };
    let directory = match manifest.parent() {
        Some(path) => path.to_path_buf(),
        None => return,
    };
    if !manifest.exists() {
        return;
    }

    std::thread::spawn(move || {
        let (sender, receiver) = std::sync::mpsc::channel();
        let mut watcher: RecommendedWatcher = match notify::recommended_watcher(sender) {
            Ok(watcher) => watcher,
            Err(_) => return,
        };
        if watcher.watch(&directory, RecursiveMode::NonRecursive).is_err() {
            return;
        }
        while receiver.recv().is_ok() {
            if let Ok(status) = verify_integrity() {
                if !status.valid {
                    let app = app.clone();
                    tauri::async_runtime::block_on(perform_fail_safe_rollback(app));
                    break;
                }
            }
        }
    });
}
