//! 合成整个屏幕的最终壁纸：壁纸背景 + 月历 + 心情短语 + 节日短语

use crate::model::{
    CalendarConfig, Festivals, Program, Shadow, is_holiday, is_workday,
};
use crate::render::calendar_classic;
use crate::render::calendar_horizontal;
use crate::render::calendar_vertical;
use crate::render::calendar_week;
use crate::render::phrase::{build_festival_phrase, build_mood_phrase};
use crate::render::wallpaper::build_wallpaper_image;
use chrono::NaiveDate;
use image::{RgbaImage, imageops::overlay};
use std::path::Path;

pub fn render_calendar_element(
    config: &CalendarConfig,
    date: NaiveDate,
    today: NaiveDate,
    festivals: &Festivals,
    shadow: &Shadow,
) -> RgbaImage {
    match config {
        CalendarConfig::Classic(c) => calendar_classic::build_classic(c, date, shadow),
        CalendarConfig::Horizontal(c) => calendar_horizontal::build_horizontal(c, date, shadow),
        CalendarConfig::Week(c) => calendar_week::build_week(c, date, shadow),
        CalendarConfig::Vertical(c) => calendar_vertical::build_vertical(c, date, today, festivals, shadow),
    }
}

/// 判断某元素是否属于指定显示器：空 MonitorDeviceName 表示主显示器
fn belongs_to_monitor(device_name: &str, is_primary: bool, element_device: &str) -> bool {
    if element_device.is_empty() {
        is_primary
    } else {
        element_device == device_name
    }
}

/// 对应 `Program.Apply()` 中为单个显示器生成 `MyWallPaperNew_<i>.bmp` 的流程
pub fn compose_for_screen(
    program: &Program,
    date: NaiveDate,
    today: NaiveDate,
    festivals: &Festivals,
    screen_size: (i32, i32),
    device_name: &str,
    is_primary: bool,
    asset_root: &Path,
) -> RgbaImage {
    let mut canvas = build_wallpaper_image(
        &program.wallpaper,
        date,
        screen_size,
        device_name,
        asset_root,
    );

    let shadow = &program.shadow;
    if program.calendar.base().visible
        && belongs_to_monitor(device_name, is_primary, &program.calendar.base().monitor_device_name)
    {
        let img = render_calendar_element(&program.calendar, date, today, festivals, shadow);
        let loc = program.calendar.base().location;
        overlay(&mut canvas, &img, loc.x as i64, loc.y as i64);
    }

    if program.mood_phrase.base.visible
        && belongs_to_monitor(device_name, is_primary, &program.mood_phrase.base.monitor_device_name)
    {
        let img = build_mood_phrase(&program.mood_phrase, date, shadow);
        let loc = program.mood_phrase.base.location;
        overlay(&mut canvas, &img, loc.x as i64, loc.y as i64);
    }

    if program.festival_phrase.base.visible
        && belongs_to_monitor(device_name, is_primary, &program.festival_phrase.base.monitor_device_name)
    {
        let text = festivals.festivals_str(date, true, "\n");
        let img = build_festival_phrase(&program.festival_phrase, &text, shadow);
        let loc = program.festival_phrase.base.location;
        overlay(&mut canvas, &img, loc.x as i64, loc.y as i64);
    }
    canvas
}

/// 供 UI / 测试查询某日假期与调休状态
pub fn holiday_marks(date: NaiveDate) -> (bool, bool) {
    (is_holiday(date), is_workday(date))
}
