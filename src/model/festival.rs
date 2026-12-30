use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Festival {
    pub name: String,
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub auto_delete_when_expired: bool,
    pub countdown: bool,
    pub countdown_max_days: i32,
}

impl Default for Festival {
    fn default() -> Self {
        let today = chrono::Local::now().date_naive();
        Self {
            name: "新节日".into(),
            year: today.year(),
            month: today.month(),
            day: today.day(),
            auto_delete_when_expired: false,
            countdown: false,
            countdown_max_days: 10,
        }
    }
}

impl Festival {
    /// 0 表示该字段为「每」
    pub fn on_time(&self, date: NaiveDate) -> bool {
        (self.year <= 0 || self.year == date.year())
            && (self.month == 0 || self.month == date.month())
            && (self.day == 0 || self.day == date.day())
    }

    pub fn details(&self) -> String {
        let y = if self.year > 0 { format!("{}年", self.year) } else { "每年".into() };
        let m = if self.month > 0 { format!("{}月", self.month) } else { "每月".into() };
        let d = if self.day > 0 { format!("{}日", self.day) } else { "每日".into() };
        format!("{y}{m}{d}")
    }

    pub fn is_expired(&self, date: NaiveDate) -> bool {
        if self.year <= 0 {
            return false;
        }
        if self.year != date.year() {
            return self.year < date.year();
        }
        let max_month = if self.month > 0 { self.month } else { 12 };
        if max_month != date.month() {
            return max_month < date.month();
        }
        if self.day > 0 {
            self.day < date.day()
        } else {
            let max_day = days_in_month(self.year, max_month);
            NaiveDate::from_ymd_opt(self.year, max_month, max_day).unwrap() < date
        }
    }

    /// 查找参照日期之后最近的一次纪念日发生日期。
    /// 注：C# 原版 `GetRecentDate` 内层循环误写为 `y++`，此处修正为 `m += 1` 并保留语义。
    pub fn recent_date(&self, date: NaiveDate) -> Option<NaiveDate> {
        if self.day == 0 {
            return None;
        }
        let (min_year, max_year) = if self.year > 0 {
            (self.year, self.year)
        } else {
            (date.year(), date.year() + 1)
        };
        let (min_month, max_month) = if self.month > 0 {
            (self.month, self.month)
        } else {
            (1, 12)
        };
        for y in min_year..=max_year {
            for m in min_month..=max_month {
                if let Some(d) = NaiveDate::from_ymd_opt(y, m, self.day) {
                    if d > date {
                        return Some(d);
                    }
                }
            }
        }
        None
    }

    pub fn countdown_days(&self, date: NaiveDate) -> i32 {
        if !self.countdown {
            return -1;
        }
        match self.recent_date(date) {
            Some(recent) => {
                let days = (recent - date).num_days() as i32;
                if days <= self.countdown_max_days { days } else { -1 }
            }
            None => -1,
        }
    }
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if NaiveDate::from_ymd_opt(year, 2, 29).is_some() { 29 } else { 28 },
        _ => 0,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Festivals {
    pub enabled: bool,
    pub items: Vec<Festival>,
}

impl Festivals {
    pub fn festivals_str(&self, date: NaiveDate, show_countdown: bool, sep: &str) -> String {
        let mut out = String::new();
        for f in &self.items {
            if f.on_time(date) {
                out.push_str(&f.name);
                out.push_str(sep);
            } else if show_countdown {
                let days = f.countdown_days(date);
                if days > 0 {
                    out.push_str(&format!("距[{}]还有{}天{}", f.name, days, sep));
                }
            }
        }
        if !sep.is_empty() && out.ends_with(sep) {
            out.truncate(out.len() - sep.len());
        }
        out
    }
}

pub type FestivalsGroup = BTreeMap<String, Festivals>;

pub fn collect_festivals(
    user_festivals: &FestivalsGroup,
    sys_festivals: &FestivalsGroup,
    enabled_sys_names: &[String],
    date: NaiveDate,
) -> Festivals {
    let mut ret = Festivals { enabled: true, items: Vec::new() };
    for group in user_festivals.values() {
        if !group.enabled { continue; }
        for f in &group.items {
            if f.on_time(date) || f.countdown_days(date) > -1 {
                ret.items.push(f.clone());
            }
        }
    }
    for (name, group) in sys_festivals {
        if group.enabled && enabled_sys_names.iter().any(|n| n == name) {
            for f in &group.items {
                if f.on_time(date) {
                    ret.items.push(f.clone());
                }
            }
        }
    }
    ret
}

pub fn default_system_festivals() -> FestivalsGroup {
    let mut group = FestivalsGroup::new();
    let fs = Festivals {
        enabled: true,
        items: vec![
            Festival { name: "元旦节".into(), year: 0, month: 1, day: 1, ..Default::default() },
            Festival { name: "劳动节".into(), year: 0, month: 5, day: 1, ..Default::default() },
            Festival { name: "国庆节".into(), year: 0, month: 10, day: 1, ..Default::default() },
        ],
    };
    group.insert("法定假日".into(), fs);
    group
}
