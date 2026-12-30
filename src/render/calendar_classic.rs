//! 移植 `Calendars/Classic/ClassicCalendar.cs`（_BaseSize = 12）

use crate::model::{CnSpace, ClassicCalendar, EnumTodayStyle, Shadow, is_holiday, is_workday};
use crate::render::canvas::{Canvas, TextAlign};
use crate::render::lunar::{cn_day_str, day_of_order};
use crate::render::phrase::apply_shadow_and_size;
use chrono::{Datelike, Duration, NaiveDate};

const BASE: i32 = 12;

pub fn build_classic(cal: &ClassicCalendar, date: NaiveDate, shadow: &Shadow) -> image::RgbaImage {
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

    let mut year_img = Canvas::new((one_w * 7) as u32, one_h as u32);
    let mut year_h = 0;
    if cal.show_year {
        draw_year(&mut year_img, cal, date, one_w, one_h);
        year_h = one_h;
    }
    let mut week_img = Canvas::new((one_w * 7) as u32, one_h as u32);
    draw_week(&mut week_img, cal, one_w, one_h);

    let (month_img, week_num_img) = draw_one_month(cal, date, one_w, one_h);

    let week_num_w = if cal.show_week_num { BASE } else { 0 };
    let total_w = one_w * 7 + week_num_w;
    let total_h = year_h + one_h + month_img.height() as i32;
    let mut ret = Canvas::new(total_w as u32, total_h as u32);

    if cal.show_year {
        ret.overlay(&year_img.img, 0, 0);
    }
    if cal.show_week_num {
        ret.overlay(&week_img.img, week_num_img.width() as i32 - BASE, year_h);
        ret.overlay(&week_num_img, 0, year_h + one_h);
        ret.overlay(&month_img, week_num_img.width() as i32 - BASE, year_h + one_h);
    } else {
        ret.overlay(&week_img.img, 0, year_h);
        ret.overlay(&month_img, 0, year_h + one_h);
    }
    apply_shadow_and_size(&ret.img, shadow, (size.width, size.height))
}

fn draw_year(canvas: &mut Canvas, cal: &ClassicCalendar, date: NaiveDate, one_w: i32, one_h: i32) {
    let w = one_w * 7;
    let rect = (0, 0, w, one_h);
    let solar = format!("{} {}", date.year(), date.month());
    canvas.draw_text_in_rect(rect, &solar, &cal.year_style, TextAlign::Near, TextAlign::Center);
    if cal.show_cn_cander {
        let cn = crate::render::lunar::LunarDate::from_solar(date);
        // C# 原版：Cn.LunarYearSexagenary + Cn.LunarYearAnimal + "年 " + Cn.LunarMonthText + "月"
        let sexagenary = cn.china_year().trim_end_matches('年').to_string();
        let info = format!("{sexagenary}{}年 {}月", cn.animal(), cn.lunar_month_text());
        canvas.draw_text_in_rect(rect, &info, &cal.cn_year_style, TextAlign::Far, TextAlign::Center);
    }
    canvas.draw_line(0, one_h, w, one_h, cal.year_style.color, 3);
}

fn draw_week(canvas: &mut Canvas, cal: &ClassicCalendar, one_w: i32, one_h: i32) {
    for i in 0..7 {
        let mut p = match cal.week_order {
            crate::model::EnumWeekOrder::Sunday => i,
            crate::model::EnumWeekOrder::Monday => i - 1,
            crate::model::EnumWeekOrder::Saturday => i + 1,
        };
        if p < 0 { p = 6; }
        if p > 6 { p = 0; }
        let color = if cal.show_week_end && (i == 0 || i == 6) {
            cal.week_end_color
        } else {
            cal.week_style.color
        };
        let mut style = cal.week_style.clone();
        style.color = color;
        // 星期样式按 i（星期日=0）取文本，位置按 p 放置
        let name = week_name_by_index(i, cal.week_show_style);
        canvas.draw_text_in_rect((p * one_w, 0, one_w, one_h), &name, &style, TextAlign::Center, TextAlign::Center);
    }
}

fn week_name_by_index(i: i32, style: crate::model::EnumWeekStyle) -> String {
    use crate::model::EnumWeekStyle;
    use crate::render::lunar::{CHINESE_WEEK_NAME, CN_WEEK_NAME, ENGLISH_WEEK_NAME, EN_WEEK_NAME};
    let i = i.clamp(0, 6) as usize;
    match style {
        EnumWeekStyle::Chinese => CHINESE_WEEK_NAME[i].into(),
        EnumWeekStyle::CnZy => format!("周{}", CN_WEEK_NAME[i]),
        EnumWeekStyle::Cn => CN_WEEK_NAME[i].into(),
        EnumWeekStyle::English => ENGLISH_WEEK_NAME[i].into(),
        EnumWeekStyle::En => EN_WEEK_NAME[i].into(),
    }
}

