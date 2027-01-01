use eframe::egui::{self, Color32, Context, Rect, TextureHandle, TextureOptions, Vec2};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum WallpaperPreset {
    TwilightAurora,
    MidnightOcean,
    ObsidianSlate,
    CyberNebula,
}

impl WallpaperPreset {
    pub const ALL: [Self; 4] = [
        Self::TwilightAurora,
        Self::MidnightOcean,
        Self::ObsidianSlate,
        Self::CyberNebula,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TwilightAurora => "Twilight Aurora",
            Self::MidnightOcean => "Midnight Ocean",
            Self::ObsidianSlate => "Obsidian Slate",
            Self::CyberNebula => "Cyber Nebula",
        }
    }

    fn colors(self) -> [Color32; 3] {
        match self {
            Self::TwilightAurora => [
                Color32::from_rgb(6, 9, 17),
                Color32::from_rgb(12, 26, 46),
                Color32::from_rgb(17, 43, 60),
            ],
            Self::MidnightOcean => [
                Color32::from_rgb(4, 10, 21),
                Color32::from_rgb(7, 34, 55),
                Color32::from_rgb(16, 74, 91),
            ],
            Self::ObsidianSlate => [
                Color32::from_rgb(7, 8, 12),
                Color32::from_rgb(20, 24, 32),
                Color32::from_rgb(45, 50, 58),
            ],
            Self::CyberNebula => [
                Color32::from_rgb(8, 7, 20),
                Color32::from_rgb(25, 14, 52),
                Color32::from_rgb(47, 22, 80),
            ],
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ThemeConfig {
    pub preset: WallpaperPreset,
    pub custom_image_path: Option<String>,
    pub glass_opacity: f32,
    pub accent_hex: String,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            preset: WallpaperPreset::TwilightAurora,
            custom_image_path: None,
            glass_opacity: 0.86,
            accent_hex: "#38BDF8".to_owned(),
        }
    }
}

impl ThemeConfig {
    pub fn load() -> Self {
        let path = config_path();
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .map(|mut config: ThemeConfig| {
                config.glass_opacity = config.glass_opacity.clamp(0.45, 0.98);
                if parse_hex_color(&config.accent_hex).is_none() {
                    config.accent_hex = "#38BDF8".to_owned();
                }
                config
            })
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn accent(&self) -> Color32 {
        parse_hex_color(&self.accent_hex).unwrap_or(Color32::from_rgb(56, 189, 248))
    }

    pub fn set_accent(&mut self, color: Color32) {
        self.accent_hex = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
    }
}

pub fn config_path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("GraveyardOS"))
        .join("GraveyardOS")
        .join("theme.json")
}

pub fn parse_hex_color(hex: &str) -> Option<Color32> {
    let value = hex.trim().strip_prefix('#')?;
    if value.len() != 6 {
        return None;
    }
    let rgb = u32::from_str_radix(value, 16).ok()?;
    Some(Color32::from_rgb(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
    ))
}

pub struct WallpaperEngine {
    pub config: ThemeConfig,
    receiver: Option<Receiver<Result<(String, egui::ColorImage), String>>>,
    texture: Option<TextureHandle>,
    loaded_path: Option<String>,
}

impl WallpaperEngine {
    pub fn new() -> Self {
        Self {
            config: ThemeConfig::load(),
            receiver: None,
            texture: None,
            loaded_path: None,
        }
    }

    pub fn show(&mut self, ctx: &Context, rect: Rect) {
        if let Some(receiver) = &self.receiver {
            if let Ok(result) = receiver.try_recv() {
                match result {
                    Ok((path, image)) => {
                        self.texture = Some(ctx.load_texture(
                            "graveyard-custom-wallpaper",
                            image,
                            TextureOptions::LINEAR,
                        ));
                        self.loaded_path = Some(path);
                    }
                    Err(_) => {}
                }
                self.receiver = None;
            }
        }

        if let Some(path) = self.config.custom_image_path.as_deref() {
            if self.loaded_path.as_deref() != Some(path) {
                let path = path.to_owned();
                self.loaded_path = Some(path.clone());
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || {
                    let result = image::open(&path)
                        .map_err(|error| error.to_string())
                        .and_then(|image| {
                            let image = image.to_rgba8();
                            let (width, height) = image.dimensions();
                            Ok((
                                path.clone(),
                                egui::ColorImage::from_rgba_unmultiplied(
                                    [width as usize, height as usize],
                                    &image,
                                ),
                            ))
                        });
                    let _ = tx.send(result);
                });
                self.receiver = Some(rx);
            }
        } else {
            self.texture = None;
            self.loaded_path = None;
        }

