use super::color::{FontStyle, Rgba};
use super::element::{ElementBase, Size};
use super::enums::{
    CnSpace, EnumDisplayArea, EnumTodayStyle, EnumWeekOrder, EnumWeekStyle,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassicCalendar {
    pub base: ElementBase,
    pub show_cn_cander: bool,
    pub cn_space: CnSpace,
    pub day_style: FontStyle,
    pub cn_day_style: FontStyle,
    pub week_style: FontStyle,
    pub year_style: FontStyle,
    pub cn_year_style: FontStyle,
    pub show_year: bool,
    pub show_week_end: bool,
    pub week_end_color: Rgba,
    pub show_today: bool,
    pub today_style: EnumTodayStyle,
    pub today_color: Rgba,
    pub week_order: EnumWeekOrder,
    pub show_week_num: bool,
    pub week_num_style: FontStyle,
    pub week_show_style: EnumWeekStyle,
    pub show_holiday: bool,
    pub holiday_color: Rgba,
    pub workday_color: Rgba,
    pub is_fill: bool,
    pub alpha_of_fill: f32,
}

impl Default for ClassicCalendar {
    fn default() -> Self {
        Self {
            base: ElementBase { size: Size { width: 400, height: 300 }, ..Default::default() },
            show_cn_cander: true,
            cn_space: CnSpace::Bottom,
            day_style: FontStyle::arial(18.0, Rgba::WHITE),
            cn_day_style: FontStyle::yahei(9.0, Rgba::WHITE),
            week_style: FontStyle::yahei(9.0, Rgba::WHITE),
            year_style: FontStyle::arial(18.0, Rgba::WHITE),
            cn_year_style: FontStyle::yahei(18.0, Rgba::WHITE),
            show_year: true,
            show_week_end: true,
            week_end_color: Rgba::ORANGE,
            show_today: true,
            today_style: EnumTodayStyle::Circle,
            today_color: Rgba::RED,
            week_order: EnumWeekOrder::Sunday,
            show_week_num: false,
            week_num_style: FontStyle::arial(12.0, Rgba::SILVER),
            week_show_style: EnumWeekStyle::Chinese,
            show_holiday: true,
            holiday_color: Rgba::LIME,
            workday_color: Rgba::CRIMSON,
            is_fill: true,
            alpha_of_fill: 0.3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HorizontalCalendar {
    pub base: ElementBase,
    pub show_cn_cander: bool,
    pub cn_space: CnSpace,
    pub day_style: FontStyle,
    pub cn_day_style: FontStyle,
    pub year_style: FontStyle,
    pub cn_year_style: FontStyle,
    pub show_year: bool,
    pub show_week_end: bool,
    pub week_end_color: Rgba,
    pub show_today: bool,
    pub today_style: EnumTodayStyle,
    pub today_color: Rgba,
    pub show_holiday: bool,
    pub holiday_color: Rgba,
    pub workday_color: Rgba,
}

impl Default for HorizontalCalendar {
    fn default() -> Self {
        Self {
            base: ElementBase { size: Size { width: 1000, height: 60 }, ..Default::default() },
            show_cn_cander: true,
            cn_space: CnSpace::Bottom,
            day_style: FontStyle::arial(18.0, Rgba::WHITE),
            cn_day_style: FontStyle::yahei(9.0, Rgba::WHITE),
            year_style: FontStyle::arial(18.0, Rgba::WHITE),
            cn_year_style: FontStyle::yahei(18.0, Rgba::WHITE),
            show_year: true,
            show_week_end: true,
            week_end_color: Rgba::ORANGE,
            show_today: true,
            today_style: EnumTodayStyle::Circle,
            today_color: Rgba::RED,
            show_holiday: true,
            holiday_color: Rgba::GREEN,
            workday_color: Rgba::ORANGE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeekCalendar {
    pub base: ElementBase,
    pub show_cn_cander: bool,
    pub cn_space: CnSpace,
    pub day_style: FontStyle,
    pub cn_day_style: FontStyle,
    pub week_style: FontStyle,
    pub year_style: FontStyle,
    pub cn_year_style: FontStyle,
    pub show_year: bool,
    pub show_week_end: bool,
    pub week_end_color: Rgba,
    pub show_today: bool,
    pub today_style: EnumTodayStyle,
    pub today_color: Rgba,
    pub week_order: EnumWeekOrder,
    pub show_week_num: bool,
    pub week_num_style: FontStyle,
    pub week_show_style: EnumWeekStyle,
    pub show_holiday: bool,
    pub holiday_color: Rgba,
    pub workday_color: Rgba,
}

impl Default for WeekCalendar {
    fn default() -> Self {
        Self {
            base: ElementBase { size: Size { width: 400, height: 120 }, ..Default::default() },
            show_cn_cander: true,
            cn_space: CnSpace::Bottom,
            day_style: FontStyle::arial(18.0, Rgba::WHITE),
            cn_day_style: FontStyle::yahei(9.0, Rgba::WHITE),
            week_style: FontStyle::yahei(9.0, Rgba::WHITE),
            year_style: FontStyle::arial(18.0, Rgba::WHITE),
            cn_year_style: FontStyle::yahei(18.0, Rgba::WHITE),
            show_year: true,
            show_week_end: true,
            week_end_color: Rgba::ORANGE,
            show_today: true,
            today_style: EnumTodayStyle::Circle,
            today_color: Rgba::RED,
            week_order: EnumWeekOrder::Sunday,
            show_week_num: false,
            week_num_style: FontStyle::arial(12.0, Rgba::SILVER),
            week_show_style: EnumWeekStyle::Chinese,
            show_holiday: true,
            holiday_color: Rgba::GREEN,
            workday_color: Rgba::ORANGE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerticalCalendar {
    pub base: ElementBase,
    pub year_style: FontStyle,
    pub cn_year_style: FontStyle,
    pub day_style: FontStyle,
    pub cn_day_style: FontStyle,
    pub week_style: FontStyle,
    pub festival_style: FontStyle,
    pub week_show_style: EnumWeekStyle,
    pub show_week_end: bool,
    pub week_end_color: Rgba,
    pub show_today: bool,
    pub today_color: Rgba,
    pub display_area: EnumDisplayArea,
    pub display_days: i32,
    pub week_order: EnumWeekOrder,
    pub show_holiday: bool,
    pub holiday_color: Rgba,
    pub workday_color: Rgba,
}

impl Default for VerticalCalendar {
    fn default() -> Self {
        Self {
            base: ElementBase { size: Size { width: 400, height: 800 }, ..Default::default() },
            year_style: FontStyle::arial(18.0, Rgba::WHITE),
            cn_year_style: FontStyle::yahei(18.0, Rgba::WHITE),
            day_style: FontStyle::arial(18.0, Rgba::WHITE),
            cn_day_style: FontStyle::yahei(9.0, Rgba::WHITE),
            week_style: FontStyle::yahei(9.0, Rgba::WHITE),
            festival_style: FontStyle::yahei(9.0, Rgba::WHITE),
            week_show_style: EnumWeekStyle::Chinese,
            show_week_end: true,
            week_end_color: Rgba::ORANGE,
            show_today: true,
            today_color: Rgba::RED,
            display_area: EnumDisplayArea::OneWeek,
            display_days: 10,
            week_order: EnumWeekOrder::Sunday,
            show_holiday: true,
            holiday_color: Rgba::GREEN,
            workday_color: Rgba::ORANGE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "calendar_type", rename_all = "snake_case")]
pub enum CalendarConfig {
    Classic(ClassicCalendar),
    Horizontal(HorizontalCalendar),
    Week(WeekCalendar),
    Vertical(VerticalCalendar),
}

impl CalendarConfig {
    pub fn base(&self) -> &ElementBase {
        match self {
            Self::Classic(c) => &c.base,
            Self::Horizontal(c) => &c.base,
            Self::Week(c) => &c.base,
            Self::Vertical(c) => &c.base,
        }
    }
    pub fn base_mut(&mut self) -> &mut ElementBase {
        match self {
            Self::Classic(c) => &mut c.base,
            Self::Horizontal(c) => &mut c.base,
            Self::Week(c) => &mut c.base,
            Self::Vertical(c) => &mut c.base,
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Classic(_) => "经典月历",
            Self::Horizontal(_) => "横向月历",
            Self::Week(_) => "周历",
            Self::Vertical(_) => "纵向月历",
        }
    }
}