fn draw_one_month(
    cal: &ClassicCalendar,
    date: NaiveDate,
    one_w: i32,
    one_h: i32,
) -> (image::RgbaImage, image::RgbaImage) {
    let first = NaiveDate::from_ymd_opt(date.year(), date.month(), 1).unwrap();
    let first_col = day_of_order(first, cal.week_order) as i32;
    let sum_day = crate::model::days_in_month(date.year(), date.month()) as i32;
    let rows = (sum_day + first_col + 6) / 7;

    let mut month = Canvas::new((one_w * 7) as u32, (one_h * rows) as u32);
    let mut cur_l = first_col;
    let mut cur_h = 0;
    for day in 1..=sum_day {
        let d = NaiveDate::from_ymd_opt(date.year(), date.month(), day as u32).unwrap();
        let day_img = draw_one_day(cal, d, date, one_w, one_h);
        month.overlay(&day_img, cur_l * one_w, cur_h * one_h);
        if cal.show_holiday {
            draw_holiday_dots(&mut month, d, cur_l * one_w, cur_h * one_h, cal, one_w);
        }
        cur_l += 1;
        if cur_l > 6 {
            cur_l = 0;
            cur_h += 1;
        }
    }

    if cal.is_fill {
        if cur_l < 6 {
            let mut d = NaiveDate::from_ymd_opt(date.year(), date.month(), sum_day as u32).unwrap();
            for i in cur_l..=6 {
                d += Duration::days(1);
                let day_img = draw_one_day(cal, d, date, one_w, one_h);
                month.overlay_with_opacity(&day_img, i * one_w, cur_h * one_h, cal.alpha_of_fill);
                if cal.show_holiday {
                    draw_holiday_dots(&mut month, d, i * one_w, cur_h * one_h, cal, one_w);
                }
            }
        }
        if first_col > 0 {
            let mut d = first;
            for i in (0..first_col).rev() {
                d -= Duration::days(1);
                let day_img = draw_one_day(cal, d, date, one_w, one_h);
                month.overlay_with_opacity(&day_img, i * one_w, 0, cal.alpha_of_fill);
                if cal.show_holiday {
                    draw_holiday_dots(&mut month, d, i * one_w, 0, cal, one_w);
                }
            }
        }
    }

    // 周数
    let mut week_num = Canvas::new((BASE * 2) as u32, (one_h * rows) as u32);
    if cal.show_week_num {
        let year_first = NaiveDate::from_ymd_opt(date.year(), 1, 1).unwrap();
        let mut days_for_week = year_first.weekday().num_days_from_sunday() as i32 + first.ordinal() as i32;
        match cal.week_order {
            crate::model::EnumWeekOrder::Saturday => days_for_week += 1,
            crate::model::EnumWeekOrder::Monday => days_for_week -= 1,
            crate::model::EnumWeekOrder::Sunday => {}
        }
        let mut first_week_num = days_for_week.div_euclid(7);
        if days_for_week % 7 > 0 { first_week_num += 1; }
        for i in 0..rows {
            let num = (first_week_num + i as i32).to_string();
            week_num.draw_text_in_rect((0, i * one_h, BASE * 2, one_h), &num, &cal.week_num_style, TextAlign::Center, TextAlign::Center);
        }
    }
    (month.img, week_num.img)
}

fn draw_holiday_dots(canvas: &mut Canvas, date: NaiveDate, ox: i32, oy: i32, cal: &ClassicCalendar, cell_w: i32) {
    let mut tmp = Canvas::new(cell_w as u32, 32);
    if is_holiday(date) { tmp.draw_top_right_dot(3.0, cal.holiday_color, 5.0, Some(cell_w as f32)); }
    if is_workday(date) { tmp.draw_top_right_dot(3.0, cal.workday_color, 5.0, Some(cell_w as f32)); }
    canvas.overlay(&tmp.img, ox, oy);
}

fn draw_one_day(
    cal: &ClassicCalendar,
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
                    (one_w / 2) as f32,
                    (one_h / 2) as f32,
                    (r - 6) as f32 / 2.0,
                    (r - 6) as f32 / 2.0,
                    cal.today_color,
                    3.0,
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
    canvas.img
}

/// 供公共模块调用的统一入口签名适配
pub fn build(cal: &ClassicCalendar, date: NaiveDate, shadow: &Shadow) -> image::RgbaImage {
    build_classic(cal, date, shadow)
}
