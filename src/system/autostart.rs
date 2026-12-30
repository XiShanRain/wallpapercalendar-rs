//! `-a` 自动运行分支：`Programs.AutoUseProgram` 与 `Program.Apply` 的 Rust 实现

use crate::model::{EnumSwitchingFrequency, Program, ProgramsGroup};
use crate::render::compose_for_screen;
use crate::storage::{Paths, current_user, save_config};
use crate::system::monitors::{enumerate_monitors, match_desktop_wallpaper_ids};
use crate::system::wallpaper_win::{com_desktop_wallpaper, monitor_rects, set_wallpaper};
use anyhow::Result;
use chrono::{Datelike, Local, NaiveDate};
use std::path::Path;

/// 为一个方案生成所有显示器的 `MyWallPaperNew_<i>.bmp` 并设为桌面壁纸
pub fn apply_program(
    program: &Program,
    group: &ProgramsGroup,
    user: &str,
    paths: &Paths,
    date: NaiveDate,
) -> Result<()> {
    let monitors = enumerate_monitors();
    let dw = com_desktop_wallpaper();
    let rects = dw.as_ref().map(monitor_rects).unwrap_or_default();
    let programs = group.cur_user_programs(user);
    let festivals = match programs {
        Some(p) => p.get_festivals(&group.sys_fextivals, date),
        None => crate::model::collect_festivals(
            &Default::default(), &group.sys_fextivals, &[], date,
        ),
    };
    let asset_root = paths.config_path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(&paths.wallpaper_dir)?;
    crate::system::backup::backup_original_wallpapers(paths);

    let old: Vec<_> = std::fs::read_dir(&paths.wallpaper_dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str())
                .map(|n| n.starts_with("MyWallPaperNew_") && n.ends_with(".bmp"))
                .unwrap_or(false)
        })
        .collect();
    for p in old { let _ = std::fs::remove_file(p); }

    // 给每台显示器分配唯一 ID：每台屏幕只设为它自己合成的那张图
    let monitor_ids = match_desktop_wallpaper_ids(&monitors, &rects);
    for (i, monitor) in monitors.iter().enumerate() {
        let img = compose_for_screen(
            program, date, date, &festivals, monitor.size(), &monitor.device_name, monitor.primary,
            asset_root,
        );
        let path = paths.wallpaper_dir.join(format!("MyWallPaperNew_{i}.bmp"));
        img.save(&path)?;
        let monitor_id = monitor_ids.get(i).map(|s| s.as_str()).unwrap_or("");
        set_wallpaper(
            &path.to_string_lossy(),
            if monitor_id.is_empty() { None } else { Some(monitor_id) },
        )?;
    }
    Ok(())
}

/// 对应 `Programs.AutoUseProgram()`；返回是否实际应用了方案
pub fn auto_use_program(group: &mut ProgramsGroup, paths: &Paths) -> Result<bool> {
    let user = current_user();
    let today = Local::now().date_naive();
    let (last_apply, is_use_theme, freq) = {
        let p = group.get_cur_user_programs(&user);
        (
            p.last_apply_date(),
            p.is_use_theme,
            p.preferences.switching_frequency,
        )
    };

    if is_use_theme {
        let _ = crate::system::theme::build_all(group, &user, paths, &enumerate_monitors(), today);
        return Ok(false);
    }

    let same_day = last_apply == Some(today);
    let should_apply = match freq {
        EnumSwitchingFrequency::None => !same_day,
        EnumSwitchingFrequency::EveryDay => !same_day,
        EnumSwitchingFrequency::EveryWeek => match last_apply {
            Some(d) => !same_day && d.weekday() == today.weekday(),
            None => true, // 从未自动应用过时先应用一次作为基准日期
        },
        EnumSwitchingFrequency::EveryMonth => match last_apply {
            Some(d) => !same_day && d.day() == today.day(),
            None => true,
        },
        EnumSwitchingFrequency::EveryBoot => true,
    };
    if !should_apply {
        return Ok(false);
    }

    let use_next = matches!(
        freq,
        EnumSwitchingFrequency::EveryDay
            | EnumSwitchingFrequency::EveryWeek
            | EnumSwitchingFrequency::EveryMonth
    );

    // 先克隆目标方案，避免借用冲突
    let target = {
        let p = group.get_cur_user_programs(&user);
        if use_next { p.next_program().cloned() } else { p.cur_program().cloned() }
    };
    let Some(program) = target else { return Ok(false) };

    apply_program(&program, group, &user, paths, today)?;
    {
        let p = group.get_cur_user_programs(&user);
        p.last_program_id = program.id.clone();
        p.set_last_apply_now();
        p.is_use_theme = false;
    }
    save_config(paths, group)?;
    Ok(true)
}
