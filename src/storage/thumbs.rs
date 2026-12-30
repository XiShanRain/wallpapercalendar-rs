//! 壁纸缩略图缓存：用于方案壁纸列表与还原壁纸预览面板。
//! 缓存键由「源文件绝对路径 + 大小 + 修改时间」组成，文件变化后自动失效。
//! 缓存目录为可执行文件目录下的 `thumb_cache/`，可随程序整体移动/删除。
//!
//! 列表界面使用 `thumb_state`：缓存未命中时把解码/缩放任务提交给后台单线程队列并立即返回
//! `Pending`，避免打开壁纸页或添加壁纸时在 UI 线程同步解码大图造成卡顿；完成后由轮询刷新界面。

use crate::storage::Paths;
use anyhow::Result;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};

pub const THUMB_W: u32 = 192;
pub const THUMB_H: u32 = 108;

static DELIVERED: AtomicU64 = AtomicU64::new(0);
static SEEN: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThumbState {
    /// 缩略图已就绪
    Ready(PathBuf),
    /// 源文件存在，缩略图正在后台生成
    Pending,
    /// 源文件不存在
    Missing,
}

struct ThumbJob {
    src: PathBuf,
    out: PathBuf,
}

fn job_sender() -> &'static mpsc::Sender<ThumbJob> {
    static SENDER: OnceLock<mpsc::Sender<ThumbJob>> = OnceLock::new();
    SENDER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<ThumbJob>();
        let _ = std::thread::Builder::new()
            .name("wpc-thumbs".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    let ok = generate_thumb(&job.src, &job.out).is_ok();
                    if !ok {
                        // 记录失败，避免损坏/无法解码的图片在每帧重绘时反复入队重试
                        if let Ok(mut set) = failed_set().lock() {
                            set.insert(job.out.clone());
                        }
                    }
                    if let Some(set) = pending_set() {
                        if let Ok(mut set) = set.lock() {
                            set.remove(&job.out);
                        }
                    }
                    DELIVERED.fetch_add(1, Ordering::SeqCst);
                }
            });
        tx
    })
}

fn pending_set() -> Option<&'static Mutex<HashSet<PathBuf>>> {
    static PENDING: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    // 只有真正入队后才会用到；用 get_or_init 保证 lazy 初始化
    Some(PENDING.get_or_init(|| Mutex::new(HashSet::new())))
}

fn failed_set() -> &'static Mutex<HashSet<PathBuf>> {
    static FAILED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    FAILED.get_or_init(|| Mutex::new(HashSet::new()))
}

/// 后台缩略图是否刚有新的完成项（供 UI 轮询判断是否需要重绘）
pub fn take_updated() -> bool {
    let d = DELIVERED.load(Ordering::SeqCst);
    let s = SEEN.swap(d, Ordering::SeqCst);
    d != s
}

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

/// 获取或生成缩略图缓存（同步）；源文件不存在或无法解码时返回 None。
/// 供测试、导入等可由调用者自行承担延迟的场景使用。
#[allow(dead_code)]
pub fn thumb_for(paths: &Paths, src: &Path) -> Option<PathBuf> {
    let out = thumb_path_for(paths, src)?;
    if out.is_file() {
        return Some(out);
    }
    generate_thumb(src, &out).ok()?;
    Some(out)
}

/// 界面渲染用：缓存就绪直接返回；否则入队后台生成并返回 Pending（下一帧/轮询后再取）
pub fn thumb_state(paths: &Paths, src: &Path) -> ThumbState {
    let Some(out) = thumb_path_for(paths, src) else {
        return ThumbState::Missing;
    };
    if out.is_file() {
        return ThumbState::Ready(out);
    }
    if failed_set().lock().map(|set| set.contains(&out)).unwrap_or(false) {
        return ThumbState::Missing;
    }
    enqueue(src.to_path_buf(), out);
    ThumbState::Pending
}

fn enqueue(src: PathBuf, out: PathBuf) {
    if let Some(set) = pending_set() {
        if let Ok(mut set) = set.lock() {
            if !set.insert(out.clone()) {
                return; // 已在队列中
            }
        }
    }
    if job_sender().send(ThumbJob { src, out: out.clone() }).is_err() {
        if let Some(set) = pending_set() {
            if let Ok(mut set) = set.lock() {
                set.remove(&out);
            }
        }
    }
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
