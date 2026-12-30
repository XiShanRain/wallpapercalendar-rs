//! 移植 `Calendars/WeekCalendar/WeekCalendar.cs`（经典月历布局，但只显示当前周 7 天）

use crate::model::{CnSpace, EnumWeekStyle, Shadow, WeekCalendar};
use crate::render::calendar_common::{BASE, DayCellStyle, draw_day_cell};
use crate::render::canvas::{Canvas, TextAlign};
use crate::render::lunar::{
    CHINESE_WEEK_NAME, CN_WEEK_NAME, ENGLISH_WEEK_NAME, EN_WEEK_NAME, LunarDate, day_of_order,
};
use crate::render::phrase::apply_shadow_and_size;
use chrono::{Datelike, Duration, NaiveDate};

pub fn build_week(cal: &WeekCalendar, date: NaiveDate, shadow: &Shadow) -> image::RgbaImage {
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

    let year_h = if cal.show_year { one_h } else { 0 };
    let week_num_w = if cal.show_week_num { BASE } else { 0 };
    let total_w = one_w * 7 + week_num_w;
    let total_h = year_h + one_h * 2;
    let mut ret = Canvas::new(total_w as u32, total_h as u32);

    if cal.show_year {
        let mut year_img = Canvas::new((one_w * 7) as u32, one_h as u32);
        draw_year(&mut year_img, cal, date, one_w, one_h);
        ret.overlay(&year_img.img, 0, 0);
    }

    let mut week_img = Canvas::new((one_w * 7) as u32, one_h as u32);
    draw_week(&mut week_img, cal, one_w, one_h);

    let mut week_num_img = Canvas::new((BASE * 2) as u32, one_h as u32);
    if cal.show_week_num {
        let year_first = NaiveDate::from_ymd_opt(date.year(), 1, 1).unwrap();
        let mut days_for_week = year_first.weekday().num_days_from_sunday() as i32 + date.ordinal() as i32;
        match cal.week_order {
            crate::model::EnumWeekOrder::Saturday => days_for_week += 1,
            crate::model::EnumWeekOrder::Monday => days_for_week -= 1,
            crate::model::EnumWeekOrder::Sunday => {}
        }
        let mut week_num = days_for_week.div_euclid(7);
        if days_for_week % 7 > 0 { week_num += 1; }
        week_num_img.draw_text_in_rect((0, 0, BASE * 2, one_h), &week_num.to_string(), &cal.week_num_style, TextAlign::Center, TextAlign::Center);
    }

    let mut cander = Canvas::new((one_w * 7) as u32, one_h as u32);
    let first_day = date - Duration::days(day_of_order(date, cal.week_order) as i64);
    let style = DayCellStyle {
        day_style: &cal.day_style,
        cn_day_style: &cal.cn_day_style,
        show_cn_cander: cal.show_cn_cander,
        cn_space: cal.cn_space,
        show_year: cal.show_year,
        show_week_end: cal.show_week_end,
        week_end_color: cal.week_end_color,
        show_today: cal.show_today,
        today_style: cal.today_style,
        today_color: cal.today_color,
        show_holiday: cal.show_holiday,
        holiday_color: cal.holiday_color,
        workday_color: cal.workday_color,
        dot_in_cell: true,
    };
    for i in 0..7 {
        let d = first_day + Duration::days(i);
        let cell = draw_day_cell(&style, d, date, one_w, one_h);
        cander.overlay(&cell, (i * one_w as i64) as i32, 0);
    }

    if cal.show_week_num {
        ret.overlay(&week_img.img, week_num_img.width() as i32 - BASE, year_h);
        ret.overlay(&week_num_img.img, 0, year_h + one_h);
        ret.overlay(&cander.img, week_num_img.width() as i32 - BASE, year_h + one_h);
    } else {
        ret.overlay(&week_img.img, 0, year_h);
        ret.overlay(&cander.img, 0, year_h + one_h);
    }
    apply_shadow_and_size(&ret.img, shadow, (size.width, size.height))
}

fn draw_year(canvas: &mut Canvas, cal: &WeekCalendar, date: NaiveDate, one_w: i32, one_h: i32) {
    let w = one_w * 7;
    let rect = (0, 0, w, one_h);
    canvas.draw_text_in_rect(rect, &format!("{} {}", date.year(), date.month()), &cal.year_style, TextAlign::Near, TextAlign::Center);
    if cal.show_cn_cander {
        let cn = LunarDate::from_solar(date);
        let info = format!("{}{}年 {}月", cn.china_year().trim_end_matches('年'), cn.animal(), cn.lunar_month_text());
        canvas.draw_text_in_rect(rect, &info, &cal.cn_year_style, TextAlign::Far, TextAlign::Center);
    }
    canvas.draw_line(0, one_h, w, one_h, cal.year_style.color, 3);
}

fn draw_week(canvas: &mut Canvas, cal: &WeekCalendar, one_w: i32, one_h: i32) {
    for i in 0..7 {
        let mut p = match cal.week_order {
            crate::model::EnumWeekOrder::Sunday => i,
            crate::model::EnumWeekOrder::Monday => i - 1,
            crate::model::EnumWeekOrder::Saturday => i + 1,
        };
        if p < 0 { p = 6; }
        if p > 6 { p = 0; }
        let color = if cal.show_week_end && (i == 0 || i == 6) { cal.week_end_color } else { cal.week_style.color };
        let mut style = cal.week_style.clone();
        style.color = color;
        let i = i as usize;
        let name = match cal.week_show_style {
            EnumWeekStyle::Chinese => CHINESE_WEEK_NAME[i].to_string(),
            EnumWeekStyle::CnZy => format!("周{}", CN_WEEK_NAME[i]),
            EnumWeekStyle::Cn => CN_WEEK_NAME[i].to_string(),
            EnumWeekStyle::English => ENGLISH_WEEK_NAME[i].to_string(),
            EnumWeekStyle::En => EN_WEEK_NAME[i].to_string(),
        };
        canvas.draw_text_in_rect((p * one_w, 0, one_w, one_h), &name, &style, TextAlign::Center, TextAlign::Center);
    }
}
