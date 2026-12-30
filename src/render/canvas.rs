//! CPU 离屏 RGBA 画布：图元绘制 + cosmic-text 文字光栅化。
//! 输出为 `image::RgbaImage`，与 C# `System.Drawing.Bitmap` 的 32bppArgb 对应。

use crate::model::{FontStyle, Rgba};
use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashImage,
};
use image::{RgbaImage, imageops::overlay};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    static FONT_SYSTEM: RefCell<FontSystem> = RefCell::new(FontSystem::new());
    static SWASH_CACHE: RefCell<SwashCache> = RefCell::new(SwashCache::new());
    /// 字体族是否存在只需查询一次 fontdb，避免每绘制一个字都扫描全部字体面
    static FAMILY_CACHE: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
}

fn shape(fs: &mut FontSystem, text: &str, style: &FontStyle) -> Buffer {
    let metrics = Metrics::new(style.size, style.size * 1.35);
    let mut buffer = Buffer::new(fs, metrics);
    let has_family = FAMILY_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(v) = cache.get(&style.family) {
            return *v;
        }
        let v = fs
            .db()
            .faces()
            .any(|face| face.families.iter().any(|(name, _)| name.eq_ignore_ascii_case(&style.family)));
        cache.insert(style.family.clone(), v);
        v
    });
    let mut attrs = Attrs::new()
        .family(Family::Name(&style.family))
        .metrics(metrics)
        .weight(if style.bold { cosmic_text::Weight::BOLD } else { cosmic_text::Weight::NORMAL })
        .style(if style.italic { cosmic_text::Style::Italic } else { cosmic_text::Style::Normal })
        .color(cosmic_text::Color::rgba(style.color.r, style.color.g, style.color.b, style.color.a));
    // fontdb 中不存在指定字体时回退到系统默认中文字体
    if !has_family {
        attrs = attrs.family(Family::Name("Microsoft YaHei"));
    }
    buffer.set_text(fs, text, &attrs, Shaping::Advanced);
    buffer.shape_until_scroll(fs, true);
    buffer
}

fn buffer_dims(buffer: &Buffer) -> (u32, u32) {
    let w = buffer.layout_runs().map(|r| r.line_w).fold(0.0f32, f32::max);
    let h = buffer.layout_runs().map(|r| r.line_height).sum::<f32>();
    (w.ceil().max(0.0) as u32, h.ceil().max(0.0) as u32)
}

