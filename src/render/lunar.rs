//! 移植自 `Lib/ChineseCalendarInfo.cs`：`ChineseCalendarInfo` 的文本表与
//! `ZmrSoft.ChineseCalendar.ChinaCalendar` 的农历位表 / 24 节气公式。
//! 输出与 C# 原版逐字一致（1900-01-31 起至 2049 年）。
#![allow(dead_code)]

use chrono::{Datelike, NaiveDate};

pub const CHINESE_NUMBER: &str = "〇一二三四五六七八九";
pub const CELESTIAL_STEM: &str = "甲乙丙丁戊己庚辛壬癸";
pub const TERRESTRIAL_BRANCH: &str = "子丑寅卯辰巳午未申酉戌亥";
pub const ANIMALS: &str = "鼠牛虎兔龙蛇马羊猴鸡狗猪";

pub const CHINESE_WEEK_NAME: [&str; 7] = ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"];
pub const CN_WEEK_NAME: [&str; 7] = ["日", "一", "二", "三", "四", "五", "六"];
pub const ENGLISH_WEEK_NAME: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
pub const EN_WEEK_NAME: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];

pub const CHINESE_DAY_NAME: [&str; 30] = [
    "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十",
    "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十",
    "廿一", "廿二", "廿三", "廿四", "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
];
pub const CHINESE_MONTH_NAME: [&str; 12] = ["正", "二", "三", "四", "五", "六", "七", "八", "九", "十", "十一", "十二"];
const CHINA_MONTH_NAME: [&str; 12] = ["正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "十一", "腊月"];
const DAY_STR1: [&str; 11] = ["日", "一", "二", "三", "四", "五", "六", "七", "八", "九", "十"];
const DAY_STR2: [&str; 5] = ["初", "十", "廿", "卅", "□"];
const GAN: [&str; 10] = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
const ZHI: [&str; 12] = ["子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥"];
const SOLAR_TERM_NAME: [&str; 24] = [
    "小寒", "大寒", "立春", "雨水", "惊蛰", "春分", "清明", "谷雨",
    "立夏", "小满", "芒种", "夏至", "小暑", "大暑", "立秋", "处暑",
    "白露", "秋分", "寒露", "霜降", "立冬", "小雪", "大雪", "冬至",
];
#[allow(dead_code)]
const S_TERM_INFO: [i32; 24] = [
    0, 21208, 42467, 63836, 85337, 107014, 128867, 150921,
    173149, 195551, 218072, 240693, 263343, 285989, 308563, 331033,
    353350, 375494, 397447, 419210, 440795, 462224, 483532, 504758,
];

/// 1900..2050 年农历编码表（与原 C# `ChinaCalendarInfo` 完全一致）
const CHINA_CALENDAR_INFO: [u32; 151] = [
    0x04bd8, 0x04ae0, 0x0a570, 0x054d5, 0x0d260, 0x0d950, 0x16554, 0x056a0, 0x09ad0, 0x055d2,
    0x04ae0, 0x0a5b6, 0x0a4d0, 0x0d250, 0x1d255, 0x0b540, 0x0d6a0, 0x0ada2, 0x095b0, 0x14977,
    0x04970, 0x0a4b0, 0x0b4b5, 0x06a50, 0x06d40, 0x1ab54, 0x02b60, 0x09570, 0x052f2, 0x04970,
    0x06566, 0x0d4a0, 0x0ea50, 0x06e95, 0x05ad0, 0x02b60, 0x186e3, 0x092e0, 0x1c8d7, 0x0c950,
    0x0d4a0, 0x1d8a6, 0x0b550, 0x056a0, 0x1a5b4, 0x025d0, 0x092d0, 0x0d2b2, 0x0a950, 0x0b557,
    0x06ca0, 0x0b550, 0x15355, 0x04da0, 0x0a5b0, 0x14573, 0x052b0, 0x0a9a8, 0x0e950, 0x06aa0,
    0x0aea6, 0x0ab50, 0x04b60, 0x0aae4, 0x0a570, 0x05260, 0x0f263, 0x0d950, 0x05b57, 0x056a0,
    0x096d0, 0x04dd5, 0x04ad0, 0x0a4d0, 0x0d4d4, 0x0d250, 0x0d558, 0x0b540, 0x0b6a0, 0x195a6,
    0x095b0, 0x049b0, 0x0a974, 0x0a4b0, 0x0b27a, 0x06a50, 0x06d40, 0x0af46, 0x0ab60, 0x09570,
    0x04af5, 0x04970, 0x064b0, 0x074a3, 0x0ea50, 0x06b58, 0x055c0, 0x0ab60, 0x096d5, 0x092e0,
    0x0c960, 0x0d954, 0x0d4a0, 0x0da50, 0x07552, 0x056a0, 0x0abb7, 0x025d0, 0x092d0, 0x0cab5,
    0x0a950, 0x0b4a0, 0x0baa4, 0x0ad50, 0x055d9, 0x04ba0, 0x0a5b0, 0x15176, 0x052b0, 0x0a930,
    0x07954, 0x06aa0, 0x0ad50, 0x05b52, 0x04b60, 0x0a6e6, 0x0a4e0, 0x0d260, 0x0ea65, 0x0d530,
    0x05aa0, 0x076a3, 0x096d0, 0x04bd7, 0x04ad0, 0x0a4d0, 0x1d0b6, 0x0d250, 0x0d520, 0x0dd45,
    0x0b5a0, 0x056d0, 0x055b2, 0x049b0, 0x0a577, 0x0a4b0, 0x0aa50, 0x1b255, 0x06d20, 0x0ada0,
    0x14b63,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LunarDate {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub is_leap: bool,
    /// 当月两个节气的 (名称, 月, 日)
    pub solar_terms: [(&'static str, u32, u32); 2],
}

fn year_info(year: i32) -> u32 {
    CHINA_CALENDAR_INFO[(year - 1900) as usize]
}

fn leap_month(year: i32) -> i32 {
    (year_info(year) & 0xf) as i32
}

fn leap_month_days(year: i32) -> i32 {
    if leap_month(year) != 0 {
        if (year_info(year) & 0x10000) != 0 { 30 } else { 29 }
    } else {
        0
    }
}

fn month_days(year: i32, month: i32) -> i32 {
    if (year_info(year) & (0x10000 >> month)) != 0 { 30 } else { 29 }
}

fn year_days(year: i32) -> i32 {
    let mut sum = 348;
    let mut i = 0x8000u32;
    while i > 0x8 {
        if (year_info(year) & i) != 0 { sum += 1; }
        i >>= 1;
    }
    sum + leap_month_days(year)
}

impl LunarDate {
    pub fn from_solar(date: NaiveDate) -> Self {
        let base_date = NaiveDate::from_ymd_opt(1900, 1, 31).unwrap();
        let mut sumdays = (date - base_date).num_days() as i32;
        let mut china_year = 1900;
        let mut tempdays = 0;
        while china_year < 2050 && sumdays > 0 {
            tempdays = year_days(china_year);
            sumdays -= tempdays;
            china_year += 1;
        }
        if sumdays < 0 {
            sumdays += tempdays;
            china_year -= 1;
        }
        let double_month = leap_month(china_year);
        let mut is_leap = false;
        let mut china_month = 1;
        while china_month < 13 && sumdays > 0 {
            if double_month > 0 && china_month == double_month + 1 && !is_leap {
                china_month -= 1;
                is_leap = true;
                tempdays = leap_month_days(china_year);
            } else {
                tempdays = month_days(china_year, china_month);
            }
            if is_leap && china_month == double_month + 1 {
                is_leap = false;
            }
            sumdays -= tempdays;
            china_month += 1;
        }
        if sumdays == 0 && double_month > 0 && china_month == double_month + 1 {
            if is_leap {
                is_leap = false;
            } else {
                is_leap = true;
                china_month -= 1;
            }
        }
        if sumdays < 0 {
            sumdays += tempdays;
            china_month -= 1;
        }
        let china_day = sumdays + 1;
        let solar_terms = compute_solar_terms(date.year(), date.month());
        Self {
            year: china_year,
            month: china_month,
            day: china_day,
            is_leap,
            solar_terms,
        }
    }

    /// 生肖（ChinaCalendar.GetAnimal）
    pub fn animal(&self) -> &'static str {
        let idx = (self.year - 4).rem_euclid(60) % 12;
        let bytes = ANIMALS.as_bytes();
        std::str::from_utf8(&bytes[(idx as usize) * 3..(idx as usize + 1) * 3]).unwrap_or("鼠")
    }

    /// 干支年 + "年"（ChinaCalendar.ChinaYear）
    pub fn china_year(&self) -> String {
        let idx = (self.year - 4).rem_euclid(60);
        let g = CELESTIAL_STEM.chars().nth((idx % 10) as usize).unwrap();
        let z = TERRESTRIAL_BRANCH.chars().nth((idx % 12) as usize).unwrap();
        format!("{g}{z}年")
    }

    /// ChineseCalendarInfo.LunarMonthText（"正"/"二"/... 或 "闰正" 等，调用方再拼接 "月"）
    pub fn lunar_month_text(&self) -> String {
        let name = CHINESE_MONTH_NAME[(self.month - 1).clamp(0, 11) as usize];
        if self.is_leap { format!("闰{name}") } else { name.to_string() }
    }

    /// ChinaCalendar.GetChinaMonth（"正月"/"二月"/.../"腊月"，闰月加"闰"）
    pub fn china_month_text(&self) -> String {
        let name = CHINA_MONTH_NAME[(self.month - 1).clamp(0, 11) as usize];
        if self.is_leap { format!("闰{name}") } else { name.to_string() }
    }

    /// ChineseCalendarInfo.LunarDayText（初一..三十）
    pub fn lunar_day_text(&self) -> &'static str {
        CHINESE_DAY_NAME[(self.day - 1).clamp(0, 29) as usize]
    }

    /// ChinaCalendar.GetChinaDay（与 LunarDayText 在 1..30 上等价）
    pub fn china_day_text(&self) -> String {
        match self.day {
            10 => "初十".into(),
            20 => "二十".into(),
            30 => "三十".into(),
            d => format!("{}{}", DAY_STR2[(d / 10).clamp(0, 4) as usize], DAY_STR1[(d % 10).clamp(0, 9) as usize]),
        }
    }

    /// ChinaCalendar.GetTermName：当天若为节气则返回名称，否则空串
    pub fn term_name(&self, date: NaiveDate) -> &'static str {
        for (name, m, d) in self.solar_terms {
            if date.day() == d && date.month() == m {
                return name;
            }
        }
        ""
    }
}

fn compute_solar_terms(year: i32, month: u32) -> [(&'static str, u32, u32); 2] {
    let m = month as i32;
    let mut out = [("", 1, 1); 2];
    for n in (m * 2 - 1)..=(m * 2) {
        let termdays = term(year, n);
        let mdays = anti_day_difference(year, termdays.floor());
        let sm1 = (mdays / 100.0).floor();
        let hour = (termdays.fract() * 24.0).floor() as u32;
        let _minute = ((termdays.fract() * 24.0 - hour as f64) * 60.0).floor() as u32;
        let t_month = ((n as f64 / 2.0).ceil()) as u32;
        let day = (mdays as i32) % 100;
        let idx = (n - m * 2 + 1) as usize;
        out[idx] = (SOLAR_TERM_NAME[(n - 1) as usize], t_month, day.max(1) as u32);
        let _ = sm1;
    }
    out
}

fn term(y: i32, n: i32) -> f64 {
    let yf = y as f64;
    let nf = n as f64;
    let jud = yf * (365.2423112 - 6.4e-14 * (yf - 100.0) * (yf - 100.0) - 3.047e-8 * (yf - 100.0))
        + 15.218427 * nf + 1721050.71301;
    let tht = 3e-4 * yf - 0.372781384 - 0.2617913325 * nf;
    let yrd = (1.945 * tht.sin() - 0.01206 * (2.0 * tht).sin()) * (1.048994 - 2.583e-5 * yf);
    let shuod = -18e-4 * (2.313908653 * yf - 0.439822951 - 3.0443 * nf).sin();
    jud + yrd + shuod - equivalent_standard_day(y, 1, 0) - 1721425.0
}

fn anti_day_difference(y: i32, mut x: f64) -> f64 {
    let mut m = 1;
    for j in 1..=12 {
        let ml = (day_difference(y, j + 1, 1) - day_difference(y, j, 1)) as f64;
        if x <= ml || j == 12 {
            m = j;
            break;
        }
        x -= ml;
    }
    100.0 * (m as f64) + x
}

fn equivalent_standard_day(y: i32, m: i32, d: i32) -> f64 {
    let mut v = ((y - 1) * 365 + (y - 1) / 4 + day_difference(y, m, d) - 2) as f64;
    if y > 1582 {
        v += (-(y - 1) / 100 + (y - 1) / 400 + 2) as f64;
    }
    v
}

fn day_difference(y: i32, m: i32, d: i32) -> i32 {
    let if_g = if_gregorian(y, m, d);
    let mut mon_l = [0, 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if if_g == 1 {
        if (y % 100 != 0 && y % 4 == 0) || (y % 400 == 0) {
            mon_l[2] += 1;
        }
    } else if y % 4 == 0 {
        mon_l[2] += 1;
    }
    let mut v = 0;
    for i in 0..=(m - 1).clamp(0, 12) as usize {
        v += mon_l[i];
    }
    v += d;
    if y == 1582 {
        if if_g == 1 { v -= 10; }
        if if_g == -1 { v = 0; }
    }
    v
}

fn if_gregorian(y: i32, m: i32, d: i32) -> i32 {
    if y > 1582 || (y == 1582 && m > 10) || (y == 1582 && m == 10 && d > 14) {
        1
    } else if y == 1582 && m == 10 && (5..=14).contains(&d) {
        -1
    } else {
        0
    }
}

/// 对应 `GetCnDayStr(Date, ShowTerm, ShowMonth)`，用于日历单元格农历文本
pub fn cn_day_str(date: NaiveDate, show_term: bool, show_month: bool) -> String {
    let cn = LunarDate::from_solar(date);
    let mut s = cn.lunar_day_text().to_string();
    if show_month && cn.day == 1 {
        s = format!("{}月", cn.lunar_month_text());
    }
    if show_term {
        let term = cn.term_name(date);
        if !term.is_empty() {
            s = term.to_string();
        }
    }
    s
}

/// 对应 `GetWeekStr(Date, EnumWeekStyle)`
pub fn week_str(date: NaiveDate, style: crate::model::EnumWeekStyle) -> String {
    let i = date.weekday().num_days_from_sunday() as usize;
    match style {
        crate::model::EnumWeekStyle::Chinese => CHINESE_WEEK_NAME[i].to_string(),
        crate::model::EnumWeekStyle::CnZy => format!("周{}", CN_WEEK_NAME[i]),
        crate::model::EnumWeekStyle::Cn => CN_WEEK_NAME[i].to_string(),
        crate::model::EnumWeekStyle::English => ENGLISH_WEEK_NAME[i].to_string(),
        crate::model::EnumWeekStyle::En => EN_WEEK_NAME[i].to_string(),
    }
}

/// 对应 `Calendar.DayOfWeek(Date, WeekOrder)`：返回按指定一周首日计算的 0..6 下标
pub fn day_of_order(date: NaiveDate, order: crate::model::EnumWeekOrder) -> usize {
    use crate::model::EnumWeekOrder;
    let mut ret = date.weekday().num_days_from_sunday() as i32;
    match order {
        EnumWeekOrder::Sunday => {}
        EnumWeekOrder::Monday => ret -= 1,
        EnumWeekOrder::Saturday => ret += 1,
    }
    if ret > 6 { ret = 0; }
    if ret < 0 { ret = 6; }
    ret as usize
}

/// 对应 `ChineseCalendarInfo.CalcConstellation`：星座与诞生石
pub fn constellation(date: NaiveDate) -> (&'static str, &'static str) {
    let i = date.month() * 100 + date.day();
    const CONSTELLATIONS: [&str; 12] = [
        "白羊座", "金牛座", "双子座", "巨蟹座", "狮子座", "处女座",
        "天秤座", "天蝎座", "射手座", "摩羯座", "水瓶座", "双鱼座",
    ];
    const BIRTH_STONES: [&str; 12] = [
        "钻石", "蓝宝石", "玛瑙", "珍珠", "红宝石", "红条纹玛瑙",
        "蓝宝石", "猫眼石", "黄宝石", "土耳其玉", "紫水晶", "月长石，血石",
    ];
    let j = if (321..=419).contains(&i) { 0 }
        else if (420..=520).contains(&i) { 1 }
        else if (521..=621).contains(&i) { 2 }
        else if (622..=722).contains(&i) { 3 }
        else if (723..=822).contains(&i) { 4 }
        else if (823..=922).contains(&i) { 5 }
        else if (923..=1023).contains(&i) { 6 }
        else if (1024..=1121).contains(&i) { 7 }
        else if (1122..=1221).contains(&i) { 8 }
        else if i >= 1222 || i <= 119 { 9 }
        else if (120..=218).contains(&i) { 10 }
        else if (219..=320).contains(&i) { 11 }
        else { return ("未知星座", "未知诞生石"); };
    (CONSTELLATIONS[j], BIRTH_STONES[j])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lunar_known_dates() {
        // 2026-02-17 丙午年正月初一（春节）
        let d = NaiveDate::from_ymd_opt(2026, 2, 17).unwrap();
        let c = LunarDate::from_solar(d);
        assert_eq!((c.year, c.month, c.day, c.is_leap), (2026, 1, 1, false));
        assert_eq!(c.lunar_day_text(), "初一");
        assert_eq!(c.lunar_month_text(), "正");
        assert_eq!(c.china_year(), "丙午年");
        assert_eq!(c.animal(), "马");
    }

    #[test]
    fn solar_terms_2026() {
        let d = NaiveDate::from_ymd_opt(2026, 2, 4).unwrap();
        assert_eq!(LunarDate::from_solar(d).term_name(d), "立春");
    }

    #[test]
    fn base_date_is_lunar_new_year_1900() {
        let d = NaiveDate::from_ymd_opt(1900, 1, 31).unwrap();
        let c = LunarDate::from_solar(d);
        assert_eq!((c.year, c.month, c.day), (1900, 1, 1));
    }
}
