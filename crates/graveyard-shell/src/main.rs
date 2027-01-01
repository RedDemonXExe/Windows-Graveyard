#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod lock_screen;
mod theme;

use eframe::egui;
use eframe::egui::{CentralPanel, Color32, Context, Frame, Vec2};
use lock_screen::{LockScreen, ScreenState};
use std::time::{SystemTime, UNIX_EPOCH};

struct GraveyardShellApp {
    screen: ScreenState,
    lock_screen: LockScreen,
}

impl GraveyardShellApp {
    fn new() -> Self {
        Self {
            screen: ScreenState::Locked,
            lock_screen: LockScreen::default(),
        }
    }
}

impl eframe::App for GraveyardShellApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        match self.screen {
            ScreenState::Locked => {
                self.screen = self.lock_screen.show(ctx);
            }
            ScreenState::Unlocked => {
                render_unlocked(ctx, &mut self.screen);
            }
        }
    }
}

fn render_unlocked(ctx: &Context, screen: &mut ScreenState) {
    CentralPanel::default()
        .frame(Frame::none())
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            let painter = ui.painter();
            painter.rect_filled(rect, 0.0, Color32::from_rgb(8, 16, 29));
            painter.rect_filled(
                egui::Rect::from_min_size(rect.left_top(), Vec2::new(rect.width() * 0.72, rect.height())),
                0.0,
                Color32::from_rgb(18, 48, 78),
            );
            painter.rect_filled(
                egui::Rect::from_min_size(rect.center_top(), Vec2::new(rect.width() * 0.5, rect.height())),
                0.0,
                Color32::from_rgb(43, 27, 83),
            );

            egui::Area::new("top_pill_bar".into())
                .fixed_pos(rect.left_top() + Vec2::new(24.0, 20.0))
                .show(ctx, |ui| {
                    theme::glass_pill_frame(22.0).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Graveyard Workspace");
                            ui.separator();
                            ui.label(current_clock_and_date());
                            ui.separator();
                            ui.label("System5050 | Online");
                            if ui.button("Lock").clicked() {
                                *screen = ScreenState::Locked;
                            }
                        });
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
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_maximized(true),
        ..Default::default()
    };
    eframe::run_native(
        "Graveyard Windows 11 5050",
        native_options,
        Box::new(|_| Ok(Box::new(GraveyardShellApp::new()))),
    )
}
