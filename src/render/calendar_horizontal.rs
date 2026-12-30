//! 移植 `Calendars/Horizontal/HorizontalCalendar.cs`（一行铺开整月日期）

use crate::model::{CnSpace, EnumTodayStyle, HorizontalCalendar, Shadow, is_holiday, is_workday};
use crate::render::canvas::{Canvas, TextAlign};
use crate::render::lunar::{LunarDate, cn_day_str};
use crate::render::phrase::apply_shadow_and_size;
use chrono::{Datelike, NaiveDate};

const BASE: i32 = 12;

pub fn build_horizontal(cal: &HorizontalCalendar, date: NaiveDate, shadow: &Shadow) -> image::RgbaImage {
    let mut one_w = BASE * 4;
    let mut one_h = BASE * 3;
    if cal.show_cn_cander {
        match cal.cn_space {
            CnSpace::Bottom => one_h += BASE / 2,
            CnSpace::Right => one_w += BASE / 2,
        }
    }
    let size = cal.base.size;
    if size.width == 0 || size.height == 0 {
        return image::RgbaImage::new(1, 1);
    }

    let sum_day = crate::model::days_in_month(date.year(), date.month()) as i32;
    let total_w = one_w * sum_day;
    let mut month = Canvas::new(total_w as u32, one_h as u32);
    for day in 1..=sum_day {
        let d = NaiveDate::from_ymd_opt(date.year(), date.month(), day as u32).unwrap();
        let cell = draw_one_day(cal, d, date, one_w, one_h);
        month.overlay(&cell, one_w * (day - 1), 0);
    }

    let mut ret = Canvas::new(total_w as u32, (one_h + if cal.show_year { one_h } else { 0 }) as u32);
    if cal.show_year {
        let mut year_img = Canvas::new(total_w as u32, one_h as u32);
        draw_year(&mut year_img, cal, date, total_w, one_h);
        ret.overlay(&year_img.img, 0, 0);
        ret.overlay(&month.img, 0, one_h);
    } else {
        ret.overlay(&month.img, 0, 0);
    }
    apply_shadow_and_size(&ret.img, shadow, (size.width, size.height))
}

fn draw_year(canvas: &mut Canvas, cal: &HorizontalCalendar, date: NaiveDate, total_w: i32, one_h: i32) {
    let rect = (0, 0, total_w, one_h);
    let solar = format!("{} {}", date.year(), date.month());
    let (sw, _) = canvas.draw_text_in_rect(rect, &solar, &cal.year_style, TextAlign::Near, TextAlign::Center);
    if cal.show_cn_cander {
        let cn = LunarDate::from_solar(date);
        let info = format!(" {}{}年 {}月", cn.china_year().trim_end_matches('年'), cn.animal(), cn.lunar_month_text());
        // C# 使用 MeasureString 宽度（含右侧内边距）作为农历年起点；扣除已绘公历文字的左内边距避免重叠
        let x_cn = sw as i32 + (cal.year_style.size * 0.15).round() as i32 + 4;
        canvas.draw_text_in_rect((x_cn, 0, (total_w - x_cn).max(1), one_h), &info, &cal.cn_year_style, TextAlign::Near, TextAlign::Center);
    }
    canvas.draw_line(0, one_h, total_w, one_h, cal.year_style.color, 3);
}

fn draw_one_day(
    cal: &HorizontalCalendar,
    date: NaiveDate,
    cur_date: NaiveDate,
    one_w: i32,
    one_h: i32,
) -> image::RgbaImage {
    let a = BASE * 4;
    let b = BASE * 3;
    let mut canvas = Canvas::new(one_w as u32, one_h as u32);
    let mut day_color = cal.day_style.color;
    let mut cn_color = cal.cn_day_style.color;
    let weekday = date.weekday().num_days_from_sunday();
    if cal.show_week_end && (weekday == 0 || weekday == 6) {
        day_color = cal.week_end_color;
        cn_color = cal.week_end_color;
    }
    if cal.show_today && date == cur_date {
        match cal.today_style {
            EnumTodayStyle::Highlight => {
                day_color = cal.today_color;
                cn_color = cal.today_color;
            }
            EnumTodayStyle::Circle => {
                let r = one_w.min(one_h);
                canvas.draw_ellipse_outline(
                    (one_w / 2) as f32, (one_h / 2) as f32,
                    (r - 6) as f32 / 2.0, (r - 6) as f32 / 2.0,
                    cal.today_color, 3.0,
                );
            }
        }
    }
    let mut day_style = cal.day_style.clone();
    day_style.color = day_color;
    canvas.draw_text_in_rect((0, 0, a, b), &date.day().to_string(), &day_style, TextAlign::Center, TextAlign::Center);

    if cal.show_cn_cander {
        let mut cn_style = cal.cn_day_style.clone();
        cn_style.color = cn_color;
        let cn_day = cn_day_str(date, true, !cal.show_year);
        match cal.cn_space {
            CnSpace::Bottom => {
                canvas.draw_text_in_rect((0, b - BASE, one_w, BASE * 2), &cn_day, &cn_style, TextAlign::Center, TextAlign::Center);
            }
            CnSpace::Right => {
                let vertical: String = cn_day.chars().map(|c| c.to_string()).collect::<Vec<_>>().join("\n");
                canvas.draw_text_in_rect((a - BASE * 2, 0, BASE * 3, one_h), &vertical, &cn_style, TextAlign::Center, TextAlign::Center);
            }
        }
    }
    if cal.show_holiday {
        if is_holiday(date) { canvas.draw_top_right_dot(3.0, cal.holiday_color, 5.0, None); }
        if is_workday(date) { canvas.draw_top_right_dot(3.0, cal.workday_color, 5.0, None); }
    }
    canvas.img
}
