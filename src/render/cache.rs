//! 渲染用的轻量缓存：已解码源图与已缩放结果。
//! 壁纸合成是 CPU 密集操作（4K 图解码、CatmullRom 缩放），点击「对齐/布局」或预览刷新时
//! 往往只是重新摆放同一张图；缓存可避免反复解码与缩放。缓存有容量上限，按最近使用淘汰。

use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SrcKey {
    path: PathBuf,
    len: u64,
    mtime_ns: u128,
}

struct Cache {
    sources: Vec<(SrcKey, Arc<RgbaImage>)>,
    resized: Vec<((SrcKey, u32, u32), Arc<RgbaImage>)>,
}

const MAX_SOURCES: usize = 2;
const MAX_RESIZED: usize = 3;

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(Cache {
            sources: Vec::new(),
            resized: Vec::new(),
        })
    })
}

fn src_key(path: &Path) -> Option<SrcKey> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Some(SrcKey {
        path: path.to_path_buf(),
        len: meta.len(),
        mtime_ns,
    })
}

/// 读取解码后的源图（RGBA8）；结果按路径+大小+修改时间缓存
pub fn load_source(path: &Path) -> Option<Arc<RgbaImage>> {
    let key = src_key(path)?;
    if let Ok(mut c) = cache().lock() {
        if let Some(pos) = c.sources.iter().position(|(k, _)| *k == key) {
            let entry = c.sources.remove(pos);
            let img = Arc::clone(&entry.1);
            c.sources.insert(0, entry);
            return Some(img);
        }
    }
    let img = image::open(path).ok()?.to_rgba8();
    let arc = Arc::new(img);
    if let Ok(mut c) = cache().lock() {
        c.sources.retain(|(k, _)| *k != key);
        c.sources.insert(0, (key, Arc::clone(&arc)));
        c.sources.truncate(MAX_SOURCES);
    }
    Some(arc)
}

/// 将源图缩放到目标尺寸（返回共享引用）；尺寸相同或缩放结果已缓存时无需重新计算
pub fn resize_source(path: &Path, src: &Arc<RgbaImage>, target_w: u32, target_h: u32) -> Arc<RgbaImage> {
    let w = target_w.max(1);
    let h = target_h.max(1);
    if src.width() == w && src.height() == h {
        return Arc::clone(src);
    }
    let Some(key) = src_key(path) else {
        return Arc::new(crate::render::shadow::resize_high_quality(src, w, h));
    };
    let rkey = (key, w, h);
    if let Ok(mut c) = cache().lock() {
        if let Some(pos) = c.resized.iter().position(|(k, _)| *k == rkey) {
            let entry = c.resized.remove(pos);
            let img = Arc::clone(&entry.1);
            c.resized.insert(0, entry);
            return img;
        }
    }
    let img = Arc::new(crate::render::shadow::resize_high_quality(src, w, h));
    if let Ok(mut c) = cache().lock() {
        c.resized.retain(|(k, _)| *k != rkey);
        c.resized.insert(0, (rkey, Arc::clone(&img)));
        c.resized.truncate(MAX_RESIZED);
    }
    img
}

/// 清空缓存（测试或内存紧张时使用）
pub fn clear() {
    if let Ok(mut c) = cache().lock() {
        c.sources.clear();
        c.resized.clear();
    }
}
