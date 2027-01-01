use eframe::egui::{style::WidgetVisuals, Color32, Context, Frame, Margin, Rounding, Stroke};

pub fn glass_fill() -> Color32 {
    Color32::from_rgba_unmultiplied(13, 18, 30, 215)
}

pub fn glass_rim() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 36)
}
pub const PILL_RADIUS_MIN: f32 = 18.0;
pub const PILL_RADIUS_MAX: f32 = 24.0;
pub const WINDOW_RADIUS_MIN: f32 = 18.0;
pub const WINDOW_RADIUS_MAX: f32 = 24.0;

pub const ACCENT_CYAN: Color32 = Color32::from_rgb(56, 189, 248);
pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(139, 92, 246);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(52, 211, 153);

pub fn apply_global_glass_theme(ctx: &Context, opacity: f32, accent: Color32) {
    ctx.style_mut(|style| {
        style.visuals.dark_mode = true;
        style.visuals.override_text_color = Some(Color32::from_rgb(0xF1, 0xF5, 0xF9));
        style.visuals.extreme_bg_color = Color32::from_rgba_unmultiplied(12, 17, 30, 235);
        style.visuals.window_fill =
            Color32::from_rgba_unmultiplied(18, 25, 42, (opacity.clamp(0.45, 0.98) * 255.0) as u8);
        style.visuals.panel_fill = Color32::TRANSPARENT;
        style.visuals.window_stroke =
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36));
        style.visuals.window_rounding = Rounding::same(18.0);

        let text = Color32::from_rgb(0xF1, 0xF5, 0xF9);
        let rim = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36));
        let inactive = WidgetVisuals {
            bg_fill: Color32::from_rgba_unmultiplied(18, 25, 42, 220),
            weak_bg_fill: Color32::from_rgba_unmultiplied(18, 25, 42, 220),
            bg_stroke: rim,
            fg_stroke: Stroke::new(1.0_f32, text),
            rounding: Rounding::same(18.0),
            expansion: 0.0,
        };
        let hovered = WidgetVisuals {
            bg_fill: Color32::from_rgba_unmultiplied(28, 38, 58, 225),
            weak_bg_fill: Color32::from_rgba_unmultiplied(28, 38, 58, 225),
            ..inactive
        };
        let active = WidgetVisuals {
            bg_fill: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 150),
            weak_bg_fill: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 150),
            ..inactive
        };
        style.visuals.widgets.inactive = inactive;
        style.visuals.widgets.hovered = hovered;
        style.visuals.widgets.active = active;
        style.visuals.widgets.open = active;
        style.visuals.widgets.noninteractive = inactive;
    });
}

pub fn accent_emphasis(accent: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 235)
}

pub fn rim_stroke() -> Stroke {
    Stroke::new(1.0_f32, glass_rim())
}

pub fn glass_pill_frame(radius: f32) -> Frame {
    Frame::none()
        .fill(glass_fill())
        .stroke(rim_stroke())
        .rounding(Rounding::same(
            radius.clamp(PILL_RADIUS_MIN, PILL_RADIUS_MAX),
        ))
        .inner_margin(Margin::symmetric(18.0, 10.0))
}

pub fn glass_window_frame(radius: f32) -> Frame {
    Frame::none()
        .fill(glass_fill())
        .stroke(rim_stroke())
        .rounding(Rounding::same(
            radius.clamp(WINDOW_RADIUS_MIN, WINDOW_RADIUS_MAX),
        ))
        .inner_margin(Margin::same(18.0))
}
