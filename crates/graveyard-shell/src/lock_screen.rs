use crate::theme::{
    accent_emphasis, glass_pill_frame, glass_window_frame, ACCENT_CYAN, ACCENT_EMERALD,
    ACCENT_VIOLET, GLASS_FILL,
};
use eframe::egui::{
    Align, Align2, Area, CentralPanel, Color32, Context, FontId, Key, Layout, Order, Pos2, Rect,
    Sense, Stroke, TextEdit, Vec2,
};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScreenState {
    Locked,
    Unlocked,
}

pub struct LockScreen {
    pin: String,
    status: String,
    power_menu_open: bool,
}

impl Default for LockScreen {
    fn default() -> Self {
        Self {
            pin: String::new(),
            status: "Locked".to_owned(),
            power_menu_open: false,
        }
    }
}

impl LockScreen {
    pub fn show(&mut self, ctx: &Context) -> ScreenState {
        let (clock, date) = current_clock_and_date();
        let mut unlocked = false;

        CentralPanel::default()
            .frame(eframe::egui::Frame::none())
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                draw_background(ui.painter(), rect);

                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.add_space(rect.height() * 0.10);
                    ui.allocate_ui(Vec2::new(360.0, 88.0), |ui| {
                        let response = ui.allocate_response(
                            Vec2::new(360.0, 88.0),
                            Sense::hover(),
                        );
                        ui.painter().add(glass_pill_frame(24.0).paint(response.rect));
                        ui.painter().text(
                            response.rect.center_top() + Vec2::new(0.0, 14.0),
                            Align2::CENTER_TOP,
                            &clock,
                            FontId::proportional(42.0),
                            Color32::from_rgba_unmultiplied(245, 248, 255, 245),
                        );
                        ui.painter().text(
                            response.rect.center_bottom() - Vec2::new(0.0, 11.0),
                            Align2::CENTER_BOTTOM,
                            &date,
                            FontId::proportional(15.0),
                            Color32::from_rgba_unmultiplied(210, 220, 238, 225),
                        );
                    });

                    ui.add_space(58.0);
                    draw_avatar(ui.painter(), ui.next_widget_position() + Vec2::new(0.0, 31.0));
                    ui.add_space(70.0);
                    ui.label("Graveyard User");
                    ui.add_space(10.0);

                    let enter_pressed = ctx.input(|input| input.key_pressed(Key::Enter));
                    ui.allocate_ui(Vec2::new(390.0, 52.0), |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.allocate_ui(Vec2::new(360.0, 88.0), |ui| {
                                let frame = glass_pill_frame(22.0);
                                frame.show(ui, |ui| {
                                    ui.set_min_width(285.0);
                                    let response = ui.add(
                                        TextEdit::singleline(&mut self.pin)
                                            .password(true)
                                            .hint_text("Password")
                                            .desired_width(245.0),
                                    );
                                    let unlock = ui
                                        .add_sized([46.0, 46.0], eframe::egui::Button::new("→"))
                                        .clicked();
                                    if unlock || (enter_pressed && response.has_focus()) {
                                        unlocked = true;
                                        self.status = "Unlocked".to_owned();
                                    }
                                });
                            });
                        });
                    });
                    ui.add_space(8.0);
                    ui.label(&self.status);
                });

                draw_bottom_pills(ctx, rect, &mut self.power_menu_open, &mut self.status);
            });

        if unlocked {
            ScreenState::Unlocked
        } else {
            ScreenState::Locked
        }
    }
}

fn draw_background(painter: &eframe::egui::Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, Color32::from_rgb(10, 18, 34));
    let bands = [
        (rect.left_top(), Vec2::new(rect.width() * 0.55, rect.height()), Color32::from_rgb(23, 58, 94)),
        (rect.center_top(), Vec2::new(rect.width() * 0.55, rect.height()), accent_emphasis(ACCENT_VIOLET)),
        (rect.left_bottom() - Vec2::new(0.0, rect.height() * 0.28), Vec2::new(rect.width(), rect.height() * 0.28), Color32::from_rgb(17, 50, 71)),
    ];
    for (top_left, size, color) in bands {
        painter.rect_filled(Rect::from_min_size(top_left, size), 0.0, color);
    }
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(8, 12, 24, 35));
}

fn draw_avatar(painter: &eframe::egui::Painter, center: Pos2) {
    let radius = 31.0;
    painter.circle_filled(center, radius + 2.0, GLASS_FILL);
    painter.circle_stroke(center, radius + 2.0, Stroke::new(1.0_f32, ACCENT_CYAN));
    painter.circle_filled(center - Vec2::new(0.0, 8.0), 10.0, accent_emphasis(ACCENT_CYAN));
    painter.circle_filled(center + Vec2::new(0.0, 10.0), 18.0, accent_emphasis(ACCENT_EMERALD));
}

fn draw_bottom_pills(ctx: &Context, rect: Rect, power_menu_open: &mut bool, status: &mut String) {
    Area::new("lock_bottom_left".into())
        .order(Order::Foreground)
        .fixed_pos(rect.left_bottom() + Vec2::new(24.0, -74.0))
        .show(ctx, |ui| {
            glass_pill_frame(20.0).show(ui, |ui| {
                ui.label("Notifications");
                ui.label("No new notifications");
            });
        });

    Area::new("lock_bottom_right".into())
        .order(Order::Foreground)
        .fixed_pos(rect.right_bottom() + Vec2::new(-210.0, -74.0))
        .show(ctx, |ui| {
            glass_pill_frame(20.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Online");
                    if ui.button("Power").clicked() {
                        *power_menu_open = !*power_menu_open;
                    }
                });
            });
        });

    if *power_menu_open {
        let pos = rect.right_bottom() + Vec2::new(-255.0, -128.0);
        Area::new("lock_power_menu".into())
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                glass_window_frame(20.0).show(ui, |ui| {
                    ui.set_min_width(220.0);
                    ui.label("Power");
                    ui.separator();
                    if ui.button("Lock").clicked() {
                        *power_menu_open = false;
                        *status = "Lock screen active".to_owned();
                    }
                    if ui.button("Exit").clicked() {
                        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
                    }
                });
            });
    }
}

fn current_clock_and_date() -> (String, String) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = now.as_secs();
    let day_seconds = seconds % 86_400;
    let clock = format!(
        "{:02}:{:02}",
        day_seconds / 3_600,
        (day_seconds % 3_600) / 60
    );
    let date = format!("{}", utc_date(seconds / 86_400));
    (clock, date)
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
