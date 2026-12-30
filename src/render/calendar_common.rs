//! Classic / Horizontal / Week 三种日历共用的日期单元格绘制

use crate::model::{CnSpace, EnumTodayStyle, FontStyle, Rgba, is_holiday, is_workday};
use crate::render::canvas::{Canvas, TextAlign};
use crate::render::lunar::cn_day_str;
use chrono::{Datelike, NaiveDate};
use image::RgbaImage;

pub const BASE: i32 = 12;

pub struct DayCellStyle<'a> {
    pub day_style: &'a FontStyle,
    pub cn_day_style: &'a FontStyle,
    pub show_cn_cander: bool,
    pub cn_space: CnSpace,
    /// 是否显示年份（决定是否把初一显示为「正月」）
    pub show_year: bool,
    pub show_week_end: bool,
    pub week_end_color: Rgba,
    pub show_today: bool,
    pub today_style: EnumTodayStyle,
    pub today_color: Rgba,
    pub show_holiday: bool,
    pub holiday_color: Rgba,
    pub workday_color: Rgba,
    /// 是否在单元格内绘制假期圆点（Classic 在 DrawOneMonth 中绘制）
    pub dot_in_cell: bool,
}

pub fn draw_day_cell(
    s: &DayCellStyle<'_>,
    date: NaiveDate,
    cur_date: NaiveDate,
    one_w: i32,
    one_h: i32,
) -> RgbaImage {
    let a = BASE * 4;
    let b = BASE * 3;
    let mut canvas = Canvas::new(one_w as u32, one_h as u32);
    let mut day_color = s.day_style.color;
    let mut cn_color = s.cn_day_style.color;
    let weekday = date.weekday().num_days_from_sunday();
    if s.show_week_end && (weekday == 0 || weekday == 6) {
        day_color = s.week_end_color;
        cn_color = s.week_end_color;
    }
    if s.show_today && date == cur_date {
        match s.today_style {
            EnumTodayStyle::Highlight => {
                day_color = s.today_color;
                cn_color = s.today_color;
            }
            EnumTodayStyle::Circle => {
                let r = one_w.min(one_h);
                canvas.draw_ellipse_outline(
                    (one_w / 2) as f32, (one_h / 2) as f32,
                    (r - 6) as f32 / 2.0, (r - 6) as f32 / 2.0,
                    s.today_color, 3.0,
                );
            }
        }
    }

    let mut day_style = s.day_style.clone();
    day_style.color = day_color;
    canvas.draw_text_in_rect((0, 0, a, b), &date.day().to_string(), &day_style, TextAlign::Center, TextAlign::Center);

    if s.show_cn_cander {
        let mut cn_style = s.cn_day_style.clone();
        cn_style.color = cn_color;
        let cn_day = cn_day_str(date, true, !s.show_year);
        match s.cn_space {
            CnSpace::Bottom => {
                canvas.draw_text_in_rect((0, b - BASE, one_w, BASE * 2), &cn_day, &cn_style, TextAlign::Center, TextAlign::Center);
            }
            CnSpace::Right => {
                let vertical: String = cn_day.chars().map(|c| c.to_string()).collect::<Vec<_>>().join("\n");
                canvas.draw_text_in_rect((a - BASE * 2, 0, BASE * 3, one_h), &vertical, &cn_style, TextAlign::Center, TextAlign::Center);
            }
        }
    }
    if s.show_holiday && s.dot_in_cell {
        if is_holiday(date) { canvas.draw_top_right_dot(3.0, s.holiday_color, 5.0, None); }
        if is_workday(date) { canvas.draw_top_right_dot(3.0, s.workday_color, 5.0, None); }
    }
    canvas.img
}
