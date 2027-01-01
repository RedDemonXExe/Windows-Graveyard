#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use serde_json::Value;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{Disks, ProcessesToUpdate, System};

const CYAN: egui::Color32 = egui::Color32::from_rgb(56, 189, 248);
const EMERALD: egui::Color32 = egui::Color32::from_rgb(52, 211, 153);
const AMBER: egui::Color32 = egui::Color32::from_rgb(251, 191, 36);
const CRIMSON: egui::Color32 = egui::Color32::from_rgb(248, 113, 113);
const GLASS: egui::Color32 = egui::Color32::from_rgb(18, 24, 42);

struct ScanResult {
    path: String,
    report: Result<Value, String>,
}

#[derive(Clone)]
struct DiskCard {
    name: String,
    mount: String,
    used_gb: f64,
    free_gb: f64,
    total_gb: f64,
}

struct ProcessCard {
    pid: u32,
    name: String,
    ram_mb: f64,
    cpu: f64,
}

struct GraveyardShellApp {
    system: System,
    disks: Disks,
    last_refresh: Instant,
    clock: String,
    date: String,
    cpu_percent: f64,
    ram_used_gb: f64,
    ram_total_gb: f64,
    cpu_history: VecDeque<f64>,
    processes: Vec<ProcessCard>,
    disk_cards: Vec<DiskCard>,
    selected_icon: Option<&'static str>,
    files_open: bool,
    files_minimized: bool,
    storage_open: bool,
    storage_minimized: bool,
    monitor_open: bool,
    monitor_minimized: bool,
    start_open: bool,
    start_search: String,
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
            clock: String::new(),
            date: String::new(),
            cpu_percent: 0.0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            cpu_history: VecDeque::with_capacity(60),
            processes: Vec::new(),
            disk_cards: Vec::new(),
            selected_icon: None,
            files_open: false,
            files_minimized: false,
            storage_open: false,
            storage_minimized: false,
            monitor_open: false,
            monitor_minimized: false,
            start_open: false,
            start_search: String::new(),
            folder_path: std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_owned()),
            scan_receiver: None,
            scan_in_progress: false,
            scan_report: None,
            scan_error: None,
            toast: None,
        };
        app.refresh_stats();
        app.update_clock();
        app
    }

    fn refresh_stats(&mut self) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes(ProcessesToUpdate::All, true);
        self.disks.refresh(true);
        self.cpu_percent = self.system.global_cpu_usage() as f64;
        self.ram_used_gb = self.system.used_memory() as f64 / 1_073_741_824.0;
        self.ram_total_gb = self.system.total_memory() as f64 / 1_073_741_824.0;
        self.cpu_history.push_back(self.cpu_percent);
        if self.cpu_history.len() > 60 {
            self.cpu_history.pop_front();
        }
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
        let mut processes: Vec<ProcessCard> = self
            .system
            .processes()
            .values()
            .map(|process| ProcessCard {
                pid: process.pid().as_u32(),
                name: process.name().to_string_lossy().into_owned(),
                ram_mb: process.memory() as f64 / 1_048_576.0,
                cpu: process.cpu_usage() as f64,
            })
            .collect();
        processes.sort_by(|left, right| {
            right
                .ram_mb
                .partial_cmp(&left.ram_mb)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    right
                        .cpu
                        .partial_cmp(&left.cpu)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });
        processes.truncate(20);
        self.processes = processes;
        self.last_refresh = Instant::now();
    }

    fn update_clock(&mut self) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let seconds = now % 86_400;
        self.clock = format!(
            "{:02}:{:02}:{:02}",
            seconds / 3_600,
            (seconds % 3_600) / 60,
            seconds % 60
        );
        self.date = format!("{}", chrono_date());
    }

    fn set_toast(&mut self, message: impl Into<String>) {
        self.toast = Some((message.into(), Instant::now()));
    }

    fn open_files(&mut self, path: Option<&str>) {
        if let Some(path) = path {
            self.folder_path = path.to_owned();
        }
        self.files_open = true;
        self.files_minimized = false;
    }

    fn open_storage(&mut self) {
        self.storage_open = true;
        self.storage_minimized = false;
    }

    fn open_monitor(&mut self) {
        self.monitor_open = true;
        self.monitor_minimized = false;
    }

    fn spawn_sibling(&mut self, name: &str, args: &[&str]) {
        match spawn_sibling(name, args) {
            Ok(_) => {}
            Err(error) => self.set_toast(error),
        }
    }

    fn restore_explorer(&mut self) {
        match spawn_sibling("system5050.exe", &["--restore"]) {
            Ok(_) => std::process::exit(0),
            Err(error) => self.set_toast(error),
        }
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
                Ok((status, stdout, stderr)) if status.success() => serde_json::from_str(&stdout)
                    .map_err(|error| format!("Invalid scan output: {error}; {stderr}")),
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
        let Some(receiver) = self.scan_receiver.as_ref() else {
            return;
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

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        ctx.input(|input| {
            if input.key_pressed(egui::Key::Escape) {
                self.start_open = false;
            }
            let start = (input.modifiers.ctrl && input.key_pressed(egui::Key::Space))
                || (input.modifiers.alt && input.key_pressed(egui::Key::S));
            if start {
                self.start_open = !self.start_open;
            }
        });
    }
}

