//! 移植 `Calendars/Vertical/VerticalCalendar.cs`（纵向列表：年份 + 日期区间）

use crate::model::{EnumDisplayArea, Festivals, Shadow, VerticalCalendar, is_holiday, is_workday};
use crate::render::canvas::{Canvas, TextAlign};
use crate::render::lunar::{LunarDate, cn_day_str, day_of_order, week_str};
use crate::render::phrase::apply_shadow_and_size;
use chrono::{Datelike, Duration, NaiveDate};
use image::RgbaImage;

pub fn build_vertical(
    cal: &VerticalCalendar,
    date: NaiveDate,
    today: NaiveDate,
    festivals: &Festivals,
    shadow: &Shadow,
) -> RgbaImage {
    let (begin, end) = match cal.display_area {
        EnumDisplayArea::NearDays => {
            let days = cal.display_days.max(1) as i64;
            (date, date + Duration::days(days - 1))
        }
        EnumDisplayArea::OneMonth => {
            let b = NaiveDate::from_ymd_opt(date.year(), date.month(), 1).unwrap();
            let next = if date.month() == 12 {
                NaiveDate::from_ymd_opt(date.year() + 1, 1, 1).unwrap()
            } else {
                NaiveDate::from_ymd_opt(date.year(), date.month() + 1, 1).unwrap()
            };
            (b, next - Duration::days(1))
        }
        EnumDisplayArea::OneWeek => {
            let b = date - Duration::days(day_of_order(date, cal.week_order) as i64);
            (b, b + Duration::days(6))
        }
    };

    let (year_img, year_h) = draw_year(cal, date);
    let (date_area, area_w, area_h) = draw_date_area(cal, begin, end, today, festivals);
    let ret_w = year_img.width().max(area_w);
    let total_h = year_h + area_h + 2;
    let mut ret = Canvas::new(ret_w, total_h);
    if cal.year_style.display {
        ret.overlay(&year_img, 0, 0);
        ret.draw_line(0, year_h as i32, ret_w as i32, year_h as i32, cal.year_style.color, 2);
    }
    ret.overlay(&date_area, 0, (year_h + 2) as i32);
    apply_shadow_and_size(&ret.img, shadow, (cal.base.size.width, cal.base.size.height))
}

fn draw_year(cal: &VerticalCalendar, date: NaiveDate) -> (RgbaImage, u32) {
    let str_year = format!("{} {}", date.year(), date.month());
    let cn = LunarDate::from_solar(date);
    let str_cn = format!(
        " {}{}年 {}月",
        cn.china_year().trim_end_matches('年'),
        cn.animal(),
        cn.lunar_month_text()
    );
    let sy = if cal.year_style.display { measure(&str_year, &cal.year_style) } else { (0, 0) };
    let sc = if cal.cn_year_style.display { measure(&str_cn, &cal.cn_year_style) } else { (0, 0) };
    let h = sy.1.max(sc.1).max(1);
    let year_w = sy.0;
    let cn_w = sc.0;
    let mut canvas = Canvas::new((year_w + cn_w).max(1), h);
    if cal.year_style.display {
        canvas.draw_text_in_rect((0, 0, year_w as i32, h as i32), &str_year, &cal.year_style, TextAlign::Center, TextAlign::Center);
    }
    if cal.cn_year_style.display {
        canvas.draw_text_in_rect((year_w as i32, 0, cn_w as i32, h as i32), &str_cn, &cal.cn_year_style, TextAlign::Near, TextAlign::Center);
    }
    (canvas.img, h)
}

struct Layout {
    data_w: i32,
    data_h: i32,
    cn_w: i32,
    cn_h: i32,
    week_w: i32,
    week_h: i32,
    fest_w: i32,
    fest_h: i32,
    one_w: i32,
    one_h: i32,
}

fn compute_layout(cal: &VerticalCalendar) -> Layout {
    let sq = measure("88", &cal.day_style);
    let side = sq.0.max(sq.1) as i32;
    let cn = if cal.cn_day_style.display { measure("重阳", &cal.cn_day_style) } else { (0, 0) };
    let week = if cal.week_style.display {
        let s = week_str(NaiveDate::from_ymd_opt(2010, 7, 15).unwrap(), cal.week_show_style);
        measure(&s, &cal.week_style)
    } else { (0, 0) };
    let cn_h = cn.1.max(week.1) as i32;
    let week_h = cn_h;
    let fest = if cal.festival_style.display {
        measure("元旦节劳动节国庆节春节", &cal.festival_style)
    } else { (0, 0) };
    let one_w = side + (cn.0 as i32 + week.0 as i32).max(fest.0 as i32);
    let one_h = (cn_h + fest.1 as i32).max(side);
    Layout {
        data_w: side, data_h: side,
        cn_w: cn.0 as i32, cn_h,
        week_w: week.0 as i32, week_h,
        fest_w: fest.0 as i32, fest_h: fest.1 as i32,
        one_w, one_h,
    }
}

