use super::calendar::{CalendarConfig, ClassicCalendar, HorizontalCalendar, VerticalCalendar, WeekCalendar};
use super::element::{ElementBase, FestivalPhrase, MoodPhrase, Point, Shadow, Size, Wallpaper};
use super::enums::{
    EnumRunMode, EnumSwitchingFrequency, EnumSwitchingMode, EnumViewMode,
};
use super::festival::{Festivals, FestivalsGroup, collect_festivals, default_system_festivals};
use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgramInfo {
    pub name: String,
    pub description: String,
    pub author: String,
    /// C# DateTime 序列化等效为 ISO8601；此处用字符串避免 chrono serde feature 依赖
    pub create_time: String,
}

impl Default for ProgramInfo {
    fn default() -> Self {
        Self {
            name: "新方案".into(),
            description: String::new(),
            author: "ZmrSoft".into(),
            create_time: chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f").to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub id: String,
    pub name: String,
    pub program_info: ProgramInfo,
    pub wallpaper: Wallpaper,
    pub calendar: CalendarConfig,
    pub mood_phrase: MoodPhrase,
    pub festival_phrase: FestivalPhrase,
    pub other_program_element: Vec<String>,
    pub shadow: Shadow,
    pub selected: bool,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: String::new(),
            program_info: ProgramInfo::default(),
            wallpaper: Wallpaper::default(),
            calendar: CalendarConfig::Classic(ClassicCalendar::default()),
            mood_phrase: MoodPhrase::default(),
            festival_phrase: FestivalPhrase::default(),
            other_program_element: Vec::new(),
            shadow: Shadow::default(),
            selected: false,
        }
    }
}