        if let Some(texture) = &self.texture {
            let image_size = texture.size_vec2();
            let scale = (rect.width() / image_size.x).max(rect.height() / image_size.y);
            let scaled = image_size * scale;
            let uv = if scaled.x > rect.width() {
                let crop = (scaled.x - rect.width()) / scaled.x;
                egui::Rect::from_x_y_ranges(crop * 0.5..=1.0 - crop * 0.5, 0.0..=1.0)
            } else {
                let crop = (scaled.y - rect.height()) / scaled.y;
                egui::Rect::from_x_y_ranges(0.0..=1.0, crop * 0.5..=1.0 - crop * 0.5)
            };
            ctx.layer_painter(egui::LayerId::background()).image(
                texture.id(),
                rect,
                uv,
                Color32::WHITE,
            );
        } else {
            draw_gradient(ctx, rect, self.config.preset);
        }
    }

    pub fn load_custom(&mut self, path: PathBuf) {
        let path = path.to_string_lossy().into_owned();
        self.config.custom_image_path = Some(path.clone());
        self.loaded_path = Some(path);
        self.texture = None;
        self.config.save();
    }

    pub fn reset_custom_image(&mut self) {
        self.texture = None;
        self.loaded_path = None;
    }
}

fn draw_gradient(ctx: &Context, rect: Rect, preset: WallpaperPreset) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let colors = preset.colors();
    let columns = 10;
    let rows = 8;
    let mut vertices = Vec::with_capacity((columns + 1) * (rows + 1));
    let mut indices = Vec::with_capacity(columns * rows * 6);
    for row in 0..=rows {
        let v = row as f32 / rows as f32;
        for column in 0..=columns {
            let u = column as f32 / columns as f32;
            let bottom = mix(colors[0], colors[1], u);
            let top = mix(colors[1], colors[2], u);
            let color = mix(bottom, top, v);
            vertices.push(egui::epaint::Vertex {
                pos: rect.min + Vec2::new(rect.width() * u, rect.height() * v),
                uv: egui::epaint::WHITE_UV,
                color,
            });
        }
    }
    for row in 0..rows {
        for column in 0..columns {
            let i = row * (columns + 1) + column;
            indices.extend_from_slice(&[
                i as u32,
                (i + 1) as u32,
                (i + columns + 1) as u32,
                (i + 1) as u32,
                (i + columns + 2) as u32,
                (i + columns + 1) as u32,
            ]);
        }
    }
    painter.add(egui::epaint::Mesh {
        indices,
        vertices,
        texture_id: egui::TextureId::default(),
    });

    let glow = match preset {
        WallpaperPreset::TwilightAurora => Color32::from_rgba_unmultiplied(56, 189, 248, 22),
        WallpaperPreset::MidnightOcean => Color32::from_rgba_unmultiplied(34, 211, 238, 24),
        WallpaperPreset::ObsidianSlate => Color32::from_rgba_unmultiplied(148, 163, 184, 18),
        WallpaperPreset::CyberNebula => Color32::from_rgba_unmultiplied(168, 85, 247, 28),
    };
    let center = rect.center() + Vec2::new(rect.width() * 0.18, -rect.height() * 0.12);
    for radius in (90..=420).step_by(55) {
        painter.circle_filled(
            center,
            radius as f32,
            Color32::from_rgba_unmultiplied(glow.r(), glow.g(), glow.b(), 5),
        );
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}