fn draw_date_area(
    cal: &VerticalCalendar,
    begin: NaiveDate,
    end: NaiveDate,
    today: NaiveDate,
    festivals: &Festivals,
) -> (RgbaImage, u32, u32) {
    let l = compute_layout(cal);
    let mut d = begin;
    let mut days = Vec::new();
    while d <= end {
        days.push(d);
        d += Duration::days(1);
    }
    let mut canvas = Canvas::new(l.one_w.max(1) as u32, (l.one_h.max(1) as u32) * days.len().max(1) as u32);
    for (i, date) in days.iter().enumerate() {
        let cell = draw_one_day(cal, *date, today, festivals, &l);
        canvas.overlay(&cell, 0, (i as i32) * l.one_h.max(1));
    }
    (canvas.img, l.one_w.max(1) as u32, (l.one_h.max(1) as u32) * days.len().max(1) as u32)
}

fn draw_one_day(
    cal: &VerticalCalendar,
    date: NaiveDate,
    today: NaiveDate,
    festivals: &Festivals,
    l: &Layout,
) -> RgbaImage {
    let mut canvas = Canvas::new(l.one_w as u32, l.one_h as u32);
    let mut day_color = cal.day_style.color;
    let mut cn_color = cal.cn_day_style.color;
    let mut week_color = cal.week_style.color;
    let mut fest_color = cal.festival_style.color;
    let wd = date.weekday().num_days_from_sunday();
    if cal.show_week_end && (wd == 0 || wd == 6) {
        day_color = cal.week_end_color;
        cn_color = cal.week_end_color;
        week_color = cal.week_end_color;
        fest_color = cal.week_end_color;
    }
    // C# 原版使用 DateTime.Today（此处传入当前系统日期），且不考虑 ShowToday 以外样式
    if cal.show_today && date == today {
        day_color = cal.today_color;
        cn_color = cal.today_color;
        week_color = cal.today_color;
        fest_color = cal.today_color;
    }

    let mut style = cal.day_style.clone();
    style.color = day_color;
    canvas.draw_text_in_rect((0, 0, l.data_w, l.data_h), &date.day().to_string(), &style, TextAlign::Center, TextAlign::Center);

    let str_cn = cn_day_str(date, true, !cal.year_style.display);
    if cal.cn_day_style.display {
        let mut s = cal.cn_day_style.clone();
        s.color = cn_color;
        let y = l.one_h - (l.cn_h + l.fest_h);
        canvas.draw_text_in_rect((l.data_w, y, l.cn_w, l.cn_h), &str_cn, &s, TextAlign::Near, TextAlign::Center);
    }

    if cal.show_holiday {
        if is_holiday(date) { canvas.draw_top_right_dot(3.0, cal.holiday_color, 5.0, Some(l.data_w as f32)); }
        if is_workday(date) { canvas.draw_top_right_dot(3.0, cal.workday_color, 5.0, Some(l.data_w as f32)); }
    }

    if cal.week_style.display {
        let mut s = cal.week_style.clone();
        s.color = week_color;
        let y = l.one_h - (l.cn_h + l.fest_h);
        canvas.draw_text_in_rect((l.data_w + l.cn_w, y, l.week_w, l.week_h), &week_str(date, cal.week_show_style), &s, TextAlign::Near, TextAlign::Center);
    }

    if cal.festival_style.display {
        let mut s = cal.festival_style.clone();
        s.color = fest_color;
        let text = festivals.festivals_str(date, false, ";");
        let y = l.one_h - l.fest_h;
        canvas.draw_text_in_rect((l.data_w, y, l.fest_w, l.fest_h), &text, &s, TextAlign::Near, TextAlign::Center);
    }
    canvas.img
}

fn measure(text: &str, style: &crate::model::FontStyle) -> (u32, u32) {
    crate::render::canvas::measure_text(text, style)
}
