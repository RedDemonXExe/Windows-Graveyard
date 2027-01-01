#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, ExitStatus};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{Disks, System};

struct ScanResult {
    path: String,
    report: Result<Value, String>,
}

struct DiskCard {
    name: String,
    mount: String,
    used_gb: f64,
    free_gb: f64,
    total_gb: f64,
}

struct GraveyardShellApp {
    system: System,
    disks: Disks,
    last_refresh: Instant,
    clock: String,
    cpu_percent: f64,
    ram_used_gb: f64,
    ram_total_gb: f64,
    disk_cards: Vec<DiskCard>,
    folder_path: String,
    scan_receiver: Option<Receiver<ScanResult>>,
    scan_in_progress: bool,
    scan_report: Option<Value>,
    scan_error: Option<String>,
    toast: Option<(String, Instant)>,
}

impl GraveyardShellApp {
    fn new() -> Self {
        let mut app = Self {
            system: System::new_all(),
            disks: Disks::new_with_refreshed_list(),
            last_refresh: Instant::now(),
            clock: current_clock(),
            cpu_percent: 0.0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            disk_cards: Vec::new(),
            folder_path: String::new(),
            scan_receiver: None,
            scan_in_progress: false,
            scan_report: None,
            scan_error: None,
            toast: None,
        };
        app.refresh_stats();
        app
    }

