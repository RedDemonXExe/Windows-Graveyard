#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod lock_screen;
mod theme;
mod wallpaper;

use apps::{AppEntry, AppScanner};
use eframe::egui::{
    Align2, CentralPanel, Color32, Context, FontId, Frame, Key, Pos2, Rect, Rounding, Sense,
    Stroke, Vec2, Window,
};
use lock_screen::{LockScreen, ScreenState};
use serde::Deserialize;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{ProcessesToUpdate, System};
use wallpaper::{WallpaperEngine, WallpaperPreset};

const DESKTOP_ICON_SIZE: Vec2 = Vec2::new(88.0, 82.0);

struct GraveyardShellApp {
    screen: ScreenState,
    lock_screen: LockScreen,
    wallpaper: WallpaperEngine,
    scanner: AppScanner,
    launcher_open: bool,
    personalize_open: bool,
    explorer_open: bool,
    task_manager_open: bool,
    power_menu_open: bool,
    search_query: String,
    selected_desktop_icon: Option<DesktopIconKind>,
    first_unlock_opened: bool,
    last_saved_config: wallpaper::ThemeConfig,
    explorer: ExplorerState,
    task_manager: TaskManagerState,
}

impl GraveyardShellApp {
    fn new() -> Self {
        let wallpaper = WallpaperEngine::new();
        let last_saved_config = wallpaper.config.clone();
        Self {
            screen: ScreenState::Locked,
            lock_screen: LockScreen::default(),
            wallpaper,
            scanner: AppScanner::new(),
            launcher_open: false,
            personalize_open: false,
            explorer_open: false,
            task_manager_open: false,
            power_menu_open: false,
            search_query: String::new(),
            selected_desktop_icon: None,
            first_unlock_opened: false,
            last_saved_config,
            explorer: ExplorerState::new(),
            task_manager: TaskManagerState::new(),
        }
    }

    fn persist_theme_if_changed(&mut self) {
        if self.wallpaper.config != self.last_saved_config {
            self.wallpaper.config.save();
            self.last_saved_config = self.wallpaper.config.clone();
        }
    }

    fn launch_builtin(&mut self, kind: DesktopIconKind) {
        match kind {
            DesktopIconKind::Explorer => self.explorer_open = true,
            DesktopIconKind::Settings => self.personalize_open = true,
            DesktopIconKind::Terminal => launch_sibling("graveyard-term.exe"),
            DesktopIconKind::TaskManager => self.task_manager_open = true,
            DesktopIconKind::System5050 => launch_sibling("system5050.exe"),
        }
    }
}

impl eframe::App for GraveyardShellApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.scanner.poll();
        let accent = self.wallpaper.config.accent();
        theme::apply_global_glass_theme(ctx, self.wallpaper.config.glass_opacity, accent);

        if ctx.input(|input| input.modifiers.ctrl && input.key_pressed(Key::Space)) {
            self.launcher_open = !self.launcher_open;
            self.search_query.clear();
        }

        match self.screen {
            ScreenState::Locked => {
                self.screen = self.lock_screen.show(ctx, &mut self.wallpaper);
            }
            ScreenState::Unlocked => {
                if !self.first_unlock_opened {
                    self.explorer_open = true;
                    self.first_unlock_opened = true;
                }
                self.render_unlocked(ctx);
            }
        }

        self.persist_theme_if_changed();
    }
}

