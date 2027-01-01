#[cfg(windows)]
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

#[derive(Clone, Debug)]
pub struct AppEntry {
    pub name: String,
    #[cfg_attr(not(windows), allow(dead_code))]
    pub path: PathBuf,
    pub category: String,
}

pub struct AppScanner {
    receiver: Option<Receiver<Vec<AppEntry>>>,
    pub apps: Vec<AppEntry>,
}

impl AppScanner {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let apps = scan_windows_apps();
            let _ = sender.send(apps);
        });
        Self {
            receiver: Some(receiver),
            apps: Vec::new(),
        }
    }

    pub fn poll(&mut self) {
        let Some(receiver) = &self.receiver else {
            return;
        };
        if let Ok(apps) = receiver.try_recv() {
            self.apps = apps;
            self.receiver = None;
        }
    }
}

fn scan_windows_apps() -> Vec<AppEntry> {
    #[cfg(windows)]
    {
        let mut roots = Vec::new();
        if let Some(program_data) = std::env::var_os("ProgramData") {
            roots.push(PathBuf::from(program_data).join("Microsoft/Windows/Start Menu/Programs"));
        }
        if let Some(app_data) = std::env::var_os("APPDATA") {
            roots.push(PathBuf::from(app_data).join("Microsoft/Windows/Start Menu/Programs"));
        }

        let mut dedup: HashMap<String, AppEntry> = HashMap::new();
        for root in roots {
            scan_directory(&root, &mut dedup);
        }
        let mut apps: Vec<_> = dedup.into_values().collect();
        apps.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
        apps
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
fn scan_directory(root: &std::path::Path, dedup: &mut HashMap<String, AppEntry>) {
    use std::fs;
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_directory(&path, dedup);
            continue;
        }
        let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();
        if extension != "lnk" && extension != "exe" {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .trim()
            .to_owned();
        let lower = name.to_lowercase();
        if name.is_empty()
            || lower.contains("uninstall")
            || lower.contains("help")
            || lower.contains("readme")
            || lower.contains("website")
        {
            continue;
        }
        let category = path
            .parent()
            .and_then(|value| value.file_name())
            .and_then(|value| value.to_str())
            .unwrap_or("Applications")
            .to_owned();
        dedup.entry(lower).or_insert(AppEntry {
            name,
            path,
            category,
        });
    }
}

pub fn launch_app(entry: &AppEntry) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let path = entry.path.to_string_lossy();
        let _ = std::process::Command::new("cmd.exe")
            .arg("/C")
            .arg("start")
            .arg("")
            .arg(format!("\"{}\"", path))
            .creation_flags(0x0800_0000)
            .spawn();
    }
    #[cfg(not(windows))]
    let _ = entry;
}
