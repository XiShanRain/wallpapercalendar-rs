//! UTF-8 JSON 持久化（对应 C# 的 .cfg / .Pro / .Prs / .fg）。
//! 不兼容 .NET BinaryFormatter；图片以相对路径保存在 assets/ 目录。

use crate::model::{
    Festivals, Program, Programs, ProgramsGroup, default_system_festivals,
};
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// 与 ComVar.cs 中的路径约定一致
#[derive(Debug, Clone)]
pub struct Paths {
    /// `<exe目录>/<exe名>.cfg`
    pub config_path: PathBuf,
    /// `<exe目录>/MonthCander.sdt`（旧版迁移清理）
    pub legacy_config_path: PathBuf,
    /// 图片资源目录 `<exe目录>/assets`
    pub assets_dir: PathBuf,
    /// `%USERPROFILE%\Documents\壁纸月历`
    pub wallpaper_dir: PathBuf,
    /// `%USERPROFILE%\Documents\壁纸月历\壁纸月历.theme`
    pub theme_file: PathBuf,
}

impl Paths {
    pub fn from_executable() -> Result<Self> {
        let exe = std::env::current_exe().context("无法取得可执行文件位置")?;
        let exe_dir = exe.parent().unwrap_or_else(|| Path::new("."));
        let stem = exe.file_stem().and_then(|s| s.to_str()).unwrap_or("wallpapercalendar-rs");
        let mut cfg = exe_dir.join(stem);
        cfg.set_extension("cfg");
        let documents = dirs::document_dir()
            .or_else(|| dirs::home_dir().map(|h| h.join("Documents")))
            .unwrap_or_else(|| exe_dir.to_path_buf());
        let wallpaper_dir = documents.join("壁纸月历");
        let theme_file = wallpaper_dir.join("壁纸月历.theme");
        Ok(Self {
            config_path: cfg,
            legacy_config_path: exe_dir.join("MonthCander.sdt"),
            assets_dir: exe_dir.join("assets"),
            wallpaper_dir,
            theme_file,
        })
    }

    pub fn clean_tmp_files(&self) {
        for prefix in ["MyWallPaperTmp_", "MyWallPaperNew_"] {
            if let Ok(entries) = fs::read_dir(&self.wallpaper_dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.starts_with(prefix) && name.ends_with(".bmp") {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }
    }

    pub fn clear_wallpaper_dir(&self) {
        if let Ok(entries) = fs::read_dir(&self.wallpaper_dir) {
            for entry in entries.flatten() {
                if entry.path().is_file() {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
}

/// 当前 Windows 用户名（与 Environment.UserName 等价）
pub fn current_user() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "DefaultUser".into())
}

/// 读取配置：优先 `<exe>.cfg`，不存在则尝试 `MonthCander.sdt`（仅 JSON 内容可用），
/// 都不存在则创建含「法定假日」的默认配置。
pub fn load_config(paths: &Paths) -> Result<ProgramsGroup> {
    let mut group = if paths.config_path.is_file() {
        read_json::<ProgramsGroup>(&paths.config_path)
            .with_context(|| format!("主配置读取失败: {}", paths.config_path.display()))?
    } else if paths.legacy_config_path.is_file() {
        match read_json::<ProgramsGroup>(&paths.legacy_config_path) {
            Ok(g) => g,
            Err(_) => {
                // 旧版 BinaryFormatter 内容不可读：按已确认决策从零建立，保留旧文件待退出时删除
                ProgramsGroup::default()
            }
        }
    } else {
        ProgramsGroup::default()
    };

    if group.sys_fextivals.is_empty() {
        group.sys_fextivals = default_system_festivals();
    }
    let user = current_user();
    // 旧配置迁移：把各显示器当前使用的图片补进方案壁纸库
    let primary_device = crate::system::monitors::primary_device_name();
    for programs in group.users.values_mut() {
        for program in &mut programs.programs {
            program.wallpaper.normalize_primary_device(&primary_device);
            program.wallpaper.ensure_library();
        }
    }
    group.get_cur_user_programs(&user);
    group.sync_sys_festivals(&user);
    // 对应 App.OnStartup：删除标记自动删除且已过期的用户节日
    group.get_cur_user_programs(&user).clean_expired_festivals(chrono::Local::now().date_naive());
    Ok(group)
}

pub fn save_config(paths: &Paths, group: &ProgramsGroup) -> Result<()> {
    write_json(&paths.config_path, group)?;
    // 对应 App.OnExit 步骤 1
    if paths.legacy_config_path.exists() {
        let _ = fs::remove_file(&paths.legacy_config_path);
    }
    Ok(())
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(value)?;
    fs::write(path, bytes)?;
    Ok(())
}

/// 把外部图片复制到 assets 目录并返回相对路径（如 `assets/<uuid>.png`）
pub fn store_image(paths: &Paths, src: &Path) -> Result<String> {
    if !src.is_file() {
        bail!("图片文件不存在: {}", src.display());
    }
    fs::create_dir_all(&paths.assets_dir)?;
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_else(|| "png".into());
    let file_name = format!("{}.{}", Uuid::new_v4(), ext);
    let dest = paths.assets_dir.join(&file_name);
    fs::copy(src, &dest)?;
    Ok(format!("assets/{file_name}"))
}

/// 解析配置中保存的图片路径；相对路径相对配置文件所在目录
#[allow(dead_code)]
pub fn resolve_image(paths: &Paths, rel: &str) -> PathBuf {
    let root = paths.config_path.parent().unwrap_or_else(|| Path::new("."));
    resolve_image_from(root, rel)
}

/// 以给定根目录解析相对图片路径
pub fn resolve_image_from(root: &Path, rel: &str) -> PathBuf {
    let p = Path::new(rel);
    if p.is_absolute() { p.to_path_buf() } else { root.join(p) }
}

pub fn export_program(path: &Path, program: &Program) -> Result<()> {
    write_json(path, program)
}

pub fn import_program(path: &Path) -> Result<Program> {
    let mut program = read_json::<Program>(path)?;
    program.new_id(); // 导入必须重新分配 GUID
    program
        .wallpaper
        .normalize_primary_device(&crate::system::monitors::primary_device_name());
    program.wallpaper.ensure_library();
    Ok(program)
}

pub fn export_programs(path: &Path, programs: &Programs) -> Result<()> {
    write_json(path, programs)
}

pub fn import_programs(path: &Path) -> Result<Vec<Program>> {
    let data = read_json::<Programs>(path)?;
    let mut list = data.programs;
    let primary_device = crate::system::monitors::primary_device_name();
    for p in &mut list {
        p.new_id();
        p.wallpaper.normalize_primary_device(&primary_device);
        p.wallpaper.ensure_library();
    }
    Ok(list)
}

pub fn export_festivals_group(path: &Path, name: &str, festivals: &Festivals) -> Result<()> {
    #[derive(serde::Serialize)]
    struct Wrapper<'a> {
        group_name: &'a str,
        festivals: &'a Festivals,
    }
    write_json(path, &Wrapper { group_name: name, festivals })
}

pub fn import_festivals_group(path: &Path) -> Result<(String, Festivals)> {
    #[derive(serde::Deserialize)]
    struct Wrapper {
        group_name: String,
        festivals: Festivals,
    }
    let w = read_json::<Wrapper>(path)?;
    Ok((w.group_name, w.festivals))
}
