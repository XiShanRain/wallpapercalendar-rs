//! 移植自 `Lib/BitmapShadow.cs` + `Lib/ZmrImage.cs::ChangeColor`。
//! 高斯矩阵按 C# `*1000.0` 后整数归一化，输出尺寸 `src.w + 2*radius + distance`。

use crate::model::{Rgba, Shadow};
use image::{RgbaImage, imageops::{FilterType, overlay, resize}};

fn make_gauss_matrix(radius: i32) -> (Vec<i32>, i32) {
    let mut q = radius as f64 / 2.0;
    if q == 0.0 { q = 0.1; }
    let n = (radius * 2 + 1) as usize;
    let mut matrix = vec![0i32; n * n];
    let mut nuclear = 0i32;
    let mut index = 0;
    for x in -radius..=radius {
        for y in -radius..=radius {
            let v = ((-((x * x + y * y) as f64) / (2.0 * q * q)).exp()
                / (2.0 * std::f64::consts::PI * q * q) * 1000.0).round() as i32;
            matrix[index] = v;
            nuclear += v;
            index += 1;
        }
    }
    if nuclear == 0 { nuclear = 1; }
    (matrix, nuclear)
}

fn change_color(src: &RgbaImage, color: Rgba) -> RgbaImage {
    let mut out = RgbaImage::new(src.width(), src.height());
    for (s, d) in src.pixels().zip(out.pixels_mut()) {
        if s[3] > 0 {
            *d = image::Rgba(color.to_array());
        }
    }
    out
}

fn expand_for_blur(src: &RgbaImage, radius: i32) -> RgbaImage {
    let r = radius as u32;
    let mut out = RgbaImage::new(src.width() + r * 2, src.height() + r * 2);
    overlay(&mut out, src, r as i64, r as i64);
    out
}

/// 只卷积 Alpha 通道，保留 RGB（与 C# MaskShadow 一致）
fn mask_shadow(img: &mut RgbaImage, radius: i32) {
    let (matrix, nuclear) = make_gauss_matrix(radius);
    let w = img.width() as i32;
    let h = img.height() as i32;
    let n = radius * 2 + 1;
    let interior_w = w - radius * 2;
    let interior_h = h - radius * 2;
    if interior_w <= 0 || interior_h <= 0 { return; }

    let source = img.clone();
    for y in 0..interior_h {
        for x in 0..interior_w {
            let mut sum = 0i64;
            for ky in 0..n {
                let sy = (y + ky).clamp(0, h - 1);
                for kx in 0..n {
                    let sx = (x + kx).clamp(0, w - 1);
                    sum += (matrix[(ky * n + kx) as usize] as i64)
                        * (source.get_pixel(sx as u32, sy as u32)[3] as i64);
                }
            }
            let a = (sum / nuclear as i64).clamp(0, 255) as u8;
            img.get_pixel_mut((x + radius) as u32, (y + radius) as u32)[3] = a;
        }
    }
}

/// 为输入图像添加阴影，返回扩边后的图像
pub fn add_bitmap_shadow(src: &RgbaImage, shadow: &Shadow) -> RgbaImage {
    if !shadow.enabled || src.width() == 0 || src.height() == 0 {
        return src.clone();
    }
    let r = shadow.radius.max(0);
    let d = shadow.distance.max(0);
    let out_w = src.width() as i32 + r * 2 + d;
    let out_h = src.height() as i32 + r * 2 + d;
    let mut ret = RgbaImage::new(out_w.max(1) as u32, out_h.max(1) as u32);

    // GetBitmapShadow
    let mut gray = change_color(src, shadow.color);
    gray = expand_for_blur(&gray, r);
    mask_shadow(&mut gray, r);
    let mut shadow_img = RgbaImage::new(gray.width() + d as u32, gray.height() + d as u32);
    overlay(&mut shadow_img, &gray, 0, 0);

    let rad = shadow.angle.to_radians();
    let ox = (rad.cos() * d as f64).round() as i64;
    let oy = (rad.sin() * d as f64).round() as i64;
    for _ in 0..shadow.layers.max(1) {
        overlay(&mut ret, &shadow_img, ox, oy);
    }
    overlay(&mut ret, src, r as i64, r as i64);
    ret
}

/// C# `InterpolationMode.HighQualityBicubic` 等效缩放
pub fn resize_high_quality(src: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    if w == 0 || h == 0 {
        return RgbaImage::new(1, 1);
    }
    if src.width() == w && src.height() == h {
        return src.clone();
    }
    resize(src, w, h, FilterType::CatmullRom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_size_matches_csharp() {
        let src = RgbaImage::new(20, 10);
        let shadow = Shadow { enabled: true, radius: 3, distance: 4, ..Default::default() };
        let out = add_bitmap_shadow(&src, &shadow);
        assert_eq!(out.dimensions(), (20 + 6 + 4, 10 + 6 + 4));
    }

    #[test]
    fn gauss_normalizes() {
        let (m, n) = make_gauss_matrix(3);
        assert_eq!(m.len(), 49);
        // 离散高斯核总和约为 1000（*1000 取整后略有舍入误差）
        assert!((n - 1000).abs() <= 50, "nuclear={n} 应接近 1000");
    }
}