fn chrono_date() -> String {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let days = duration.as_secs() / 86_400;
    let z = days as i64 + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn sibling_binary(name: &str) -> Option<PathBuf> {
    let sibling = std::env::current_exe().ok()?.parent()?.join(name);
    sibling.is_file().then_some(sibling)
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

fn display_size(bytes: f64) -> String {
    if bytes >= 1_073_741_824.0 {
        format!("{:.1} GB", bytes / 1_073_741_824.0)
    } else if bytes >= 1_048_576.0 {
        format!("{:.1} MB", bytes / 1_048_576.0)
    } else if bytes >= 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else {
        format!("{bytes:.0} B")
    }
}

fn glass_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.window_fill = GLASS;
    style.visuals.panel_fill = egui::Color32::from_rgba_unmultiplied(12, 18, 32, 225);
    style.visuals.extreme_bg_color = egui::Color32::from_rgba_unmultiplied(8, 13, 24, 235);
    style.visuals.override_text_color = Some(egui::Color32::from_rgb(236, 242, 248));
    style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgba_unmultiplied(56, 189, 248, 35);
    style.visuals.widgets.active.bg_fill = egui::Color32::from_rgba_unmultiplied(56, 189, 248, 55);
    style.visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(56, 189, 248, 70);
    ctx.set_style(style);
}

fn draw_desktop_background(ctx: &egui::Context) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let bands = 96;
    for index in 0..bands {
        let t = index as f32 / (bands - 1) as f32;
        let color = if t < 0.5 {
            let u = t * 2.0;
            egui::Color32::from_rgb(
                (11.0 + 9.0 * u) as u8,
                (16.0 + 11.0 * u) as u8,
                (32.0 + 20.0 * u) as u8,
            )
        } else {
            let u = (t - 0.5) * 2.0;
            egui::Color32::from_rgb(
                (20.0 - 7.0 * u) as u8,
                (27.0 + 10.0 * u) as u8,
                (52.0 + 4.0 * u) as u8,
            )
        };
        let y = rect.min.y + rect.height() * t;
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(rect.min.x, y),
                egui::vec2(rect.width(), rect.height() / bands as f32 + 1.0),
            ),
            0.0,
            color,
        );
    }
    painter.circle_filled(
        rect.center() - egui::vec2(0.0, rect.height() * 0.12),
        rect.width().min(rect.height()) * 0.36,
        egui::Color32::from_rgba_unmultiplied(56, 189, 248, 18),
    );
    painter.circle_filled(
        rect.left_bottom() + egui::vec2(rect.width() * 0.25, -rect.height() * 0.12),
        rect.width().min(rect.height()) * 0.28,
        egui::Color32::from_rgba_unmultiplied(52, 211, 153, 12),
    );
}

