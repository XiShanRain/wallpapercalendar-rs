#![allow(dead_code)]

pub mod calendar;

pub mod color;

pub mod element;

pub mod enums;

pub mod festival;

pub mod holiday;

pub mod program;

pub use calendar::{
    CalendarConfig, ClassicCalendar, HorizontalCalendar, VerticalCalendar, WeekCalendar,
};
pub use color::{FontStyle, Rgba};
pub use element::{ElementBase, FestivalPhrase, MoodPhrase, Shadow, Wallpaper, WallpaperSetting};
#[allow(unused_imports)]
pub use element::WallpaperItem;
pub use enums::{
    CnSpace, EnumDisplayArea, EnumSwitchingFrequency, EnumSwitchingMode,
    EnumTodayStyle, EnumWallpaperAlignment, EnumWallpaperAlignmentGeometric,
    EnumWallpaperStyle, EnumWeekOrder, EnumWeekStyle,
};
#[allow(unused_imports)]
pub use festival::{
    Festival, Festivals, FestivalsGroup, collect_festivals, days_in_month,
    default_system_festivals,
};
pub use holiday::{is_holiday, is_workday};
pub use program::{
    Program, ProgramInfo, Programs, ProgramsGroup, system_template_programs,
};