impl GraveyardShellApp {
    fn render_unlocked(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::none())
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                self.wallpaper.show(ctx, rect);
                render_top_bar(ctx, rect, &mut self.screen, &mut self.power_menu_open);
                render_desktop_icons(ctx, rect, &mut self.selected_desktop_icon);
                render_dock(
                    ctx,
                    rect,
                    &mut self.launcher_open,
                    &mut self.personalize_open,
                    &self.scanner.apps,
                );
            });

        if self.launcher_open {
            self.render_launcher(ctx);
        }
        if self.personalize_open {
            self.render_personalize(ctx);
        }
        if self.explorer_open {
            self.explorer.show(ctx, &mut self.explorer_open);
        }
        if self.task_manager_open {
            self.task_manager.show(ctx, &mut self.task_manager_open);
        }

        if let Some(kind) = self.take_desktop_launch() {
            self.launch_builtin(kind);
        }
    }

    fn take_desktop_launch(&mut self) -> Option<DesktopIconKind> {
        let kind = ctx_desktop_launch();
        if kind.is_some() {
            ctx_clear_desktop_launch();
        }
        kind
    }

    fn render_launcher(&mut self, ctx: &Context) {
        let screen = ctx.input(|input| input.screen_rect());
        let width = 720.0;
        let height = 430.0;
        let pos = screen.center() - Vec2::new(width * 0.5, height * 0.5);
        let escape = ctx.input(|input| input.key_pressed(Key::Escape));
        let enter = ctx.input(|input| input.key_pressed(Key::Enter));
        if escape {
            self.launcher_open = false;
            return;
        }

        let mut launch_app = None;
        let mut launch_builtin = None;
        eframe::egui::Area::new("spotlight_launcher".into())
            .fixed_pos(pos)
            .show(ctx, |ui| {
                theme::glass_window_frame(24.0).show(ui, |ui| {
                    ui.set_width(width - 36.0);
                    ui.set_height(height - 36.0);
                    ui.add(
                        eframe::egui::TextEdit::singleline(&mut self.search_query)
                            .desired_width(width - 72.0)
                            .hint_text("Search Windows apps and GraveyardOS"),
                    );
                    ui.separator();
                    let query = self.search_query.to_lowercase();
                    let mut matches = Vec::new();
                    for kind in DesktopIconKind::ALL {
                        if query.is_empty() || kind.label().to_lowercase().contains(&query) {
                            matches.push(LauncherEntry::Builtin(kind));
                        }
                    }
                    for app in &self.scanner.apps {
                        if query.is_empty() || app.name.to_lowercase().contains(&query) {
                            matches.push(LauncherEntry::App(app.clone()));
                        }
                    }

                    eframe::egui::ScrollArea::vertical()
                        .max_height(height - 130.0)
                        .show(ui, |ui| {
                            for (index, entry) in matches.iter().take(30).enumerate() {
                                let label = match entry {
                                    LauncherEntry::Builtin(kind) => kind.label().to_owned(),
                                    LauncherEntry::App(app) => app.name.clone(),
                                };
                                let response = ui
                                    .add_sized(
                                        [width - 72.0, 34.0],
                                        eframe::egui::Button::new(label),
                                    )
                                    .on_hover_text(match entry {
                                        LauncherEntry::Builtin(_) => {
                                            "GraveyardOS built-in".to_owned()
                                        }
                                        LauncherEntry::App(app) => {
                                            format!("{} — {}", app.category, app.path.display())
                                        }
                                    });
                                if response.clicked() || (enter && index == 0) {
                                    match entry {
                                        LauncherEntry::Builtin(kind) => {
                                            launch_builtin = Some(*kind);
                                        }
                                        LauncherEntry::App(app) => launch_app = Some(app.clone()),
                                    }
                                }
                            }
                        });
                });
            });

        if let Some(kind) = launch_builtin {
            self.launch_builtin(kind);
            self.launcher_open = false;
        }
        if let Some(app) = launch_app {
            apps::launch_app(&app);
            self.launcher_open = false;
        }
    }

    fn render_personalize(&mut self, ctx: &Context) {
        let mut open = self.personalize_open;
        let mut browse = false;
        Window::new("Personalize")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([620.0, 480.0])
            .show(ctx, |ui| {
                ui.heading("Wallpaper");
                eframe::egui::Grid::new("wallpaper_presets")
                    .spacing(Vec2::new(10.0, 10.0))
                    .show(ui, |ui| {
                        for preset in WallpaperPreset::ALL {
                            let selected = self.wallpaper.config.preset == preset;
                            let response = ui.add_sized(
                                [116.0, 72.0],
                                eframe::egui::Button::new(preset.label()).selected(selected),
                            );
                            if response.clicked() {
                                self.wallpaper.config.preset = preset;
                                self.wallpaper.config.custom_image_path = None;
                                self.wallpaper.reset_custom_image();
                            }
                        }
                    });

                ui.add_space(12.0);
                if ui.button("Browse Custom Image (.png/.jpg)").clicked() {
                    browse = true;
                }
                if let Some(path) = &self.wallpaper.config.custom_image_path {
                    ui.label(format!("Custom wallpaper: {path}"));
                }

                ui.add_space(12.0);
                ui.label("Glass Opacity");
                ui.add(
                    eframe::egui::Slider::new(
                        &mut self.wallpaper.config.glass_opacity,
                        0.45..=0.98,
                    )
                    .step_by(0.01),
                );

                ui.add_space(12.0);
                ui.label("Accent Color");
                ui.horizontal(|ui| {
                    for (name, color) in [
                        ("Sky", theme::ACCENT_CYAN),
                        ("Violet", theme::ACCENT_VIOLET),
                        ("Emerald", theme::ACCENT_EMERALD),
                        ("Rose", Color32::from_rgb(251, 113, 133)),
                        ("Amber", Color32::from_rgb(251, 191, 36)),
                    ] {
                        let response = ui.add_sized([54.0, 30.0], eframe::egui::Button::new(name));
                        if response.clicked() {
                            self.wallpaper.config.set_accent(color);
                        }
                    }
                });
            });
        self.personalize_open = open;

        if browse {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Wallpaper", &["png", "jpg", "jpeg"])
                .pick_file()
            {
                self.wallpaper.load_custom(path);
            }
        }
    }
}