/// 把已排版好的 Buffer 光栅化到目标图像（一次排版同时用于测量与绘制）
fn rasterize(
    dst: &mut RgbaImage,
    fs: &mut FontSystem,
    cache: &mut SwashCache,
    buffer: &Buffer,
    x: i32,
    y: i32,
    color: Rgba,
) {
    for run in buffer.layout_runs() {
        let line_y = run.line_y as i32;
        for glyph in run.glyphs.iter() {
            let pg = glyph.physical((0.0, 0.0), 1.0);
            if let Some(image) = cache.get_image(fs, pg.cache_key).as_ref() {
                blit_glyph(
                    dst,
                    image,
                    x + pg.x + image.placement.left,
                    y + line_y + pg.y - image.placement.top,
                    color,
                );
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign { Near, Center, Far }

#[derive(Clone)]
pub struct Canvas {
    pub img: RgbaImage,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        Self { img: RgbaImage::new(width.max(1), height.max(1)) }
    }

    pub fn from_image(img: RgbaImage) -> Self {
        Self { img }
    }

    pub fn width(&self) -> u32 { self.img.width() }
    pub fn height(&self) -> u32 { self.img.height() }

    pub fn clear(&mut self, color: Rgba) {
        let px = color.to_array();
        for chunk in self.img.as_mut().chunks_exact_mut(4) {
            chunk.copy_from_slice(&px);
        }
    }

    fn blend_pixel(&mut self, x: i32, y: i32, color: Rgba) {
        if x < 0 || y < 0 || x >= self.img.width() as i32 || y >= self.img.height() as i32 {
            return;
        }
        let dst = self.img.get_pixel_mut(x as u32, y as u32);
        if color.a == 255 {
            *dst = image::Rgba(color.to_array());
        } else if color.a > 0 {
            let sa = color.a as f32 / 255.0;
            let da = dst[3] as f32 / 255.0;
            let oa = sa + da * (1.0 - sa);
            if oa <= 0.0 {
                *dst = image::Rgba([0, 0, 0, 0]);
                return;
            }
            for i in 0..3 {
                let c = (color.to_array()[i] as f32 * sa + dst[i] as f32 * da * (1.0 - sa)) / oa;
                dst[i] = c.round().clamp(0.0, 255.0) as u8;
            }
            dst[3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgba) {
        if color.a == 0 || w <= 0 || h <= 0 { return; }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.img.width() as i32);
        let y1 = (y + h).min(self.img.height() as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_pixel(px, py, color);
            }
        }
    }

    pub fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgba, thickness: i32) {
        let t = thickness.max(1);
        self.fill_rect(x, y, w, t, color);
        self.fill_rect(x, y + h - t, w, t, color);
        self.fill_rect(x, y, t, h, color);
        self.fill_rect(x + w - t, y, t, h, color);
    }

    /// 圆心 (cx, cy)，半径 r（浮点），2×2 超采样边缘抗锯齿
    pub fn fill_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgba) {
        if color.a == 0 || rx <= 0.0 || ry <= 0.0 { return; }
        let x0 = (cx - rx - 1.0).floor().max(0.0) as i32;
        let y0 = (cy - ry - 1.0).floor().max(0.0) as i32;
        let x1 = (cx + rx + 1.0).ceil().min(self.img.width() as f32) as i32;
        let y1 = (cy + ry + 1.0).ceil().min(self.img.height() as f32) as i32;
        for py in y0..y1 {
            for px in x0..x1 {
                let mut cover = 0u32;
                for sy in 0..2 {
                    for sx in 0..2 {
                        let fx = px as f32 + (sx as f32 + 0.5) / 2.0;
                        let fy = py as f32 + (sy as f32 + 0.5) / 2.0;
                        let dx = (fx - cx) / rx;
                        let dy = (fy - cy) / ry;
                        if dx * dx + dy * dy <= 1.0 { cover += 1; }
                    }
                }
                if cover > 0 {
                    let a = (color.a as u32 * cover / 4) as u8;
                    self.blend_pixel(px, py, Rgba { a, ..color });
                }
            }
        }
    }

    pub fn draw_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Rgba, thickness: i32) {
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        let r = (thickness.max(1) as f32) / 2.0;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = x0 as f32 + (x1 - x0) as f32 * t;
            let y = y0 as f32 + (y1 - y0) as f32 * t;
            self.fill_ellipse(x, y, r, r, color);
        }
    }

    pub fn overlay(&mut self, other: &RgbaImage, x: i32, y: i32) {
        overlay(&mut self.img, other, x as i64, y as i64);
    }

    pub fn overlay_with_opacity(&mut self, other: &RgbaImage, x: i32, y: i32, opacity: f32) {
        if opacity <= 0.0 { return; }
        let mut tmp = other.clone();
        if opacity < 1.0 {
            for p in tmp.pixels_mut() {
                p[3] = ((p[3] as f32) * opacity).round() as u8;
            }
        }
        overlay(&mut self.img, &tmp, x as i64, y as i64);
    }

    /// 椭圆描边（抗锯齿）
    pub fn draw_ellipse_outline(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgba, thickness: f32) {
        if color.a == 0 || rx <= 0.0 || ry <= 0.0 { return; }
        let outer_x = rx + thickness / 2.0;
        let outer_y = ry + thickness / 2.0;
        let inner_x = (rx - thickness / 2.0).max(0.0);
        let inner_y = (ry - thickness / 2.0).max(0.0);
        let x0 = (cx - outer_x - 1.0).floor().max(0.0) as i32;
        let y0 = (cy - outer_y - 1.0).floor().max(0.0) as i32;
        let x1 = (cx + outer_x + 1.0).ceil().min(self.img.width() as f32) as i32;
        let y1 = (cy + outer_y + 1.0).ceil().min(self.img.height() as f32) as i32;
        for py in y0..y1 {
            for px in x0..x1 {
                let mut cover = 0u32;
                for sy in 0..2 {
                    for sx in 0..2 {
                        let fx = px as f32 + (sx as f32 + 0.5) / 2.0 - cx;
                        let fy = py as f32 + (sy as f32 + 0.5) / 2.0 - cy;
                        let o = (fx / outer_x).powi(2) + (fy / outer_y).powi(2);
                        let i = (fx / inner_x.max(0.01)).powi(2) + (fy / inner_y.max(0.01)).powi(2);
                        if o <= 1.0 && i >= 1.0 { cover += 1; }
                    }
                }
                if cover > 0 {
                    let a = (color.a as u32 * cover / 4) as u8;
                    self.blend_pixel(px, py, Rgba { a, ..color });
                }
            }
        }
    }

    /// 右上角假期/调休圆点（对应 GraphicsExtensions.DrawTopRightDot）
    pub fn draw_top_right_dot(&mut self, radius: f32, color: Rgba, margin: f32, width: Option<f32>) {
        if radius <= 0.0 { return; }
        let w = width.unwrap_or(self.img.width() as f32);
        let x = w - radius * 2.0 - margin;
        let y = margin;
        self.fill_ellipse(x + radius, y + radius, radius, radius, color);
    }

    /// 在矩形内按 GDI+ StringAlignment 绘制单行文本
    pub fn draw_text_in_rect(
        &mut self,
        rect: (i32, i32, i32, i32),
        text: &str,
        style: &FontStyle,
        h_align: TextAlign,
        v_align: TextAlign,
    ) -> (u32, u32) {
        let (rx, ry, rw, rh) = rect;
        if text.is_empty() || !style.display || rw <= 0 || rh <= 0 {
            return (0, 0);
        }
        // 加上 GDI+ DrawString 的少量内边距（约 4% 字号）
        let pad = (style.size * 0.15).round() as i32;
        FONT_SYSTEM.with(|fs_cell| {
            let mut fs = fs_cell.borrow_mut();
            // 只排版一次：同时得到尺寸并光栅化，避免原先 measure + draw 重复 shaping
            let buffer = shape(&mut fs, text, style);
            let (tw, th) = buffer_dims(&buffer);
            let tx = match h_align {
                TextAlign::Near => rx + pad,
                TextAlign::Center => rx + (rw - tw as i32) / 2,
                TextAlign::Far => rx + rw - tw as i32 - pad,
            };
            let ty = match v_align {
                TextAlign::Near => ry + pad,
                TextAlign::Center => ry + (rh - th as i32) / 2,
                TextAlign::Far => ry + rh - th as i32 - pad,
            };
            SWASH_CACHE.with(|cache_cell| {
                let mut cache = cache_cell.borrow_mut();
                rasterize(&mut self.img, &mut fs, &mut cache, &buffer, tx, ty, style.color);
            });
            (tw, th)
        })
    }

    pub fn scale_alpha(&mut self, alpha: u8) {
        let factor = alpha as f32 / 255.0;
        for p in self.img.pixels_mut() {
            p[3] = ((p[3] as f32) * factor).round() as u8;
        }
    }

    /// 绘制文本，返回 GDI+ `MeasureString` 风格的 ceil 尺寸
    pub fn draw_text(&mut self, x: i32, y: i32, text: &str, style: &FontStyle) -> (u32, u32) {
        if text.is_empty() || !style.display || style.size <= 0.0 || style.color.a == 0 {
            return (0, 0);
        }
        FONT_SYSTEM.with(|fs_cell| {
            let mut fs = fs_cell.borrow_mut();
            let buffer = shape(&mut fs, text, style);
            let dims = buffer_dims(&buffer);
            SWASH_CACHE.with(|cache_cell| {
                let mut cache = cache_cell.borrow_mut();
                rasterize(&mut self.img, &mut fs, &mut cache, &buffer, x, y, style.color);
            });
            dims
        })
    }

    pub fn measure_text(&self, text: &str, style: &FontStyle) -> (u32, u32) {
        measure_text(text, style)
    }
}

