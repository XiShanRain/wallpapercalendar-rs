//! 原始桌面壁纸备份与还原（带元数据与文件快照）。
//!
//! - 首次应用月历壁纸前调用 `backup_original_wallpapers`，把各显示器当前壁纸文件复制到
//!   `<exe目录>/<exe名>.wallpaper_backup_files/`，并把备份时间、显示器名称、分辨率、原始路径
//!   记录到 `<exe目录>/<exe名>.wallpaper_backup.json`。
//! - 兼容旧版纯 `Vec<(设备ID, 路径)>` 备份文件：可读取并展示，但无快照/时间信息。
//! - UI 先通过 `load_backup` 展示缩略图与信息，用户确认后再调用 `restore_original_wallpaper`。

use crate::storage::Paths;
use crate::system::monitors::{Monitor, enumerate_monitors};
use crate::system::wallpaper_win::{
    com_desktop_wallpaper, get_wallpapers, monitor_rects, set_wallpaper,
};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupEntry {
    /// 显示器设备 ID（当前格式为 IDesktopWallpaper 的显示器 ID；空串表示默认/主显示器）
    pub device: String,
    /// 便于阅读的显示器描述，例如「显示器 1（主显示器，1920×1080）」
    #[serde(default)]
    pub monitor: String,
    /// 备份时该壁纸的原始路径
    #[serde(default)]
    pub source_path: String,
    /// 备份目录中的快照文件名（新格式）；旧格式为 None
    #[serde(default)]
    pub stored_file: Option<String>,
    #[serde(default)]
    pub width: i32,
    #[serde(default)]
    pub height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WallpaperBackup {
    #[serde(default = "default_version")]
    pub version: u32,
    /// 备份时间（本地时间字符串）
    #[serde(default)]
    pub created_at: String,
    pub entries: Vec<BackupEntry>,
}

fn default_version() -> u32 {
    1
}

pub fn backup_path(paths: &Paths) -> PathBuf {
    let mut p = paths.config_path.clone();
    p.set_extension("wallpaper_backup.json");
    p
}

pub fn backup_files_dir(paths: &Paths) -> PathBuf {
    let mut p = paths.config_path.clone();
    p.set_extension("wallpaper_backup_files");
    p
}

/// 读取备份元数据；无备份或内容损坏时返回 None。兼容旧版数组格式。
pub fn load_backup(paths: &Paths) -> Option<WallpaperBackup> {
    let file = backup_path(paths);
    let bytes = std::fs::read(&file).ok()?;
    if let Ok(b) = serde_json::from_slice::<WallpaperBackup>(&bytes) {
        return Some(b);
    }
    // 旧格式：Vec<(device, path)>
    let legacy: Vec<(String, String)> = serde_json::from_slice(&bytes).ok()?;
    if legacy.is_empty() {
        return None;
    }
    let monitors = enumerate_monitors();
    let entries = legacy
        .into_iter()
        .enumerate()
        .map(|(i, (device, path))| {
            let (width, height) = image_dimensions_from_path(Path::new(&path));
            BackupEntry {
                device,
                monitor: legacy_monitor_label(i, &monitors),
                source_path: path,
                stored_file: None,
                width,
                height,
            }
        })
        .collect();
    Some(WallpaperBackup {
        version: 1,
        created_at: String::new(),
        entries,
    })
}

/// 解析备份项实际可用的图片文件：优先备份快照，其次原始路径；不存在返回 None
pub fn resolve_entry_file(paths: &Paths, entry: &BackupEntry) -> Option<PathBuf> {
    if let Some(f) = entry.stored_file.as_ref().filter(|f| !f.is_empty()) {
        let p = backup_files_dir(paths).join(f);
        if p.is_file() {
            return Some(p);
        }
    }
    if !entry.source_path.is_empty() {
        let p = PathBuf::from(&entry.source_path);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// 首次应用月历壁纸前，把各显示器原始壁纸备份到文件（只备份一次）。
pub fn backup_original_wallpapers(paths: &Paths) {
    let file = backup_path(paths);
    if file.is_file() {
        return;
    }
    let dw = com_desktop_wallpaper();
    let rects = dw.as_ref().map(monitor_rects).unwrap_or_default();
    let monitors = enumerate_monitors();
    let files_dir = backup_files_dir(paths);
    let our_dir = paths.wallpaper_dir.to_string_lossy().into_owned();

    let mut entries = Vec::new();
    for (i, (device, path)) in get_wallpapers().into_iter().enumerate() {
        if path.is_empty() || path.contains("MyWallPaperNew_") || path.starts_with(&our_dir) {
            continue;
        }
        let src = Path::new(&path);
        if !src.is_file() {
            continue;
        }
        let label = monitor_label(&device, i, &rects, &monitors);
        let mut stored_file = None;
        let mut width = 0;
        let mut height = 0;

        if let Ok(bytes) = std::fs::read(src) {
            let ext = ext_from_bytes(&bytes, src);
            let fname = format!("{}.{}", uuid::Uuid::new_v4(), ext);
            if std::fs::create_dir_all(&files_dir).is_ok()
                && std::fs::write(files_dir.join(&fname), &bytes).is_ok()
            {
                stored_file = Some(fname.clone());
                let dest = files_dir.join(&fname);
                if let Ok(reader) = image::ImageReader::open(&dest) {
                    if let Ok(reader) = reader.with_guessed_format() {
                        if let Ok((w, h)) = reader.into_dimensions() {
                            width = w as i32;
                            height = h as i32;
                        }
                    }
                }
            }
        }

        entries.push(BackupEntry {
            device,
            monitor: label,
            source_path: path,
            stored_file,
            width,
            height,
        });
    }

    if entries.is_empty() {
        return;
    }
    let backup = WallpaperBackup {
        version: 2,
        created_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        entries,
    };
    if let Ok(json) = serde_json::to_vec_pretty(&backup) {
        let _ = std::fs::write(&file, json);
    }
}

/// 还原备份中的全部原始壁纸；返回 `Ok(None)` 表示没有备份，`Ok(Some(n))` 为成功还原数量
pub fn restore_original_wallpaper(paths: &Paths) -> Result<Option<usize>> {
    let Some(backup) = load_backup(paths) else {
        return Ok(None);
    };
    let mut restored = 0usize;
    for entry in &backup.entries {
        if let Some(file) = resolve_entry_file(paths, entry) {
            let monitor_id = if entry.device.is_empty() {
                String::new()
            } else {
                entry.device.clone()
            };
            if set_wallpaper(&file.to_string_lossy(), Some(monitor_id.as_str())).is_ok() {
                restored += 1;
            }
        }
    }
    Ok(Some(restored))
}

fn monitor_label(
    device: &str,
    index: usize,
    rects: &[(String, windows::Win32::Foundation::RECT)],
    monitors: &[Monitor],
) -> String {
    if let Some((_, rc)) = rects.iter().find(|(id, _)| id == device) {
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        if let Some((i, m)) = monitors.iter().enumerate().find(|(_, m)| {
            m.left == rc.left && m.top == rc.top && m.width == w && m.height == h
        }) {
            return format!(
                "显示器 {}（{}，{}×{}）",
                i + 1,
                if m.primary { "主显示器" } else { "副显示器" },
                m.width,
                m.height
            );
        }
        return format!("显示器 {}（{}×{}）", index + 1, w, h);
    }
    legacy_monitor_label(index, monitors)
}

fn legacy_monitor_label(index: usize, monitors: &[Monitor]) -> String {
    match monitors.get(index) {
        Some(m) => format!(
            "显示器 {}（{}，{}×{}）",
            index + 1,
            if m.primary { "主显示器" } else { "副显示器" },
            m.width,
            m.height
        ),
        None => format!("显示器 {}", index + 1),
    }
}

fn ext_from_bytes(bytes: &[u8], src: &Path) -> String {
    if let Ok(fmt) = image::guess_format(bytes) {
        if let Some(ext) = fmt.extensions_str().first() {
            if !ext.is_empty() {
                return (*ext).to_string();
            }
        }
    }
    src.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s.len() <= 5)
        .unwrap_or_else(|| "img".to_string())
}

fn image_dimensions_from_path(src: &Path) -> (i32, i32) {
    if let Ok(reader) = image::ImageReader::open(src) {
        if let Ok(reader) = reader.with_guessed_format() {
            if let Ok((w, h)) = reader.into_dimensions() {
                return (w as i32, h as i32);
            }
        }
    }
    (0, 0)
}