enum LauncherEntry {
    Builtin(DesktopIconKind),
    App(AppEntry),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DesktopIconKind {
    Explorer,
    Settings,
    Terminal,
    TaskManager,
    System5050,
}

impl DesktopIconKind {
    const ALL: [Self; 5] = [
        Self::Explorer,
        Self::Settings,
        Self::Terminal,
        Self::TaskManager,
        Self::System5050,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Explorer => "File Explorer",
            Self::Settings => "Settings",
            Self::Terminal => "Terminal",
            Self::TaskManager => "Task Manager",
            Self::System5050 => "System5050",
        }
    }
}

thread_local! {
    static DESKTOP_LAUNCH: std::cell::Cell<Option<DesktopIconKind>> =
        const { std::cell::Cell::new(None) };
}

fn ctx_desktop_launch() -> Option<DesktopIconKind> {
    DESKTOP_LAUNCH.with(|slot| slot.get())
}

fn ctx_clear_desktop_launch() {
    DESKTOP_LAUNCH.with(|slot| slot.set(None));
}

fn render_desktop_icons(ctx: &Context, rect: Rect, selected: &mut Option<DesktopIconKind>) {
    let mut launch = None;
    eframe::egui::Area::new("desktop_icon_grid".into())
        .fixed_pos(rect.left_top() + Vec2::new(18.0, 82.0))
        .show(ctx, |ui| {
            ui.set_width(DESKTOP_ICON_SIZE.x);
            for kind in DesktopIconKind::ALL {
                let response = ui
                    .allocate_response(DESKTOP_ICON_SIZE, Sense::click())
                    .on_hover_text(kind.label());
                let hovered = response.hovered();
                let highlighted = selected.as_ref() == Some(&kind) || hovered;
                let fill = if highlighted {
                    Color32::from_rgba_unmultiplied(18, 25, 42, 190)
                } else {
                    Color32::from_rgba_unmultiplied(18, 25, 42, 110)
                };
                ui.painter()
                    .rect_filled(response.rect, Rounding::same(18.0), fill);
                ui.painter().rect_stroke(
                    response.rect,
                    Rounding::same(18.0),
                    Stroke::new(1.0_f32, theme::glass_rim()),
                );
                draw_vector_icon(
                    ui.painter(),
                    kind,
                    response.rect.center_top() + Vec2::new(0.0, 20.0),
                    27.0,
                    theme::ACCENT_CYAN,
                );
                ui.painter().text(
                    response.rect.center_bottom() - Vec2::new(0.0, 8.0),
                    Align2::CENTER_BOTTOM,
                    kind.label(),
                    FontId::proportional(13.0),
                    Color32::from_rgb(241, 245, 249),
                );
                if response.clicked() {
                    *selected = Some(kind);
                }
                if response.double_clicked() {
                    launch = Some(kind);
                }
                ui.add_space(10.0);
            }
        });

    if let Some(kind) = launch {
        DESKTOP_LAUNCH.with(|slot| slot.set(Some(kind)));
    }
}

