use serde::{Deserialize, Serialize};

/// 与 C# System.Drawing.Color.FromArgb(a, r, g, b) 一致
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rgba {
    pub a: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgba {
    pub const fn new(a: u8, r: u8, g: u8, b: u8) -> Self { Self { a, r, g, b } }
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self { Self { a: 255, r, g, b } }
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const RED: Self = Self::rgb(255, 0, 0);
    pub const ORANGE: Self = Self::rgb(255, 165, 0);
    pub const LIME: Self = Self::rgb(0, 255, 0);
    pub const GREEN: Self = Self::rgb(0, 128, 0);
    pub const CRIMSON: Self = Self::rgb(220, 20, 60);
    pub const SILVER: Self = Self::rgb(192, 192, 192);
    pub const TRANSPARENT: Self = Self::new(0, 0, 0, 0);

    pub fn to_array(self) -> [u8; 4] { [self.r, self.g, self.b, self.a] }
    pub fn scaled_alpha(self, factor: f32) -> Self {
        let factor = factor.clamp(0.0, 1.0);
        Self { a: (self.a as f32 * factor).round() as u8, ..self }
    }
    pub fn hex(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FontStyle {
    pub family: String,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: Rgba,
    pub display: bool,
}

impl FontStyle {
    pub fn new(family: &str, size: f32, color: Rgba) -> Self {
        Self { family: family.to_string(), size, bold: false, italic: false, color, display: true }
    }
    pub fn arial(size: f32, color: Rgba) -> Self { Self::new("Arial", size, color) }
    pub fn yahei(size: f32, color: Rgba) -> Self { Self::new("Microsoft YaHei", size, color) }
    pub fn simsun(size: f32, color: Rgba) -> Self { Self::new("SimSun", size, color) }
    pub fn lishu(size: f32, color: Rgba) -> Self { Self::new("LiSu", size, color) }
}
