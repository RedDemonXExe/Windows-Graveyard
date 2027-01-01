use eframe::egui::{Color32, Frame, Margin, Rounding, Stroke};

pub const GLASS_FILL: Color32 = Color32::from_rgba_premultiplied(13, 18, 30, 215);
pub const GLASS_RIM: Color32 = Color32::from_rgba_premultiplied(35, 35, 35, 35);
pub const PILL_RADIUS_MIN: f32 = 18.0;
pub const PILL_RADIUS_MAX: f32 = 24.0;
pub const WINDOW_RADIUS_MIN: f32 = 18.0;
pub const WINDOW_RADIUS_MAX: f32 = 24.0;

pub const ACCENT_CYAN: Color32 = Color32::from_rgb(56, 189, 248);
pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(139, 92, 246);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(52, 211, 153);

pub fn accent_emphasis(accent: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 235)
}

pub fn rim_stroke() -> Stroke {
    Stroke::new(1.0_f32, GLASS_RIM)
}

pub fn glass_pill_frame(radius: f32) -> Frame {
    Frame::none()
        .fill(GLASS_FILL)
        .stroke(rim_stroke())
        .rounding(Rounding::same(radius.clamp(PILL_RADIUS_MIN, PILL_RADIUS_MAX)))
        .inner_margin(Margin::symmetric(18.0, 10.0))
}

pub fn glass_window_frame(radius: f32) -> Frame {
    Frame::none()
        .fill(GLASS_FILL)
        .stroke(rim_stroke())
        .rounding(Rounding::same(radius.clamp(WINDOW_RADIUS_MIN, WINDOW_RADIUS_MAX)))
        .inner_margin(Margin::same(18.0))
}