fn render_top_bar(ctx: &Context, rect: Rect, screen: &mut ScreenState, power_menu_open: &mut bool) {
    eframe::egui::Area::new("top_left_status".into())
        .fixed_pos(rect.left_top() + Vec2::new(24.0, 18.0))
        .show(ctx, |ui| {
            theme::glass_pill_frame(22.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("GraveyardOS");
                    ui.label("G-5050");
                });
            });
        });

    eframe::egui::Area::new("top_center_status".into())
        .fixed_pos(rect.center_top() + Vec2::new(-110.0, 18.0))
        .show(ctx, |ui| {
            theme::glass_pill_frame(22.0).show(ui, |ui| ui.label(current_clock_and_date()));
        });

    eframe::egui::Area::new("top_right_status".into())
        .fixed_pos(rect.right_top() + Vec2::new(-300.0, 18.0))
        .show(ctx, |ui| {
            theme::glass_pill_frame(22.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Active");
                    if ui.button("Lock").clicked() {
                        *screen = ScreenState::Locked;
                    }
                    if ui.button("Power").clicked() {
                        *power_menu_open = !*power_menu_open;
                    }
                });
            });
        });

    if *power_menu_open {
        eframe::egui::Area::new("desktop_power_menu".into())
            .fixed_pos(rect.right_top() + Vec2::new(-250.0, 72.0))
            .show(ctx, |ui| {
                theme::glass_window_frame(20.0).show(ui, |ui| {
                    ui.set_min_width(210.0);
                    if ui.button("Lock Screen").clicked() {
                        *screen = ScreenState::Locked;
                        *power_menu_open = false;
                    }
                    if ui.button("Exit").clicked() {
                        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
                    }
                });
            });
    }
}

fn render_dock(
    ctx: &Context,
    rect: Rect,
    launcher_open: &mut bool,
    personalize_open: &mut bool,
    apps: &[AppEntry],
) {
    const DOCK_WIDTH: f32 = 580.0;
    let pos = rect.center_bottom() - Vec2::new(DOCK_WIDTH * 0.5, 76.0);
    eframe::egui::Area::new("bottom_glass_dock".into())
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let response = ui.allocate_response(Vec2::new(DOCK_WIDTH, 64.0), Sense::hover());
            ui.painter()
                .rect_filled(response.rect, Rounding::same(24.0), theme::glass_fill());
            ui.painter()
                .rect_stroke(response.rect, Rounding::same(24.0), theme::rim_stroke());
            let icons = [
                (DockAction::Spotlight, "Start / Search"),
                (DockAction::Explorer, "File Explorer"),
                (DockAction::Terminal, "Terminal"),
                (DockAction::TaskManager, "Task Manager"),
                (DockAction::Personalize, "Personalize"),
            ];
            let gap = 12.0;
            let icon_width = 44.0;
            let total = icons.len() as f32 * icon_width + (icons.len() - 1) as f32 * gap;
            let mut cursor = response.rect.center().x - total * 0.5;
            let center_y = response.rect.center().y;
            for (action, label) in icons {
                let icon_rect = Rect::from_center_size(
                    Pos2::new(cursor + icon_width * 0.5, center_y),
                    Vec2::splat(icon_width),
                );
                let hover = ui
                    .interact(icon_rect, ui.id().with(label), Sense::click())
                    .on_hover_text(label);
                if hover.hovered() {
                    ui.painter().rect_filled(
                        icon_rect,
                        Rounding::same(14.0),
                        Color32::from_rgba_unmultiplied(28, 38, 58, 210),
                    );
                }
                draw_dock_icon(
                    ui.painter(),
                    action,
                    icon_rect.center(),
                    21.0,
                    theme::ACCENT_CYAN,
                );
                if hover.clicked() {
                    match action {
                        DockAction::Spotlight => *launcher_open = !*launcher_open,
                        DockAction::Explorer => {
                            DESKTOP_LAUNCH.with(|slot| slot.set(Some(DesktopIconKind::Explorer)))
                        }
                        DockAction::Terminal => launch_sibling("graveyard-term.exe"),
                        DockAction::TaskManager => {
                            DESKTOP_LAUNCH.with(|slot| slot.set(Some(DesktopIconKind::TaskManager)))
                        }
                        DockAction::Personalize => *personalize_open = !*personalize_open,
                    }
                }
                cursor += icon_width + gap;
            }

            for app in apps.iter().take(3) {
                let icon_rect = Rect::from_center_size(
                    Pos2::new(cursor + icon_width * 0.5, center_y),
                    Vec2::splat(icon_width),
                );
                let hover = ui
                    .interact(icon_rect, ui.id().with(&app.name), Sense::click())
                    .on_hover_text(&app.name);
                if hover.hovered() {
                    ui.painter().rect_filled(
                        icon_rect,
                        Rounding::same(14.0),
                        Color32::from_rgba_unmultiplied(28, 38, 58, 210),
                    );
                }
                draw_folder(ui.painter(), icon_rect.center(), 21.0, theme::ACCENT_CYAN);
                if hover.clicked() {
                    apps::launch_app(app);
                }
                cursor += icon_width + gap;
            }
        });
}

