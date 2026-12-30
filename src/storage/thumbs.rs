//! 壁纸缩略图缓存：用于方案壁纸列表与还原壁纸预览面板。
//! 缓存键由「源文件绝对路径 + 大小 + 修改时间」组成，文件变化后自动失效。
//! 缓存目录为可执行文件目录下的 `thumb_cache/`，可随程序整体移动/删除。

use crate::storage::Paths;
use anyhow::Result;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

pub const THUMB_W: u32 = 192;
pub const THUMB_H: u32 = 108;

pub fn thumb_dir(paths: &Paths) -> PathBuf {
    paths
        .config_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("thumb_cache")
}

/// 计算缩略图缓存路径（不生成文件）
pub fn thumb_path_for(paths: &Paths, src: &Path) -> Option<PathBuf> {
    let meta = std::fs::metadata(src).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    src.to_string_lossy().hash(&mut hasher);
    meta.len().hash(&mut hasher);
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    modified.hash(&mut hasher);
    Some(thumb_dir(paths).join(format!("{:016x}.png", hasher.finish())))
}

/// 获取或生成缩略图缓存；源文件不存在或无法解码时返回 None
pub fn thumb_for(paths: &Paths, src: &Path) -> Option<PathBuf> {
    let out = thumb_path_for(paths, src)?;
    if out.is_file() {
        return Some(out);
    }
    generate_thumb(src, &out).ok()?;
    Some(out)
}

/// 将图片缩放为缩略图并写入 `out`（先写临时文件再改名，避免留下半张图）
pub fn generate_thumb(src: &Path, out: &Path) -> Result<()> {
    let reader = image::ImageReader::open(src)?.with_guessed_format()?;
    let img = reader.decode()?;
    let thumb = img.thumbnail(THUMB_W, THUMB_H);
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = out.with_extension("png.tmp");
    thumb.save_with_format(&tmp, image::ImageFormat::Png)?;
    std::fs::rename(&tmp, out)?;
    Ok(())
}
