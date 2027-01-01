#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod lock_screen;
mod theme;
mod wallpaper;

use apps::{AppEntry, AppScanner};
use eframe::egui::{CentralPanel, Color32, Context, Frame, Key, Rect, Vec2, Window};
use lock_screen::{LockScreen, ScreenState};
use std::time::{SystemTime, UNIX_EPOCH};
use wallpaper::{WallpaperEngine, WallpaperPreset};

struct GraveyardShellApp {
    screen: ScreenState,
    lock_screen: LockScreen,
    wallpaper: WallpaperEngine,
    scanner: AppScanner,
    launcher_open: bool,
    personalize_open: bool,
    power_menu_open: bool,
    search_query: String,
    last_saved_config: wallpaper::ThemeConfig,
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
            power_menu_open: false,
            search_query: String::new(),
            last_saved_config,
        }
    }

    fn persist_theme_if_changed(&mut self) {
        if self.wallpaper.config != self.last_saved_config {
            self.wallpaper.config.save();
            self.last_saved_config = self.wallpaper.config.clone();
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
    }

    fn render_launcher(&mut self, ctx: &Context) {
        let screen = ctx.input(|input| input.screen_rect());
        let width = 620.0_f32;
        let height = 420.0_f32;
        let pos = screen.center() - Vec2::new(width * 0.5, height * 0.5);

        eframe::egui::Area::new("spotlight_launcher".into())
            .fixed_pos(pos)
            .show(ctx, |ui| {
                theme::glass_window_frame(24.0).show(ui, |ui| {
                    ui.set_width(width - 36.0);
                    ui.set_height(height - 36.0);
                    ui.horizontal(|ui| {
                        ui.label("Search");
                        ui.add(
                            eframe::egui::TextEdit::singleline(&mut self.search_query)
                                .desired_width(width - 130.0)
                                .hint_text("Apps, games, and actions"),
                        );
                    });
                    ui.separator();

                    let query = self.search_query.to_lowercase();
                    let mut launched = None;
                    let enter = ctx.input(|input| input.key_pressed(Key::Enter));
                    let escape = ctx.input(|input| input.key_pressed(Key::Escape));

                    if escape {
                        self.launcher_open = false;
                        return;
                    }

                    if query.is_empty()
                        || "personalize".contains(&query)
                        || "settings".contains(&query)
                    {
                        if ui.button("Personalize").clicked() || (enter && query == "personalize") {
                            self.personalize_open = true;
                            launched = Some(LaunchTarget::Builtin);
                        }
                    }
                    if query.is_empty() || "lock screen".contains(&query) || "lock".contains(&query)
                    {
                        if ui.button("Lock Screen").clicked() || (enter && query == "lock screen") {
                            launched = Some(LaunchTarget::Lock);
                        }
                    }

                    let apps: Vec<_> = self
                        .scanner
                        .apps
                        .iter()
                        .filter(|app| app.name.to_lowercase().contains(&query))
                        .take(12)
                        .cloned()
                        .collect();
                    for app in apps {
                        if ui
                            .button(format!("{}  {}", app.category, app.name))
                            .clicked()
                            || (enter && query == app.name.to_lowercase())
                        {
                            launched = Some(LaunchTarget::App(app));
                        }
                    }

                    match launched {
                        Some(LaunchTarget::App(app)) => {
                            apps::launch_app(&app);
                            self.launcher_open = false;
                        }
                        Some(LaunchTarget::Lock) => {
                            self.screen = ScreenState::Locked;
                            self.launcher_open = false;
                        }
                        Some(LaunchTarget::Builtin) => {
                            self.launcher_open = false;
                        }
                        None => {}
                    }
                });
            });
    }

    fn render_personalize(&mut self, ctx: &Context) {
        let mut open = self.personalize_open;
        let mut browse = false;
        Window::new("Personalize")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_size([520.0, 430.0])
            .show(ctx, |ui| {
                ui.label("Wallpaper preset");
                ui.horizontal_wrapped(|ui| {
                    for preset in WallpaperPreset::ALL {
                        let selected = self.wallpaper.config.preset == preset;
                        if ui.selectable_label(selected, preset.label()).clicked() {
                            self.wallpaper.config.preset = preset;
                            self.wallpaper.config.custom_image_path = None;
                            self.wallpaper.reset_custom_image();
                        }
                    }
                });

                ui.add_space(12.0);
                if ui.button("Browse Wallpaper...").clicked() {
                    browse = true;
                }
                if let Some(path) = &self.wallpaper.config.custom_image_path {
                    ui.label(format!("Custom: {}", path));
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
                        if ui
                            .add_sized([48.0, 28.0], eframe::egui::Button::new(name))
                            .clicked()
                        {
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

enum LaunchTarget {
    App(AppEntry),
    Lock,
    Builtin,
}

fn render_top_bar(ctx: &Context, rect: Rect, screen: &mut ScreenState, power_menu_open: &mut bool) {
    let (left, center, right) = (
        rect.left_top() + Vec2::new(24.0, 18.0),
        rect.center_top() + Vec2::new(-170.0, 18.0),
        rect.right_top() + Vec2::new(-360.0, 18.0),
    );
    eframe::egui::Area::new("top_left_status".into())
        .fixed_pos(left)
        .show(ctx, |ui| {
            theme::glass_pill_frame(22.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("||||");
                    ui.label("Workspace");
                });
            });
        });
    eframe::egui::Area::new("top_center_status".into())
        .fixed_pos(center)
        .show(ctx, |ui| {
            theme::glass_pill_frame(22.0).show(ui, |ui| ui.label(current_clock_and_date()));
        });
    eframe::egui::Area::new("top_right_status".into())
        .fixed_pos(right)
        .show(ctx, |ui| {
            theme::glass_pill_frame(22.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Online");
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
    let width = 520.0_f32;
    let pos = rect.center_bottom() - Vec2::new(width * 0.5, 76.0);
    eframe::egui::Area::new("bottom_glass_dock".into())
        .fixed_pos(pos)
        .show(ctx, |ui| {
            theme::glass_pill_frame(24.0).show(ui, |ui| {
                ui.set_min_width(width - 36.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([44.0, 44.0], eframe::egui::Button::new("Search"))
                        .clicked()
                    {
                        *launcher_open = !*launcher_open;
                    }
                    if ui
                        .add_sized([44.0, 44.0], eframe::egui::Button::new("Settings"))
                        .clicked()
                    {
                        *personalize_open = !*personalize_open;
                    }
                    ui.separator();
                    for app in apps.iter().take(6) {
                        let label = app.name.chars().take(2).collect::<String>();
                        if ui
                            .add_sized([44.0, 44.0], eframe::egui::Button::new(label))
                            .clicked()
                        {
                            apps::launch_app(app);
                        }
                    }
                });
            });
        });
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