#[derive(Clone, Copy)]
enum DockAction {
    Spotlight,
    Explorer,
    Terminal,
    TaskManager,
    Personalize,
}

fn draw_vector_icon(
    painter: &eframe::egui::Painter,
    kind: DesktopIconKind,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    match kind {
        DesktopIconKind::Explorer => draw_folder(painter, center, size, color),
        DesktopIconKind::Settings => draw_gear(painter, center, size, color),
        DesktopIconKind::Terminal => draw_terminal(painter, center, size, color),
        DesktopIconKind::TaskManager => draw_pulse(painter, center, size, color),
        DesktopIconKind::System5050 => draw_shield(painter, center, size, color),
    }
}

fn draw_dock_icon(
    painter: &eframe::egui::Painter,
    action: DockAction,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    match action {
        DockAction::Spotlight => draw_search(painter, center, size, color),
        DockAction::Explorer => draw_folder(painter, center, size, color),
        DockAction::Terminal => draw_terminal(painter, center, size, color),
        DockAction::TaskManager => draw_pulse(painter, center, size, color),
        DockAction::Personalize => draw_gear(painter, center, size, color),
    }
}

fn draw_folder(painter: &eframe::egui::Painter, center: Pos2, size: f32, color: Color32) {
    let w = size * 1.15;
    let h = size * 0.78;
    painter.rect_filled(
        Rect::from_center_size(center + Vec2::new(0.0, h * 0.12), Vec2::new(w, h * 0.72)),
        Rounding::same(4.0),
        color,
    );
    painter.rect_filled(
        Rect::from_center_size(
            center - Vec2::new(w * 0.22, h * 0.28),
            Vec2::new(w * 0.48, h * 0.26),
        ),
        Rounding::same(3.0),
        color,
    );
}

fn draw_gear(painter: &eframe::egui::Painter, center: Pos2, size: f32, color: Color32) {
    painter.circle_filled(center, size * 0.48, color);
    painter.circle_filled(
        center,
        size * 0.21,
        Color32::from_rgba_unmultiplied(18, 25, 42, 255),
    );
    for i in 0..8 {
        let angle = i as f32 * std::f32::consts::TAU / 8.0;
        let offset = Vec2::new(angle.cos(), angle.sin()) * size * 0.43;
        painter.rect_filled(
            Rect::from_center_size(center + offset, Vec2::new(size * 0.18, size * 0.30)),
            Rounding::same(2.0),
            color,
        );
    }
}