    fn refresh_stats(&mut self) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.disks.refresh(true);
        self.cpu_percent = self.system.global_cpu_usage() as f64;
        self.ram_used_gb = self.system.used_memory() as f64 / 1_073_741_824.0;
        self.ram_total_gb = self.system.total_memory() as f64 / 1_073_741_824.0;
        self.disk_cards = self
            .disks
            .list()
            .iter()
            .map(|disk| {
                let total = disk.total_space() as f64 / 1_073_741_824.0;
                let free = disk.available_space() as f64 / 1_073_741_824.0;
                DiskCard {
                    name: disk.name().to_string_lossy().into_owned(),
                    mount: disk.mount_point().to_string_lossy().into_owned(),
                    used_gb: (total - free).max(0.0),
                    free_gb: free,
                    total_gb: total,
                }
            })
            .collect();
        self.last_refresh = Instant::now();
    }

    fn spawn_scan(&mut self) {
        let path = self.folder_path.trim().to_owned();
        if path.is_empty() {
            self.scan_error = Some("Enter a directory path before scanning.".to_owned());
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.scan_receiver = Some(receiver);
        self.scan_in_progress = true;
        self.scan_error = None;
        self.scan_report = None;
        thread::spawn(move || {
            let report = match run_sibling("graveyard-fs.exe", &["--path", &path, "--json"]) {
                Ok((status, stdout, _stderr)) if status.success() => serde_json::from_str(&stdout)
                    .map_err(|error| format!("Invalid scan output: {error}")),
                Ok((_, stdout, stderr)) => Err(if stderr.trim().is_empty() {
                    stdout.trim().to_owned()
                } else {
                    stderr.trim().to_owned()
                }),
                Err(error) => Err(error),
            };
            let _ = sender.send(ScanResult { path, report });
        });
    }

    fn process_scan_channel(&mut self) {
        let receiver = match self.scan_receiver.as_ref() {
            Some(receiver) => receiver,
            None => return,
        };
        match receiver.try_recv() {
            Ok(result) => {
                self.scan_receiver = None;
                self.scan_in_progress = false;
                match result.report {
                    Ok(report) => {
                        self.scan_report = Some(report);
                        self.scan_error = None;
                    }
                    Err(error) => {
                        self.scan_report = None;
                        self.scan_error = Some(format!("{}: {error}", result.path));
                    }
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.scan_receiver = None;
                self.scan_in_progress = false;
                self.scan_error = Some("Folder scan thread stopped unexpectedly.".to_owned());
            }
        }
    }

    fn set_toast(&mut self, message: impl Into<String>) {
        self.toast = Some((message.into(), Instant::now()));
    }

    fn spawn_from_dock(&mut self, name: &str) {
        match spawn_sibling(name, &[]) {
            Ok(_) => self.set_toast(format!("{name} launched")),
            Err(error) => self.set_toast(error),
        }
    }

    fn restore_explorer(&mut self) {
        match spawn_sibling("system5050.exe", &["--restore"]) {
            Ok(_) => std::process::exit(0),
            Err(error) => self.set_toast(error),
        }
    }
}

fn sibling_binary(name: &str) -> Option<PathBuf> {
    let current = std::env::current_exe().ok()?;
    let sibling = current.parent()?.join(name);
    sibling.exists().then_some(sibling)
}

fn run_sibling(name: &str, args: &[&str]) -> Result<(ExitStatus, String, String), String> {
    let binary = sibling_binary(name).unwrap_or_else(|| PathBuf::from(name));
    let output = Command::new(binary)
        .args(args)
        .output()
        .map_err(|error| format!("Failed to launch {name}: {error}"))?;
    Ok((
        output.status,
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

fn spawn_sibling(name: &str, args: &[&str]) -> Result<(), String> {
    let binary = sibling_binary(name).unwrap_or_else(|| PathBuf::from(name));
    Command::new(binary)
        .args(args)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Failed to launch {name}: {error}"))
}

fn current_clock() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let seconds = now % 86_400;
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3_600,
        (seconds % 3_600) / 60,
        seconds % 60
    )
}

fn enable_shell_takeover() -> Result<(), String> {
    if !cfg!(target_os = "windows") {
        return Err("--enable-shell is only available on Windows".to_owned());
    }
    let executable = std::env::current_exe()
        .map_err(|error| format!("Unable to resolve shell executable: {error}"))?;
    let status = Command::new("reg.exe")
        .args([
            "ADD",
            r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon",
            "/v",
            "Shell",
            "/t",
            "REG_SZ",
            "/d",
            &executable.to_string_lossy(),
            "/f",
        ])
        .status()
        .map_err(|error| format!("Unable to update Shell registry key: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("Windows rejected the Shell registry update".to_owned())
    }
}

fn display_size(value: f64) -> String {
    if value >= 1_073_741_824.0 {
        format!("{:.1} GB", value / 1_073_741_824.0)
    } else if value >= 1_048_576.0 {
        format!("{:.1} MB", value / 1_048_576.0)
    } else {
        format!("{:.0} bytes", value)
    }
}

impl eframe::App for GraveyardShellApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_refresh.elapsed() >= Duration::from_secs(1) {
            self.refresh_stats();
            self.clock = current_clock();
        }
        self.process_scan_channel();
        ctx.request_repaint_after(Duration::from_millis(250));

        let mut style = (*ctx.style()).clone();
        style.visuals.window_fill = egui::Color32::from_rgba_unmultiplied(16, 18, 24, 238);
        style.visuals.panel_fill = egui::Color32::from_rgba_unmultiplied(24, 28, 36, 225);
        style.visuals.override_text_color = Some(egui::Color32::from_rgb(236, 240, 247));
        ctx.set_style(style);

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Windows GraveyardOS");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new("Restore Windows Explorer")
                                .fill(egui::Color32::from_rgb(190, 48, 48)),
                        )
                        .clicked()
                    {
                        self.restore_explorer();
                    }
                    ui.label(format!(
                        "RAM {:.1}/{:.1} GB",
                        self.ram_used_gb, self.ram_total_gb
                    ));
                    ui.label(format!("CPU {:.1}%", self.cpu_percent));
                    ui.label(&self.clock);
                });
            });

            ui.add_space(12.0);
            ui.columns(2, |columns| {
                columns[0].group(|ui| {
                    ui.heading("Folder-Peek");
                    ui.horizontal(|ui| {
                        ui.label("Directory");
                        ui.text_edit_singleline(&mut self.folder_path);
                        let scan_button = ui
                            .add_enabled(!self.scan_in_progress, egui::Button::new("Scan Folder"));
                        if scan_button.clicked() {
                            self.spawn_scan();
                        }
                    });
                    if self.scan_in_progress {
                        ui.spinner();
                        ui.label("Scanning...");
                    }
                    if let Some(error) = &self.scan_error {
                        ui.colored_label(egui::Color32::from_rgb(255, 112, 112), error);
                    }
                    if let Some(report) = &self.scan_report {
                        let total = report["total_bytes"].as_u64().unwrap_or(0);
                        ui.label(format!(
                            "Total: {}  Files: {}  Folders: {}",
                            display_size(total as f64),
                            report["file_count"].as_u64().unwrap_or(0),
                            report["dir_count"].as_u64().unwrap_or(0)
                        ));
                        ui.label(format!(
                            "Truncated: {}  Errors skipped: {}",
                            report["truncated"].as_bool().unwrap_or(false),
                            report["errors_skipped"].as_u64().unwrap_or(0)
                        ));

                        ui.separator();
                        ui.label(egui::RichText::new("Extensions").strong());
                        if let Some(extensions) = report["extensions"].as_array() {
                            for extension in extensions.iter().take(10) {
                                let bytes = extension["bytes"].as_u64().unwrap_or(0);
                                let count = extension["count"].as_u64().unwrap_or(0);
                                ui.horizontal(|ui| {
                                    ui.label(extension["ext"].as_str().unwrap_or(""));
                                    ui.add(egui::ProgressBar::new(if total == 0 {
                                        0.0
                                    } else {
                                        (bytes as f32 / total as f32).clamp(0.0, 1.0)
                                    }));
                                    ui.label(format!("{} ({})", display_size(bytes as f64), count));
                                });
                            }
                        }

                        ui.separator();
                        ui.label(egui::RichText::new("Largest files").strong());
                        if let Some(files) = report["top_files"].as_array() {
                            for file in files.iter().take(5) {
                                ui.label(format!(
                                    "{}  {}",
                                    display_size(file["bytes"].as_u64().unwrap_or(0) as f64),
                                    file["path"].as_str().unwrap_or("")
                                ));
                            }
                        }
                    }
                });

                columns[1].group(|ui| {
                    ui.heading("Drives");
                    if self.disk_cards.is_empty() {
                        ui.label("No mounted disks detected.");
                    }
                    for disk in &self.disk_cards {
                        ui.group(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{} {}", disk.name, disk.mount))
                                    .strong(),
                            );
                            let fraction = if disk.total_gb <= 0.0 {
                                0.0
                            } else {
                                (disk.used_gb / disk.total_gb).clamp(0.0, 1.0) as f32
                            };
                            ui.add(egui::ProgressBar::new(fraction).show_percentage());
                            ui.label(format!(
                                "{:.1} GB used  |  {:.1} GB free  |  {:.1} GB total",
                                disk.used_gb, disk.free_gb, disk.total_gb
                            ));
                        });
                    }
                });
            });

            ui.allocate_space(egui::vec2(ui.available_width(), 8.0));
            ui.horizontal(|ui| {
                if ui.button("Graveyard Term").clicked() {
                    self.spawn_from_dock("graveyard-term.exe");
                }
                if ui.button("Refresh Stats").clicked() {
                    self.refresh_stats();
                    self.clock = current_clock();
                }
                if ui.button("System5050").clicked() {
                    self.spawn_from_dock("system5050.exe");
                }
                if ui.button("Exit Shell").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });

        let toast = self.toast.clone();
        if let Some((message, created)) = toast {
            if created.elapsed() < Duration::from_secs(5) {
                egui::Window::new("status-toast")
                    .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -30.0))
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.label(message);
                    });
            } else {
                self.toast = None;
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let enable_shell = std::env::args().any(|argument| argument == "--enable-shell");
    if enable_shell {
        if let Err(error) = enable_shell_takeover() {
            eprintln!("graveyard-shell: {error}");
            return Ok(());
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_maximized(true),
        ..Default::default()
    };
    eframe::run_native(
        "Windows GraveyardOS",
        options,
        Box::new(|_cc| Ok(Box::new(GraveyardShellApp::new()))),
    )
}