/// 按 cosmic-text::SwashCache::with_pixels 的约定处理 Mask / Color 两种字形内容
fn blit_glyph(dst: &mut RgbaImage, glyph: &SwashImage, x: i32, y: i32, color: Rgba) {
    use cosmic_text::SwashContent;
    let gw = glyph.placement.width as i32;
    let gh = glyph.placement.height as i32;
    let bpp = match glyph.content {
        SwashContent::Mask => 1,
        SwashContent::Color => 4,
        SwashContent::SubpixelMask => return,
    };
    let dw = dst.width() as i32;
    let dh = dst.height() as i32;
    for gy in 0..gh {
        let dy = y + gy;
        if dy < 0 || dy >= dh { continue; }
        for gx in 0..gw {
            let dx = x + gx;
            if dx < 0 || dx >= dw { continue; }
            let idx = (gy * gw + gx) as usize * bpp;
            if idx >= glyph.data.len() { continue; }
            let src_factor = glyph.data[idx + bpp - 1] as f32 / 255.0;
            if src_factor <= 0.0 { continue; }
            let sa = src_factor * (color.a as f32 / 255.0);
            let pixel = dst.get_pixel_mut(dx as u32, dy as u32);
            let da = pixel[3] as f32 / 255.0;
            let oa = sa + da * (1.0 - sa);
            if oa <= 0.0 { continue; }
            for i in 0..3 {
                let c = (color.to_array()[i] as f32 * sa + pixel[i] as f32 * da * (1.0 - sa)) / oa;
                pixel[i] = c.round().clamp(0.0, 255.0) as u8;
            }
            pixel[3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

pub fn measure_text(text: &str, style: &FontStyle) -> (u32, u32) {
    if text.is_empty() || style.size <= 0.0 {
        return (0, 0);
    }
    FONT_SYSTEM.with(|cell| {
        let mut fs = cell.borrow_mut();
        let buffer = shape(&mut fs, text, style);
        buffer_dims(&buffer)
    })
}

/// C# `Calendar.GetSize(SizeF)`：向大的取整
pub fn ceil_size(w: f32, h: f32) -> (u32, u32) {
    (w.ceil().max(0.0) as u32, h.ceil().max(0.0) as u32)
}