fn draw_terminal(painter: &eframe::egui::Painter, center: Pos2, size: f32, color: Color32) {
    let stroke = Stroke::new(size * 0.09, color);
    painter.line_segment(
        [
            center + Vec2::new(-size * 0.38, -size * 0.18),
            center + Vec2::new(-size * 0.12, 0.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            center + Vec2::new(-size * 0.12, 0.0),
            center + Vec2::new(-size * 0.38, size * 0.18),
        ],
        stroke,
    );
    painter.line_segment(
        [
            center + Vec2::new(size * 0.02, size * 0.22),
            center + Vec2::new(size * 0.42, size * 0.22),
        ],
        stroke,
    );
}

fn draw_pulse(painter: &eframe::egui::Painter, center: Pos2, size: f32, color: Color32) {
    painter.rect_filled(
        Rect::from_center_size(center, Vec2::new(size * 1.05, size * 0.82)),
        Rounding::same(5.0),
        color,
    );
    let inner = Color32::from_rgba_unmultiplied(18, 25, 42, 255);
    let points = [
        center + Vec2::new(-size * 0.43, size * 0.08),
        center + Vec2::new(-size * 0.18, size * 0.08),
        center + Vec2::new(-size * 0.02, -size * 0.20),
        center + Vec2::new(size * 0.16, size * 0.24),
        center + Vec2::new(size * 0.43, size * 0.08),
    ];
    painter.add(eframe::egui::Shape::line(
        points.to_vec(),
        Stroke::new(size * 0.08, inner),
    ));
}

fn draw_shield(painter: &eframe::egui::Painter, center: Pos2, size: f32, color: Color32) {
    let points = vec![
        center + Vec2::new(0.0, -size * 0.48),
        center + Vec2::new(size * 0.42, -size * 0.28),
        center + Vec2::new(size * 0.34, size * 0.22),
        center + Vec2::new(0.0, size * 0.48),
        center + Vec2::new(-size * 0.34, size * 0.22),
        center + Vec2::new(-size * 0.42, -size * 0.28),
    ];
    painter.add(eframe::egui::Shape::convex_polygon(
        points,
        color,
        Stroke::NONE,
    ));
    painter.circle_filled(
        center,
        size * 0.13,
        Color32::from_rgba_unmultiplied(18, 25, 42, 255),
    );
}

fn draw_search(painter: &eframe::egui::Painter, center: Pos2, size: f32, color: Color32) {
    painter.circle_filled(
        center - Vec2::new(size * 0.14, size * 0.14),
        size * 0.31,
        color,
    );
    painter.circle_filled(
        center - Vec2::new(size * 0.14, size * 0.14),
        size * 0.19,
        Color32::from_rgba_unmultiplied(18, 25, 42, 255),
    );
    painter.line_segment(
        [
            center + Vec2::new(size * 0.12, size * 0.12),
            center + Vec2::new(size * 0.43, size * 0.43),
        ],
        Stroke::new(size * 0.12, color),
    );
}

fn launch_sibling(name: &str) {
    let path = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|parent| parent.join(name)))
        .unwrap_or_else(|| PathBuf::from(name));
    let _ = std::process::Command::new(path).spawn();
}

fn current_clock_and_date() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let day_seconds = seconds % 86_400;
    format!(
        "{:02}:{:02}  {}",
        day_seconds / 3_600,
        (day_seconds % 3_600) / 60,
        utc_date(seconds / 86_400)
    )
}

fn utc_date(days_since_epoch: u64) -> String {
    let z = days_since_epoch as i64 + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_097) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    year += i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[derive(Debug, Deserialize)]
struct ScanReport {
    path: String,
    total_bytes: u64,
    file_count: u64,
    dir_count: u64,
    top_files: Vec<FileSummary>,
    extensions: Vec<ExtensionSummary>,
    child_dirs: Vec<ChildDirectory>,
}

#[derive(Debug, Deserialize)]
struct FileSummary {
    name: String,
    bytes: u64,
}

#[derive(Debug, Deserialize)]
struct ExtensionSummary {
    ext: String,
    count: usize,
    bytes: u64,
}

#[derive(Clone, Debug, Deserialize)]
struct ChildDirectory {
    name: String,
    path: String,
}

struct ExplorerState {
    path_text: String,
    report: Option<ScanReport>,
    pending_path: Option<String>,
    receiver: Option<Receiver<Result<ScanReport, String>>>,
    busy: bool,
}

