//! 移植 `Base/MoodPhrase.cs` 与 `Base/FestivalPhrase.cs` 的 BuildImage。
//! 原文按文字实际测量尺寸绘制（忽略配置 Size），阴影启用时返回扩边后的图像。

use crate::model::{FestivalPhrase, MoodPhrase, Shadow};
use crate::render::canvas::{Canvas, measure_text};
use crate::render::shadow::{add_bitmap_shadow, resize_high_quality};
use chrono::NaiveDate;
use image::RgbaImage;

pub fn build_mood_phrase(
    phrase: &MoodPhrase,
    date: NaiveDate,
    shadow: &Shadow,
) -> RgbaImage {
    let _ = date;
    if phrase.base.size.width == 0 || phrase.base.size.height == 0 {
        return RgbaImage::new(1, 1);
    }
    let (w, h) = measure_text(&phrase.text, &phrase.font_style);
    let w = w.max(1);
    let h = h.max(1);
    let mut canvas = Canvas::new(w, h);
    canvas.draw_text(0, 0, &phrase.text, &phrase.font_style);
    let img = canvas.img;
    if shadow.enabled {
        add_bitmap_shadow(&img, shadow)
    } else {
        img
    }
}

pub fn build_festival_phrase(
    phrase: &FestivalPhrase,
    festivals_text: &str,
    shadow: &Shadow,
) -> RgbaImage {
    if phrase.base.size.width == 0 || phrase.base.size.height == 0 {
        return RgbaImage::new(1, 1);
    }
    let (w, h) = measure_text(festivals_text, &phrase.font_style);
    let w = w.max(1);
    let h = h.max(1);
    let mut canvas = Canvas::new(w, h);
    // 原版使用 Rectangle(0,0,w,h) 的 DrawString，支持换行
    for (idx, line) in festivals_text.split('\n').enumerate() {
        canvas.draw_text(0, (idx as i32) * (phrase.font_style.size * 1.35).ceil() as i32, line, &phrase.font_style);
    }
    let img = canvas.img;
    if shadow.enabled {
        add_bitmap_shadow(&img, shadow)
    } else {
        img
    }
}

/// 日历元素按 Size 缩放并加阴影（对应 C# 日历 BuildImage 尾部调用）
pub fn apply_shadow_and_size(img: &RgbaImage, shadow: &Shadow, size: (i32, i32)) -> RgbaImage {
    let img = if shadow.enabled { add_bitmap_shadow(img, shadow) } else { img.clone() };
    let (w, h) = size;
    if w <= 0 || h <= 0 {
        return RgbaImage::new(1, 1);
    }
    resize_high_quality(&img, w as u32, h as u32)
}