impl Program {
    pub fn new_id(&mut self) {
        self.id = Uuid::new_v4().to_string();
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preferences {
    pub auto_run: bool,
    pub auto_refresh: bool,
    pub switching_mode: EnumSwitchingMode,
    pub switching_frequency: EnumSwitchingFrequency,
    pub auto_update: bool,
    pub alpha_on_mouse_leave: bool,
    pub alpha_of_mouse_leave: f64,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            auto_run: true,
            auto_refresh: true,
            switching_mode: EnumSwitchingMode::Order,
            switching_frequency: EnumSwitchingFrequency::None,
            auto_update: true,
            alpha_on_mouse_leave: true,
            alpha_of_mouse_leave: 0.5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Programs {
    pub programs: Vec<Program>,
    pub user_festivals: FestivalsGroup,
    pub enabled_sys_fextivals: Vec<String>,
    pub last_program_id: String,
    pub last_apply_date: String,
    pub preferences: Preferences,
    pub run_mode: EnumRunMode,
    pub view_mode: EnumViewMode,
    pub form_location: Point,
    pub form_size: Size,
    pub is_use_theme: bool,
}

impl Default for Programs {
    fn default() -> Self {
        Self {
            programs: Vec::new(),
            user_festivals: FestivalsGroup::new(),
            enabled_sys_fextivals: Vec::new(),
            last_program_id: String::new(),
            last_apply_date: String::new(),
            preferences: Preferences::default(),
            run_mode: EnumRunMode::Full,
            view_mode: EnumViewMode::List,
            form_location: Point { x: 60, y: 60 },
            form_size: Size { width: 250, height: 600 },
            is_use_theme: false,
        }
    }
}

impl Programs {
    pub fn form_size(&self) -> Size {
        if self.form_size.width == 0 || self.form_size.height == 0 {
            Size { width: 250, height: 600 }
        } else {
            self.form_size
        }
    }

    pub fn cur_program(&self) -> Option<&Program> {
        if self.programs.is_empty() { return None; }
        self.programs.iter().find(|p| p.id == self.last_program_id)
            .or_else(|| self.programs.first())
    }

    pub fn index_of_cur(&self) -> Option<usize> {
        self.programs.iter().position(|p| p.id == self.last_program_id)
    }

    pub fn next_program(&self) -> Option<&Program> {
        if self.programs.is_empty() { return None; }
        if self.programs.len() == 1 { return self.programs.first(); }
        let cur = self.index_of_cur();
        let next = match self.preferences.switching_mode {
            EnumSwitchingMode::Order => match cur {
                Some(i) => (i + 1) % self.programs.len(),
                None => 0,
            },
            EnumSwitchingMode::Random => {
                let idx;
                // 随机选择一个与当前不同的索引
                use std::time::{SystemTime, UNIX_EPOCH};
                let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().subsec_nanos() as u64;
                let mut state = seed ^ 0x9E3779B97F4A7C15;
                let n = self.programs.len();
                loop {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let cand = ((state >> 33) as usize) % n;
                    if Some(cand) != cur { idx = cand; break; }
                }
                idx
            }
        };
        self.programs.get(next)
    }

    pub fn last_apply_date(&self) -> Option<NaiveDate> {
        NaiveDateTime::parse_from_str(&self.last_apply_date, "%Y-%m-%dT%H:%M:%S%.3f")
            .or_else(|_| NaiveDate::parse_from_str(&self.last_apply_date, "%Y-%m-%d").map(|d| d.and_hms_opt(0, 0, 0).unwrap()))
            .ok()
            .map(|dt| dt.date())
    }

    pub fn set_last_apply_now(&mut self) {
        self.last_apply_date = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f").to_string();
    }

    pub fn get_festivals(&self, sys_festivals: &FestivalsGroup, date: NaiveDate) -> Festivals {
        collect_festivals(&self.user_festivals, sys_festivals, &self.enabled_sys_fextivals, date)
    }

    /// 启动时清理过期且标记了自动删除的用户节日，返回删除条数
    pub fn clean_expired_festivals(&mut self, today: NaiveDate) -> usize {
        let mut removed = 0;
        for group in self.user_festivals.values_mut() {
            let before = group.items.len();
            group.items.retain(|f| !(f.auto_delete_when_expired && f.is_expired(today)));
            removed += before - group.items.len();
        }
        removed
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgramsGroup {
    pub version: u32,
    pub users: BTreeMap<String, Programs>,
    pub sys_fextivals: FestivalsGroup,
}

impl Default for ProgramsGroup {
    fn default() -> Self {
        Self {
            version: 1,
            users: BTreeMap::new(),
            sys_fextivals: default_system_festivals(),
        }
    }
}

impl ProgramsGroup {
    pub fn get_cur_user_programs(&mut self, user: &str) -> &mut Programs {
        self.users.entry(user.to_string()).or_default()
    }

    pub fn cur_user_programs(&self, user: &str) -> Option<&Programs> {
        self.users.get(user)
    }

    pub fn get_festivals(&self, user: &str, date: NaiveDate) -> Festivals {
        match self.users.get(user) {
            Some(p) => p.get_festivals(&self.sys_fextivals, date),
            None => Festivals { enabled: true, items: Vec::new() },
        }
    }

    /// 依据 EnabledSysFextivals 同步系统节日组 Enabled 状态（对应 App.OnStartup 步骤 3）。
    /// 注：C# 原版 EnabledSysFextivals 从不回填，导致重启后法定假日总被关闭；此处首次为空时以
    /// SysFextivals 已持久化的 Enabled 状态回填，之后严格按用户启用列表生效。
    pub fn sync_sys_festivals(&mut self, user: &str) {
        let enabled: Vec<String> = match self.users.get_mut(user) {
            Some(p) => {
                if p.enabled_sys_fextivals.is_empty() {
                    for (name, g) in &self.sys_fextivals {
                        if g.enabled {
                            p.enabled_sys_fextivals.push(name.clone());
                        }
                    }
                }
                p.enabled_sys_fextivals.clone()
            }
            None => self.sys_fextivals.iter().filter(|(_, g)| g.enabled).map(|(n, _)| n.clone()).collect(),
        };
        for (name, group) in self.sys_fextivals.iter_mut() {
            group.enabled = enabled.iter().any(|n| n == name);
        }
    }
}

/// 生成 ComFun.GetSystemPrograms 中的 4 个系统模板
pub fn system_template_programs(user: &str) -> Vec<Program> {
    let mut ret = Vec::new();
    let info = |name: &str| ProgramInfo {
        name: name.into(),
        author: user.into(),
        create_time: chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f").to_string(),
        ..Default::default()
    };

    let mood = |x: i32, y: i32, w: i32, h: i32| MoodPhrase {
        base: ElementBase {
            visible: false,
            location: Point { x, y },
            size: Size { width: w, height: h },
            ..Default::default()
        },
        text: "在此输入你的心情……".into(),
        ..Default::default()
    };
    let fest = |x: i32, y: i32, w: i32, h: i32| FestivalPhrase {
        base: ElementBase {
            visible: false,
            location: Point { x, y },
            size: Size { width: w, height: h },
            ..Default::default()
        },
        ..Default::default()
    };

    // 经典月历
    let mut p = Program {
        program_info: info("经典月历"),
        mood_phrase: mood(300, 100, 300, 50),
        festival_phrase: fest(300, 200, 300, 50),
        calendar: CalendarConfig::Classic(ClassicCalendar::default()),
        shadow: Shadow { enabled: true, ..Default::default() },
        ..Default::default()
    };
    p.calendar.base_mut().location = Point { x: 300, y: 300 };
    p.calendar.base_mut().size = Size { width: 400, height: 300 };
    if let CalendarConfig::Classic(c) = &mut p.calendar {
        c.cn_year_style = super::color::FontStyle::yahei(16.0, super::color::Rgba::WHITE);
    }
    p.name = p.program_info.name.clone();
    ret.push(p);

    // 横向月历
    let mut p = Program {
        program_info: info("横向月历"),
        mood_phrase: mood(300, 100, 100, 50),
        festival_phrase: fest(300, 200, 100, 50),
        calendar: CalendarConfig::Horizontal(HorizontalCalendar::default()),
        shadow: Shadow { enabled: true, ..Default::default() },
        ..Default::default()
    };
    p.calendar.base_mut().location = Point { x: 300, y: 300 };
    p.calendar.base_mut().size = Size { width: 1000, height: 60 };
    if let CalendarConfig::Horizontal(c) = &mut p.calendar {
        c.cn_year_style = super::color::FontStyle::yahei(16.0, super::color::Rgba::WHITE);
    }
    p.name = p.program_info.name.clone();
    ret.push(p);

    // 周历
    let mut p = Program {
        program_info: info("周历"),
        mood_phrase: mood(300, 100, 300, 50),
        festival_phrase: fest(300, 200, 300, 50),
        calendar: CalendarConfig::Week(WeekCalendar::default()),
        shadow: Shadow { enabled: true, ..Default::default() },
        ..Default::default()
    };
    p.calendar.base_mut().location = Point { x: 300, y: 300 };
    p.calendar.base_mut().size = Size { width: 400, height: 120 };
    if let CalendarConfig::Week(c) = &mut p.calendar {
        c.cn_year_style = super::color::FontStyle::yahei(16.0, super::color::Rgba::WHITE);
    }
    p.name = p.program_info.name.clone();
    ret.push(p);

    // 纵向月历
    let mut p = Program {
        program_info: info("纵向月历"),
        mood_phrase: mood(300, 50, 300, 50),
        festival_phrase: fest(300, 100, 300, 50),
        calendar: CalendarConfig::Vertical(VerticalCalendar::default()),
        shadow: Shadow { enabled: true, ..Default::default() },
        ..Default::default()
    };
    p.calendar.base_mut().location = Point { x: 300, y: 150 };
    p.calendar.base_mut().size = Size { width: 400, height: 800 };
    if let CalendarConfig::Vertical(c) = &mut p.calendar {
        c.cn_year_style = super::color::FontStyle::yahei(16.0, super::color::Rgba::WHITE);
    }
    p.name = p.program_info.name.clone();
    ret.push(p);

    ret
}