impl ExplorerState {
    fn new() -> Self {
        let path = default_explorer_path();
        let mut state = Self {
            path_text: path.to_string_lossy().into_owned(),
            report: None,
            pending_path: None,
            receiver: None,
            busy: false,
        };
        state.request_scan(state.path_text.clone());
        state
    }

    fn request_scan(&mut self, path: String) {
        self.pending_path = Some(path.clone());
        self.busy = true;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = run_fs_scan(&path);
            let _ = tx.send(result);
        });
        self.receiver = Some(rx);
    }

    fn poll(&mut self) {
        let result = self.receiver.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(result) = result {
            match result {
                Ok(report) => {
                    self.path_text = report.path.clone();
                    self.report = Some(report);
                }
                Err(error) => {
                    self.report = None;
                    self.pending_path = None;
                    eprintln!("graveyard-fs: {error}");
                }
            }
            self.busy = false;
            self.receiver = None;
        }
    }

    fn show(&mut self, ctx: &Context, open: &mut bool) {
        self.poll();
        Window::new("File Explorer")
            .open(open)
            .resizable(true)
            .default_size([860.0, 560.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Desktop").clicked() {
                        self.request_scan(desktop_path().to_string_lossy().into_owned());
                    }
                    if ui.button("Downloads").clicked() {
                        self.request_scan(downloads_path().to_string_lossy().into_owned());
                    }
                    if ui.button("Documents").clicked() {
                        self.request_scan(documents_path().to_string_lossy().into_owned());
                    }
                    if ui.button("This PC").clicked() {
                        self.request_scan(root_path().to_string_lossy().into_owned());
                    }
                });

                ui.horizontal(|ui| {
                    let response = ui.add(
                        eframe::egui::TextEdit::singleline(&mut self.path_text)
                            .desired_width(620.0),
                    );
                    if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                        self.request_scan(self.path_text.clone());
                    }
                });
                if self.busy {
                    ui.label("Scanning in the background...");
                }

                let report = self.report.as_ref();
                let mut drill = None;
                if let Some(report) = report {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(format!("{} files", report.file_count));
                        ui.label(format!("{} directories", report.dir_count));
                        ui.label(format!("{:.1} MB", report.total_bytes as f64 / 1_048_576.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Extensions");
                        ui.label("Folder breakdown");
                    });
                    ui.columns(2, |columns| {
                        let total = report
                            .extensions
                            .iter()
                            .map(|item| item.bytes)
                            .sum::<u64>()
                            .max(1);
                        for item in &report.extensions {
                            columns[0].horizontal(|ui| {
                                ui.label(format!("{} ({})", item.ext, item.count));
                                let fraction = item.bytes as f32 / total as f32;
                                ui.add(
                                    eframe::egui::ProgressBar::new(fraction).desired_width(170.0),
                                );
                            });
                        }
                        let total = report.total_bytes.max(1);
                        for item in &report.top_files {
                            columns[1].horizontal(|ui| {
                                ui.label(&item.name);
                                let fraction = item.bytes as f32 / total as f32;
                                ui.add(
                                    eframe::egui::ProgressBar::new(fraction).desired_width(170.0),
                                );
                            });
                        }
                    });
                    ui.separator();
                    ui.label("Folders");
                    eframe::egui::ScrollArea::vertical()
                        .max_height(210.0)
                        .show(ui, |ui| {
                            for directory in &report.child_dirs {
                                if ui.button(&directory.name).clicked() {
                                    drill = Some(directory.path.clone());
                                }
                            }
                        });
                }
                if let Some(path) = drill {
                    self.request_scan(path);
                }
            });
    }
}

fn run_fs_scan(path: &str) -> Result<ScanReport, String> {
    let binary = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|parent| parent.join("graveyard-fs.exe")))
        .unwrap_or_else(|| PathBuf::from("graveyard-fs.exe"));
    let output = std::process::Command::new(binary)
        .args(["--path", path, "--json"])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
}

fn default_explorer_path() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| root_path())
}

fn root_path() -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(r"C:\")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/")
    }
}

fn desktop_path() -> PathBuf {
    default_explorer_path().join("Desktop")
}

