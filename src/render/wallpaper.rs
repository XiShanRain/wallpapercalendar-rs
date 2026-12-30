//! 移植 `Base/Wallpaper.cs::BuildImageCore` 与 `GetTransAndSize`。
//! 保留原版 `/1` 与整数截断等对齐数值，以保证 3×10 种布局变换一致。

use crate::model::{
    EnumWallpaperAlignment, EnumWallpaperAlignmentGeometric, EnumWallpaperStyle, Rgba,
    Wallpaper, WallpaperSetting,
};
use crate::render::canvas::Canvas;
use image::{RgbaImage, imageops::overlay};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransAndSize {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// 对应 `Wallpaper.GetTransAndSize`
pub fn trans_and_size(
    src_w: i32,
    src_h: i32,
    target_w: i32,
    target_h: i32,
    setting: &WallpaperSetting,
) -> TransAndSize {
    let mut t = TransAndSize { x: 0, y: 0, w: src_w, h: src_h };
    match setting.wallpaper_style {
        EnumWallpaperStyle::Tensile => {
            t.w = target_w;
            t.h = target_h;
        }
        EnumWallpaperStyle::KeepSize => {
            let dw = target_w - src_w;
            let dh = target_h - src_h;
            t.x = match setting.wallpaper_alignment {
                EnumWallpaperAlignment::Left
                | EnumWallpaperAlignment::LeftTop
                | EnumWallpaperAlignment::LeftBottom
                | EnumWallpaperAlignment::Spelling => 0,
                EnumWallpaperAlignment::Top | EnumWallpaperAlignment::Bottom | EnumWallpaperAlignment::Center => dw / 2,
                EnumWallpaperAlignment::Right
                | EnumWallpaperAlignment::RightTop
                | EnumWallpaperAlignment::RightBottom => dw / 1,
            };
            t.y = match setting.wallpaper_alignment {
                EnumWallpaperAlignment::Top
                | EnumWallpaperAlignment::LeftTop
                | EnumWallpaperAlignment::RightTop => 0,
                EnumWallpaperAlignment::Left
                | EnumWallpaperAlignment::Right
                | EnumWallpaperAlignment::Center => dh / 2,
                EnumWallpaperAlignment::Bottom
                | EnumWallpaperAlignment::LeftBottom
                | EnumWallpaperAlignment::RightBottom
                | EnumWallpaperAlignment::Spelling => dh / 1,
            };
            t.w = src_w;
            t.h = src_h;
        }
        EnumWallpaperStyle::KeepProportion => {
            if src_w == 0 || src_h == 0 {
                return t;
            }
            let new_height = (target_w as i64 * src_h as i64 / src_w as i64) as i32;
            let new_width = (target_h as i64 * src_w as i64 / src_h as i64) as i32;
            use EnumWallpaperAlignmentGeometric::*;
            match setting.wallpaper_alignment_geometric {
                WidthEqualAndTop => { t.x = 0; t.y = 0; t.w = target_w; t.h = new_height; }
                WidthEqualAndCenter => { t.x = 0; t.y = (target_h - new_height) / 2; t.w = target_w; t.h = new_height; }
                WidthEqualAndBottom => { t.x = 0; t.y = target_h - new_height; t.w = target_w; t.h = new_height; }
                HieghtEqualAndLeft => { t.x = 0; t.y = 0; t.w = new_width; t.h = target_h; }
                HieghtEqualAndCenter => { t.x = (target_w - new_width) / 2; t.y = 0; t.w = new_width; t.h = target_h; }
                HieghtEqualAndRight => { t.x = target_w - new_width; t.y = 0; t.w = new_width; t.h = target_h; }
            }
        }
    }
    t
}

/// 生成指定显示器的壁纸背景
pub fn build_wallpaper_image(
    wallpaper: &Wallpaper,
    date: chrono::NaiveDate,
    target_size: (i32, i32),
    device_name: &str,
    asset_root: &Path,
) -> RgbaImage {
    let _ = date;
    let (mut tw, mut th) = target_size;
    if tw <= 0 || th <= 0 {
        tw = 1;
        th = 1;
    }
    let setting = wallpaper.effective_setting(device_name);
    let mut canvas = Canvas::new(tw as u32, th as u32);
    canvas.clear(setting.back_color);

    let src_path = match &setting.image_path {
        Some(p) if !p.is_empty() => {
            let abs = crate::storage::resolve_image_from(asset_root, p);
            abs
        }
        _ => return canvas.img,
    };
    let src = match crate::render::cache::load_source(&src_path) {
        Some(s) => s,
        None => return canvas.img,
    };
    let t = trans_and_size(src.width() as i32, src.height() as i32, tw, th, &setting);
    // 已解码/已缩放结果走缓存：反复切换对齐方式或刷新预览时无需重新解码与缩放
    let drawn = crate::render::cache::resize_source(
        &src_path,
        &src,
        t.w.max(1) as u32,
        t.h.max(1) as u32,
    );

    if setting.wallpaper_style == EnumWallpaperStyle::KeepSize
        && setting.wallpaper_alignment == EnumWallpaperAlignment::Spelling
    {
        let mut cur_h = 0;
        while cur_h < th {
            let mut cur_w = 0;
            while cur_w < tw {
                overlay(&mut canvas.img, drawn.as_ref(), cur_w as i64, cur_h as i64);
                cur_w += src.width() as i32;
            }
            cur_h += src.height() as i32;
        }
    } else {
        overlay(&mut canvas.img, drawn.as_ref(), t.x as i64, t.y as i64);
    }
    canvas.img
}

/// 保持向后兼容的辅助：把 `[a,r,g,b]` 转成 `image::Rgba` 已在 `Rgba::to_array` 提供
pub fn fill_solid(w: u32, h: u32, color: Rgba) -> RgbaImage {
    let mut img = RgbaImage::new(w.max(1), h.max(1));
    for p in img.pixels_mut() { *p = image::Rgba(color.to_array()); }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tensile_fills_target() {
        let s = WallpaperSetting::default();
        let t = trans_and_size(100, 100, 1920, 1080, &s);
        assert_eq!(t, TransAndSize { x: 0, y: 0, w: 1920, h: 1080 });
    }

    #[test]
    fn keep_size_center() {
        let s = WallpaperSetting {
            wallpaper_style: EnumWallpaperStyle::KeepSize,
            wallpaper_alignment: EnumWallpaperAlignment::Center,
            ..Default::default()
        };
        let t = trans_and_size(100, 100, 500, 300, &s);
        assert_eq!((t.x, t.y, t.w, t.h), (200, 100, 100, 100));
    }

    #[test]
    fn keep_proportion_width_center() {
        let s = WallpaperSetting {
            wallpaper_style: EnumWallpaperStyle::KeepProportion,
            wallpaper_alignment_geometric: EnumWallpaperAlignmentGeometric::WidthEqualAndCenter,
            ..Default::default()
        };
        let t = trans_and_size(100, 50, 400, 400, &s);
        assert_eq!((t.x, t.y, t.w, t.h), (0, 100, 400, 200));
    }
}