fn desktop_icon(ui: &mut egui::Ui, label: &str, selected: bool, symbol: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(92.0, 86.0), egui::Sense::click());
    if selected {
        ui.painter().rect_filled(
            rect,
            10.0,
            egui::Color32::from_rgba_unmultiplied(56, 189, 248, 34),
        );
    } else if response.hovered() {
        ui.painter().rect_filled(
            rect,
            10.0,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18),
        );
    }
    ui.painter().text(
        rect.center_top() + egui::vec2(0.0, 16.0),
        egui::Align2::CENTER_TOP,
        symbol,
        egui::FontId::proportional(28.0),
        CYAN,
    );
    ui.painter().text(
        rect.center_bottom() - egui::vec2(0.0, 8.0),
        egui::Align2::CENTER_BOTTOM,
        label,
        egui::FontId::proportional(12.5),
        egui::Color32::WHITE,
    );
    response
}

fn capacity_color(fraction: f32) -> egui::Color32 {
    if fraction > 0.90 {
        CRIMSON
    } else if fraction > 0.75 {
        AMBER
    } else {
        EMERALD
    }
}

impl eframe::App for GraveyardShellApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_refresh.elapsed() >= Duration::from_secs(1) {
            self.refresh_stats();
            self.update_clock();
        }
        self.process_scan_channel();
        self.handle_shortcuts(ctx);
        ctx.request_repaint_after(Duration::from_millis(250));
        glass_style(ctx);
        draw_desktop_background(ctx);

        egui::TopBottomPanel::top("status-bar")
            .frame(egui::Frame::none().fill(GLASS).inner_margin(8.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("GraveyardOS").strong().size(15.0));
                    ui.label("•");
                    let active = if self.files_open {
                        "Files"
                    } else if self.storage_open {
                        "Storage"
                    } else if self.monitor_open {
                        "Monitor"
                    } else {
                        "Desktop"
                    };
                    ui.label(active);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Restore Windows").clicked() {
                            self.restore_explorer();
                        }
                        ui.label(format!(
                            "RAM {:.1}/{:.1} GB",
                            self.ram_used_gb, self.ram_total_gb
                        ));
                        ui.label(format!("CPU {:.1}%", self.cpu_percent));
                        ui.label(format!("{}  {}", self.clock, self.date));
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                ui.add_space(24.0);
                ui.vertical(|ui| {
                    for (label, symbol, app) in [
                        ("Files", "▱", "files"),
                        ("Storage Analyzer", "◫", "storage"),
                        ("Graveyard Term", ">_", "term"),
                        ("System Monitor", "≋", "monitor"),
                        ("System5050", "↻", "system"),
                    ] {
                        let response =
                            desktop_icon(ui, label, self.selected_icon == Some(app), symbol);
                        if response.clicked() {
                            self.selected_icon = Some(app);
                        }
                        if response.double_clicked() {
                            match app {
                                "files" => self.open_files(None),
                                "storage" => self.open_storage(),
                                "monitor" => self.open_monitor(),
                                "term" => self.spawn_sibling("graveyard-term.exe", &[]),
                                "system" => self.spawn_sibling("system5050.exe", &[]),
                                _ => {}
                            }
                        }
                    }
                });
            });

        if self.files_open && !self.files_minimized {
            let mut open = true;
            egui::Window::new("Files & Folder-Peek")
                .default_size(egui::vec2(760.0, 520.0))
                .min_size(egui::vec2(520.0, 360.0))
                .resizable(true)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Back").clicked() {
                            let path = Path::new(&self.folder_path);
                            if let Some(parent) = path
                                .parent()
                                .filter(|parent| !parent.as_os_str().is_empty())
                            {
                                self.folder_path = parent.to_string_lossy().into_owned();
                                self.spawn_scan();
                            }
                        }
                        if ui.button("Up").clicked() {
                            if let Some(parent) = Path::new(&self.folder_path).parent() {
                                self.folder_path = parent.to_string_lossy().into_owned();
                                self.spawn_scan();
                            }
                        }
                        if ui.button("Home").clicked() {
                            self.folder_path =
                                std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_owned());
                            self.spawn_scan();
                        }
                        if ui.button("Minimize").clicked() {
                            self.files_minimized = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Path");
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut self.folder_path)
                                .desired_width(ui.available_width() - 90.0),
                        );
                        let scan =
                            ui.add_enabled(!self.scan_in_progress, egui::Button::new("Scan"));
                        if scan.clicked()
                            || edit.lost_focus()
                                && ui.input(|input| input.key_pressed(egui::Key::Enter))
                        {
                            self.spawn_scan();
                        }
                    });
                    if self.scan_in_progress {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Scanning in background...");
                        });
                    }
                    if let Some(error) = &self.scan_error {
                        ui.colored_label(CRIMSON, error);
                    }
                    if let Some(report) = &self.scan_report {
                        let total = report["total_bytes"].as_u64().unwrap_or(0) as f64;
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("Total {}", display_size(total)));
                            ui.label(format!(
                                "Files {}",
                                report["file_count"].as_u64().unwrap_or(0)
                            ));
                            ui.label(format!(
                                "Folders {}",
                                report["dir_count"].as_u64().unwrap_or(0)
                            ));
                            ui.label(format!(
                                "Errors {}",
                                report["errors_skipped"].as_u64().unwrap_or(0)
                            ));
                            if report["truncated"].as_bool().unwrap_or(false) {
                                ui.colored_label(AMBER, "TRUNCATED");
                            }
                        });
                        ui.separator();
                        ui.columns(2, |columns| {
                            columns[0].vertical(|ui| {
                                ui.label(egui::RichText::new("Top 5 largest files").strong());
                                if let Some(files) = report["top_files"].as_array() {
                                    for file in files {
                                        let bytes = file["bytes"].as_u64().unwrap_or(0) as f64;
                                        ui.label(format!(
                                            "{}  {}",
                                            display_size(bytes),
                                            file["name"].as_str().unwrap_or("")
                                        ));
                                        ui.add(
                                            egui::ProgressBar::new((bytes / total.max(1.0)) as f32)
                                                .fill(CYAN),
                                        );
                                    }
                                }
                            });
                            columns[1].vertical(|ui| {
                                ui.label(egui::RichText::new("Extensions").strong());
                                if let Some(extensions) = report["extensions"].as_array() {
                                    for extension in extensions {
                                        let bytes = extension["bytes"].as_u64().unwrap_or(0) as f64;
                                        ui.horizontal(|ui| {
                                            ui.label(extension["ext"].as_str().unwrap_or(""));
                                            ui.add(
                                                egui::ProgressBar::new(
                                                    (bytes / total.max(1.0)) as f32,
                                                )
                                                .fill(EMERALD),
                                            );
                                            ui.label(format!(
                                                "{}",
                                                extension["count"].as_u64().unwrap_or(0)
                                            ));
                                        });
                                    }
                                }
                            });
                        });
                        ui.separator();
                        ui.label(egui::RichText::new("Immediate child folders").strong());
                        let child_dirs: Vec<(String, String)> = report["child_dirs"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|directory| {
                                (
                                    directory["name"].as_str().unwrap_or("").to_owned(),
                                    directory["path"].as_str().unwrap_or("").to_owned(),
                                )
                            })
                            .collect();
                        ui.horizontal_wrapped(|ui| {
                            for (name, path) in child_dirs {
                                if ui.button(name).clicked() {
                                    self.folder_path = path;
                                    self.spawn_scan();
                                }
                            }
                        });
                    }
                });
            if !open {
                self.files_open = false;
            }
        }

        if self.storage_open && !self.storage_minimized {
            let mut open = true;
            egui::Window::new("Storage Analyzer")
                .default_size(egui::vec2(680.0, 460.0))
                .min_size(egui::vec2(420.0, 300.0))
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Live mounted disks");
                        if ui.button("Refresh").clicked() {
                            self.refresh_stats();
                        }
                        if ui.button("Minimize").clicked() {
                            self.storage_minimized = true;
                        }
                    });
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for disk_index in 0..self.disk_cards.len() {
                            let disk = self.disk_cards[disk_index].clone();
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}  {}",
                                            disk.name, disk.mount
                                        ))
                                        .strong(),
                                    );
                                    if ui.button("Peek Drive").clicked() {
                                        self.open_files(Some(&disk.mount));
                                        self.spawn_scan();
                                    }
                                });
                                let fraction = if disk.total_gb <= 0.0 {
                                    0.0
                                } else {
                                    (disk.used_gb / disk.total_gb).clamp(0.0, 1.0) as f32
                                };
                                ui.add(
                                    egui::ProgressBar::new(fraction)
                                        .show_percentage()
                                        .fill(capacity_color(fraction)),
                                );
                                ui.label(format!(
                                    "{:.1} GB used  •  {:.1} GB free  •  {:.1} GB total",
                                    disk.used_gb, disk.free_gb, disk.total_gb
                                ));
                            });
                        }
                    });
                });
            if !open {
                self.storage_open = false;
            }
        }

        if self.monitor_open && !self.monitor_minimized {
            let mut open = true;
            egui::Window::new("System Monitor")
                .default_size(egui::vec2(720.0, 520.0))
                .min_size(egui::vec2(520.0, 360.0))
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(format!("CPU {:.1}%", self.cpu_percent));
                        ui.label(format!(
                            "RAM {:.1}/{:.1} GB",
                            self.ram_used_gb, self.ram_total_gb
                        ));
                        if ui.button("Minimize").clicked() {
                            self.monitor_minimized = true;
                        }
                        if ui.button("Refresh").clicked() {
                            self.refresh_stats();
                        }
                    });
                    let available = ui.available_size_before_wrap();
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(available.x, 90.0), egui::Sense::hover());
                    let painter = ui.painter();
                    painter.rect_filled(
                        rect,
                        8.0,
                        egui::Color32::from_rgba_unmultiplied(8, 13, 24, 180),
                    );
                    let history: Vec<f64> = self.cpu_history.iter().copied().collect();
                    for (index, pair) in history.windows(2).enumerate() {
                        let x1 = rect.min.x + rect.width() * index as f32 / 59.0;
                        let x2 = rect.min.x + rect.width() * (index + 1) as f32 / 59.0;
                        let y1 =
                            rect.max.y - rect.height() * (pair[0] as f32 / 100.0).clamp(0.0, 1.0);
                        let y2 =
                            rect.max.y - rect.height() * (pair[1] as f32 / 100.0).clamp(0.0, 1.0);
                        painter.line_segment(
                            [egui::pos2(x1, y1), egui::pos2(x2, y2)],
                            egui::Stroke::new(2.0_f32, CYAN),
                        );
                    }
                    ui.separator();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        egui::Grid::new("process-table")
                            .striped(true)
                            .show(ui, |ui| {
                                ui.strong("PID");
                                ui.strong("Name");
                                ui.strong("RAM MB");
                                ui.strong("CPU %");
                                ui.end_row();
                                for process in &self.processes {
                                    ui.label(process.pid.to_string());
                                    ui.label(&process.name);
                                    ui.label(format!("{:.1}", process.ram_mb));
                                    ui.label(format!("{:.1}", process.cpu));
                                    ui.end_row();
                                }
                            });
                    });
                });
            if !open {
                self.monitor_open = false;
            }
        }

        if self.start_open {
            egui::Window::new("Start")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .fixed_size(egui::vec2(360.0, 420.0))
                .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -74.0))
                .show(ctx, |ui| {
                    ui.label(egui::RichText::new("GraveyardOS").strong().size(18.0));
                    ui.text_edit_singleline(&mut self.start_search);
                    let search = self.start_search.to_ascii_lowercase();
                    let items = [
                        ("Files", "files"),
                        ("Storage", "storage"),
                        ("Terminal", "term"),
                        ("Monitor", "monitor"),
                        ("System5050", "system"),
                        ("Exit Shell", "exit"),
                        ("Restore Explorer", "restore"),
                    ];
                    for (label, action) in items {
                        if !search.is_empty() && !label.to_ascii_lowercase().contains(&search) {
                            continue;
                        }
                        if ui
                            .add(egui::Button::new(label).min_size(egui::vec2(320.0, 34.0)))
                            .clicked()
                        {
                            self.start_open = false;
                            match action {
                                "files" => self.open_files(None),
                                "storage" => self.open_storage(),
                                "monitor" => self.open_monitor(),
                                "term" => self.spawn_sibling("graveyard-term.exe", &[]),
                                "system" => self.spawn_sibling("system5050.exe", &[]),
                                "exit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                                "restore" => self.restore_explorer(),
                                _ => {}
                            }
                        }
                    }
                });
        }

        egui::TopBottomPanel::bottom("dock")
            .frame(egui::Frame::none().inner_margin(egui::Margin::symmetric(0.0, 8.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 58.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let rect = ui.max_rect();
                            ui.painter().rect_filled(rect, 16.0, GLASS);
                            ui.painter().rect_stroke(
                                rect,
                                16.0,
                                egui::Stroke::new(
                                    1.0_f32,
                                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                                ),
                            );
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    if ui.button("Start").clicked() {
                                        self.start_open = !self.start_open;
                                    }
                                    ui.separator();
                                    let dock = [
                                        ("Files", "files", self.files_open),
                                        ("Storage", "storage", self.storage_open),
                                        ("Term", "term", false),
                                        ("Monitor", "monitor", self.monitor_open),
                                        ("5050", "system", false),
                                    ];
                                    for (label, action, open) in dock {
                                        if ui.button(label).clicked() {
                                            match action {
                                                "files" => {
                                                    self.files_open = true;
                                                    self.files_minimized = false;
                                                }
                                                "storage" => self.open_storage(),
                                                "monitor" => self.open_monitor(),
                                                "term" => {
                                                    self.spawn_sibling("graveyard-term.exe", &[])
                                                }
                                                "system" => {
                                                    self.spawn_sibling("system5050.exe", &[])
                                                }
                                                _ => {}
                                            }
                                        }
                                        if open {
                                            let dot_rect = egui::Rect::from_center_size(
                                                ui.min_rect().left_bottom()
                                                    + egui::vec2(ui.min_rect().width() * 0.5, -3.0),
                                                egui::vec2(5.0, 5.0),
                                            );
                                            ui.painter().circle_filled(
                                                dot_rect.center(),
                                                2.5,
                                                CYAN,
                                            );
                                        }
                                    }
                                },
                            );
                        },
                    );
                });
            });

        if let Some((message, created)) = self.toast.clone() {
            if created.elapsed() < Duration::from_secs(5) {
                egui::Window::new("status-toast")
                    .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-18.0, -76.0))
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.colored_label(CRIMSON, "Error");
                            ui.label(message);
                            if ui.button("Dismiss").clicked() {
                                self.toast = None;
                            }
                        });
                    });
            } else {
                self.toast = None;
            }
        }
    }
}

fn main() -> eframe::Result<()> {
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