fn downloads_path() -> PathBuf {
    default_explorer_path().join("Downloads")
}

fn documents_path() -> PathBuf {
    default_explorer_path().join("Documents")
}

struct TaskManagerState {
    system: System,
    cpu_samples: VecDeque<f32>,
    last_refresh: Instant,
}

impl TaskManagerState {
    fn new() -> Self {
        let mut system = System::new_all();
        system.refresh_all();
        Self {
            system,
            cpu_samples: VecDeque::with_capacity(60),
            last_refresh: Instant::now(),
        }
    }

    fn refresh(&mut self) {
        if self.last_refresh.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.system.refresh_processes(ProcessesToUpdate::All, true);
        self.system.refresh_cpu_usage();
        self.cpu_samples.push_back(self.system.global_cpu_usage());
        if self.cpu_samples.len() > 60 {
            self.cpu_samples.pop_front();
        }
        self.last_refresh = Instant::now();
    }

    fn show(&mut self, ctx: &Context, open: &mut bool) {
        self.refresh();
        let cpu = self.system.global_cpu_usage();
        let ram_used = self.system.used_memory();
        let ram_total = self.system.total_memory();
        let ram_fraction = if ram_total == 0 {
            0.0
        } else {
            ram_used as f32 / ram_total as f32
        };
        Window::new("Task Manager")
            .open(open)
            .resizable(true)
            .default_size([760.0, 520.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("CPU {cpu:.1}%"));
                    ui.label(format!(
                        "RAM {:.1} / {:.1} GB",
                        ram_used as f64 / 1_073_741_824.0,
                        ram_total as f64 / 1_073_741_824.0
                    ));
                });
                ui.add(eframe::egui::ProgressBar::new(ram_fraction).desired_width(690.0));
                let (response, painter) =
                    ui.allocate_painter(Vec2::new(690.0, 110.0), Sense::hover());
                painter.rect_filled(
                    response.rect,
                    Rounding::same(12.0),
                    Color32::from_rgba_unmultiplied(14, 20, 34, 235),
                );
                draw_sparkline(&painter, response.rect, &self.cpu_samples);
                ui.separator();
                eframe::egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| {
                        eframe::egui::Grid::new("process_table")
                            .striped(true)
                            .min_col_width(120.0)
                            .show(ui, |ui| {
                                ui.label("PID");
                                ui.label("Process");
                                ui.label("CPU");
                                ui.label("RAM");
                                ui.label("");
                                ui.end_row();
                                let mut processes: Vec<_> =
                                    self.system.processes().values().collect();
                                processes.sort_by(|left, right| right.memory().cmp(&left.memory()));
                                for process in processes.into_iter().take(200) {
                                    ui.label(process.pid().to_string());
                                    ui.label(process.name().to_string_lossy());
                                    ui.label(format!("{:.1}%", process.cpu_usage()));
                                    ui.label(format!(
                                        "{:.1} MB",
                                        process.memory() as f64 / 1_048_576.0
                                    ));
                                    if ui
                                        .add(eframe::egui::Button::new("Kill"))
                                        .on_hover_text("Terminate process")
                                        .clicked()
                                    {
                                        process.kill();
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            });
    }
}

fn draw_sparkline(painter: &eframe::egui::Painter, rect: Rect, samples: &VecDeque<f32>) {
    if samples.len() < 2 {
        return;
    }
    let step = rect.width() / (samples.len().saturating_sub(1) as f32);
    let mut points = Vec::with_capacity(samples.len());
    for (index, sample) in samples.iter().enumerate() {
        let x = rect.left() + index as f32 * step;
        let y = rect.bottom() - rect.height() * sample.clamp(0.0, 100.0) / 100.0;
        points.push(Pos2::new(x, y));
    }
    painter.add(eframe::egui::Shape::line(
        points,
        Stroke::new(2.0_f32, theme::ACCENT_CYAN),
    ));
}

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_maximized(true),
        ..Default::default()
    };
    eframe::run_native(
        "GraveyardOS G-5050",
        native_options,
        Box::new(|_| Ok(Box::new(GraveyardShellApp::new()))),
    )
}
