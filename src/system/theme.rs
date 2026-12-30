//! Win7 主题幻灯片支持（对应 `Programs.BuildAll` / `UseTheme`）

use crate::model::{ProgramsGroup, Programs, collect_festivals};
use crate::render::compose_for_screen;
use crate::storage::Paths;
use crate::system::monitors::Monitor;
use anyhow::Result;
use chrono::NaiveDate;
use std::fs;
use std::path::Path;

const THEME_TEMPLATE: &str = r"; Copyright (c) Microsoft Corp.

[Theme]
; Windows 7 - IDS_THEME_DISPLAYNAME_BASIC
DisplayName=壁纸月历

[Control Panel\Desktop]
Wallpaper=%USERPROFILE%\Documents\MyWallPaperNew.bmp
TileWallpaper=0
WallpaperStyle=10
Pattern=

[VisualStyles]
Path=%SystemRoot%\resources\themes\Aero\Aero.msstyles
Composition=1
ColorStyle=NormalColor
Size=NormalSize
ColorizationColor=0X1AFAFAFA
Transparency=1
VisualStyleVersion=10

[MasterThemeSelector]
MTSM=DABJDKT
";

/// 清空壁纸目录并为所有 Selected=true 的方案生成 `<Program.ID>.bmp`
pub fn build_all(
    group: &ProgramsGroup,
    user: &str,
    paths: &Paths,
    monitors: &[Monitor],
    date: NaiveDate,
) -> Result<usize> {
    let _ = fs::create_dir_all(&paths.wallpaper_dir);
    paths.clear_wallpaper_dir();
    let programs = group.cur_user_programs(user).cloned().unwrap_or_default();
    let primary = monitors.iter().find(|m| m.primary).unwrap_or(&monitors[0]);
    let festivals = collect_festivals(
        &programs.user_festivals,
        &group.sys_fextivals,
        &programs.enabled_sys_fextivals,
        date,
    );
    let mut count = 0;
    for program in &programs.programs {
        if !program.selected { continue; }
        let img = compose_for_screen(
            program, date, date, &festivals, primary.size(), &primary.device_name, true,
            &paths.config_path.parent().unwrap_or_else(|| Path::new(".")),
        );
        img.save(paths.wallpaper_dir.join(format!("{}.bmp", program.id)))?;
        count += 1;
    }
    Ok(count)
}

/// 生成 Win7 主题文件并打开；返回主题文件路径
pub fn use_theme(
    group: &ProgramsGroup,
    user: &str,
    paths: &Paths,
    monitors: &[Monitor],
    date: NaiveDate,
) -> Result<std::path::PathBuf> {
    build_all(group, user, paths, monitors, date)?;
    fs::create_dir_all(&paths.wallpaper_dir)?;

    let base = match crate::system::registry::read_current_theme() {
        Some(p) if Path::new(&p).is_file() => strip_sections(&read_utf16_or_utf8(Path::new(&p))?),
        _ => THEME_TEMPLATE.to_string(),
    };
    // 若模板来自回退模板，把默认壁纸指向已生成的一张月历图，避免引用不存在的路径
    let first_bmp = fs::read_dir(&paths.wallpaper_dir)
        .ok()
        .and_then(|entries| {
            entries.flatten()
                .map(|e| e.path())
                .find(|p| p.extension().and_then(|s| s.to_str()) == Some("bmp"))
        })
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = if base.contains("%USERPROFILE%\\Documents\\MyWallPaperNew.bmp") && !first_bmp.is_empty() {
        base.replace("%USERPROFILE%\\Documents\\MyWallPaperNew.bmp", &first_bmp)
    } else {
        base
    };
    let theme_content = format!(
        "{base}\r\n[Slideshow]\r\nInterval=600000\r\nShuffle=1\r\nImagesRootPath={}\r\n\r\n[Theme]\r\nDisplayName=壁纸月历\r\n",
        paths.wallpaper_dir.display()
    );
    // .theme 要求 UTF-16LE 且带 BOM（等价 C# Encoding.Unicode 写文件）
    let mut utf16: Vec<u8> = vec![0xFF, 0xFE];
    utf16.extend(theme_content.encode_utf16().flat_map(|u| u.to_le_bytes()));
    fs::write(&paths.theme_file, utf16)?;

    if let Some(local) = dirs::data_local_dir() {
        let themes_dir = local.join(r"Microsoft\Windows\Themes");
        if let Ok(entries) = fs::read_dir(&themes_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with("壁纸月历") {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
    // .theme 不是可执行文件，必须走 Shell 关联打开，否则报 os error 193
    crate::system::shell_open(&paths.theme_file.to_string_lossy())?;
    Ok(paths.theme_file.clone())
}

fn strip_sections(content: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for line in content.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            skip = t.eq_ignore_ascii_case("[Slideshow]") || t.eq_ignore_ascii_case("[Theme]");
        }
        if !skip { out.push_str(line); out.push_str("\r\n"); }
    }
    out
}

fn read_utf16_or_utf8(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let words: Vec<u16> = bytes[2..].chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Ok(String::from_utf16_lossy(&words))
    } else {
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// 清除运行痕迹（关闭自启/计划任务、删除生成壁纸、清空 LastProgramID）
pub fn clear_traces(paths: &Paths, programs: &mut Programs) {
    let _ = crate::system::registry::set_autorun("", false);
    let _ = crate::system::scheduler::delete_task();
    paths.clean_tmp_files();
    paths.clear_wallpaper_dir();
    programs.preferences.auto_run = false;
    programs.preferences.auto_refresh = false;
    programs.last_program_id.clear();
    programs.is_use_theme = false;
}
