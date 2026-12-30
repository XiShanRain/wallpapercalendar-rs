//! P5：Win32 桌面分层浮窗等价复刻（对应 C# `frmPreview` / `AlphaForm`）
//!
//! 为保持界面点击即时响应，所有耗时的 CPU 渲染（背景图解码/缩放、月历/短语绘制、BMP 编码、
//! 设置桌面壁纸）都在后台预览线程完成；主线程只负责创建/移动分层窗口和更新已渲染好的位图。

use crate::model::{
    ElementBase, Festivals, Program, ProgramsGroup, WallpaperSetting, collect_festivals,
};
use crate::render::compose::render_calendar_element;
use crate::render::phrase::{build_festival_phrase, build_mood_phrase};
use crate::render::wallpaper::build_wallpaper_image;
use crate::storage::Paths;
use crate::system::monitors::{Monitor, enumerate_monitors, match_desktop_wallpaper_ids};
use crate::system::wallpaper_win::{
    com_desktop_wallpaper, get_wallpapers, monitor_rects, restore_wallpapers, set_wallpaper,
};
use anyhow::Result;
use chrono::{Local, NaiveDate};
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use windows::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection,
    DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, DIB_USAGE,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowLongPtrW,
    GetWindowRect, HWND_BOTTOM, HCURSOR, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENWSE, IDC_SIZENS,
    IDC_SIZEWE, LoadCursorW, MA_NOACTIVATE, RegisterClassW, SWP_NOACTIVATE, SWP_NOZORDER, SetCursor,
    SetWindowLongPtrW, SetWindowPos, ULW_ALPHA, UpdateLayeredWindow, WM_CAPTURECHANGED, WM_DESTROY,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOVE, WM_NCDESTROY,
    WM_NCHITTEST, WM_SETCURSOR, WM_SIZE, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_POPUP, WS_VISIBLE, GWLP_USERDATA,
};

const CLASS_NAME: windows::core::PCWSTR = windows::core::w!("WallpaperCalendarPreview");
const EDGE: i32 = 8;
const MIN_SIZE: i32 = 40;

/// 预览刷新时只应删除“新临时壁纸列表里已经不存在”的旧文件。
/// 新旧列表通常沿用相同的 `MyWallPaperTmp_<i>.bmp` 路径（原地覆盖写入），
/// 若把旧列表全部删掉，会把刚写好的预览壁纸一并删除。
pub(crate) fn stale_tmp_files(
    old: &[std::path::PathBuf],
    new: &[std::path::PathBuf],
) -> Vec<std::path::PathBuf> {
    old.iter().filter(|f| !new.contains(f)).cloned().collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewElementKind {
    Calendar,
    MoodPhrase,
    FestivalPhrase,
}

impl PreviewElementKind {
    fn index(self) -> usize {
        match self {
            PreviewElementKind::Calendar => 0,
            PreviewElementKind::MoodPhrase => 1,
            PreviewElementKind::FestivalPhrase => 2,
        }
    }
}

const ALL_KINDS: [PreviewElementKind; 3] = [
    PreviewElementKind::Calendar,
    PreviewElementKind::MoodPhrase,
    PreviewElementKind::FestivalPhrase,
];

#[derive(Debug, Clone)]
pub struct PreviewChange {
    pub kind: PreviewElementKind,
    pub device: String,
    pub location: (i32, i32),
    pub size: (i32, i32),
}

/// 主线程需要的三个元素最新属性（可见性/位置/尺寸/所属显示器），由当前方案构造
pub struct PreviewLayout {
    bases: [ElementBase; 3],
}

impl PreviewLayout {
    pub fn from_program(program: &Program) -> Self {
        Self {
            bases: [
                program.calendar.base().clone(),
                program.mood_phrase.base.clone(),
                program.festival_phrase.base.clone(),
            ],
        }
    }

    fn base(&self, kind: PreviewElementKind) -> &ElementBase {
        &self.bases[kind.index()]
    }
}

#[derive(Default)]
pub struct PreviewShared {
    pub pending: Vec<PreviewChange>,
}

/// 鼠标拖动时命中的边缘区域
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct DragEdges {
    left: bool,
    right: bool,
    top: bool,
    bottom: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragMode {
    Move,
    Resize(DragEdges),
}

#[derive(Debug, Clone, Copy)]
struct DragState {
    mode: DragMode,
    start_cursor: POINT,
    start_rect: RECT,
}

struct PreviewCtx {
    kind: PreviewElementKind,
    shared: Arc<Mutex<PreviewShared>>,
    monitors: Vec<Monitor>,
    drag: Option<DragState>,
}

impl PreviewCtx {
    fn from_hwnd(hwnd: HWND) -> Option<&'static mut Self> {
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) };
        if ptr == 0 { None } else { Some(unsafe { &mut *(ptr as *mut Self) }) }
    }
}

/// 计算拖动（整体移动）后的窗口矩形 `(x, y, w, h)`（纯函数，便于测试）
pub(crate) fn compute_move_rect(x: i32, y: i32, w: i32, h: i32, dx: i32, dy: i32) -> (i32, i32, i32, i32) {
    (x + dx, y + dy, w, h)
}

/// 计算按边缘缩放后的窗口矩形 `(x, y, w, h)`（纯函数，便于测试）
#[allow(clippy::too_many_arguments)]
pub(crate) fn compute_resize_rect(
    x: i32, y: i32, w: i32, h: i32, dx: i32, dy: i32,
    left: bool, right: bool, top: bool, bottom: bool,
) -> (i32, i32, i32, i32) {
    let mut l = x + if left { dx } else { 0 };
    let mut r = x + w + if right { dx } else { 0 };
    let mut t = y + if top { dy } else { 0 };
    let mut b = y + h + if bottom { dy } else { 0 };
    if r - l < MIN_SIZE {
        if left { l = r - MIN_SIZE; } else { r = l + MIN_SIZE; }
    }
    if b - t < MIN_SIZE {
        if top { t = b - MIN_SIZE; } else { b = t + MIN_SIZE; }
    }
    (l, t, r - l, b - t)
}

fn edges_at(rc: RECT, pt: POINT) -> DragEdges {
    DragEdges {
        left: pt.x <= rc.left + EDGE,
        right: pt.x >= rc.right - EDGE,
        top: pt.y <= rc.top + EDGE,
        bottom: pt.y >= rc.bottom - EDGE,
    }
}

fn cursor_for_edges(edges: DragEdges) -> HCURSOR {
    let has_x = edges.left || edges.right;
    let has_y = edges.top || edges.bottom;
    let name = if has_x && has_y {
        if (edges.left && edges.top) || (edges.right && edges.bottom) {
            IDC_SIZENWSE
        } else {
            IDC_SIZENESW
        }
    } else if has_x {
        IDC_SIZEWE
    } else if has_y {
        IDC_SIZENS
    } else {
        IDC_SIZEALL
    };
    unsafe { LoadCursorW(None, name).unwrap_or(HCURSOR(std::ptr::null_mut())) }
}

unsafe extern "system" fn preview_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        // 点击桌面浮窗时不抢占主窗口焦点
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(windows::Win32::UI::WindowsAndMessaging::HTCLIENT as isize),
        WM_SETCURSOR => {
            if PreviewCtx::from_hwnd(hwnd).is_some() {
                let mut rc = RECT::default();
                let mut pt = POINT::default();
                if unsafe { GetWindowRect(hwnd, &mut rc) }.is_ok()
                    && unsafe { GetCursorPos(&mut pt) }.is_ok()
                {
                    unsafe { SetCursor(Some(cursor_for_edges(edges_at(rc, pt)))); }
                    return LRESULT(1);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        // 桌面浮窗是顶层 WS_POPUP 窗口，手动处理鼠标按下、拖动移动/缩放、抬起
        WM_LBUTTONDOWN => {
            if let Some(ctx) = PreviewCtx::from_hwnd(hwnd) {
                let mut rc = RECT::default();
                let mut pt = POINT::default();
                if unsafe { GetWindowRect(hwnd, &mut rc) }.is_ok()
                    && unsafe { GetCursorPos(&mut pt) }.is_ok()
                {
                    let edges = edges_at(rc, pt);
                    let mode = if edges.left || edges.right || edges.top || edges.bottom {
                        DragMode::Resize(edges)
                    } else {
                        DragMode::Move
                    };
                    ctx.drag = Some(DragState { mode, start_cursor: pt, start_rect: rc });
                    unsafe { SetCapture(hwnd); }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if let Some(ctx) = PreviewCtx::from_hwnd(hwnd) {
                if let Some(drag) = ctx.drag {
                    let mut pt = POINT::default();
                    if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                        let dx = pt.x - drag.start_cursor.x;
                        let dy = pt.y - drag.start_cursor.y;
                        let sr = drag.start_rect;
                        let (x, y, w, h) = match drag.mode {
                            DragMode::Move => compute_move_rect(
                                sr.left, sr.top, sr.right - sr.left, sr.bottom - sr.top, dx, dy,
                            ),
                            DragMode::Resize(e) => compute_resize_rect(
                                sr.left, sr.top, sr.right - sr.left, sr.bottom - sr.top, dx, dy,
                                e.left, e.right, e.top, e.bottom,
                            ),
                        };
                        let _ = unsafe {
                            SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE)
                        };
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some(ctx) = PreviewCtx::from_hwnd(hwnd) {
                ctx.drag = None;
            }
            unsafe { let _ = ReleaseCapture(); }
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            if let Some(ctx) = PreviewCtx::from_hwnd(hwnd) {
                ctx.drag = None;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOVE | WM_SIZE => {
            if let Some(ctx) = PreviewCtx::from_hwnd(hwnd) {
                let mut rc = RECT::default();
                if unsafe { GetWindowRect(hwnd, &mut rc) }.is_ok() {
                    let w = (rc.right - rc.left).max(10);
                    let h = (rc.bottom - rc.top).max(10);
                    let cx = rc.left + w / 2;
                    let cy = rc.top + h / 2;
                    let monitor = ctx
                        .monitors
                        .iter()
                        .find(|m| cx >= m.left && cx < m.left + m.width && cy >= m.top && cy < m.top + m.height)
                        .or_else(|| ctx.monitors.iter().find(|m| m.primary))
                        .or_else(|| ctx.monitors.first());
                    let (device, loc) = match monitor {
                        Some(m) => {
                            let dev = if m.primary { String::new() } else { m.device_name.clone() };
                            (dev, (rc.left - m.left, rc.top - m.top))
                        }
                        None => (String::new(), (rc.left, rc.top)),
                    };
                    // 不再在窗口过程里同步重绘元素（尺寸变化会触发大量 WM_SIZE），
                    // 只记录变更；主线程轮询写回配置后会提交后台重绘任务并更新分层窗口。
                    if let Ok(mut shared) = ctx.shared.lock() {
                        if let Some(last) = shared.pending.iter_mut().find(|c| c.kind == ctx.kind) {
                            *last = PreviewChange { kind: ctx.kind, device, location: loc, size: (w, h) };
                        } else {
                            shared.pending.push(PreviewChange {
                                kind: ctx.kind,
                                device,
                                location: loc,
                                size: (w, h),
                            });
                        }
                    }
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_DESTROY | WM_NCDESTROY => {
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0); }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn ensure_class() {
    static REGISTERED: AtomicBool = AtomicBool::new(false);
    if REGISTERED.swap(true, Ordering::SeqCst) {
        return;
    }
    unsafe {
        let instance = GetModuleHandleW(None).ok();
        let cls = WNDCLASSW {
            lpfnWndProc: Some(preview_wndproc),
            hInstance: HINSTANCE(instance.map(|h| h.0).unwrap_or(std::ptr::null_mut())),
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        RegisterClassW(&cls);
    }
}

/// 将 RGBA 转为预乘 BGRA 并通过 UpdateLayeredWindow 绘制
fn update_layered_window(hwnd: HWND, img: &RgbaImage) -> Result<()> {
    let w = img.width() as i32;
    let h = img.height() as i32;
    if w <= 0 || h <= 0 {
        return Ok(());
    }
    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let hbmp = CreateDIBSection(
            Some(mem_dc), &bmi, DIB_USAGE(0), &mut bits, None, 0,
        )?;
        let old = SelectObject(mem_dc, hbmp.into());
        let out = std::slice::from_raw_parts_mut(bits as *mut u8, (w as usize) * (h as usize) * 4);
        for (src, dst) in img.pixels().zip(out.chunks_exact_mut(4)) {
            let a = src[3] as u32;
            if a == 0 {
                // Alpha=1/255：肉眼不可见，但让分层窗口整块矩形可被鼠标命中
                dst[0] = 0;
                dst[1] = 0;
                dst[2] = 0;
                dst[3] = 1;
            } else {
                dst[0] = ((src[2] as u32 * a) / 255) as u8;
                dst[1] = ((src[1] as u32 * a) / 255) as u8;
                dst[2] = ((src[0] as u32 * a) / 255) as u8;
                dst[3] = a as u8;
            }
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let pt = POINT { x: 0, y: 0 };
        let size = SIZE { cx: w, cy: h };
        let res = UpdateLayeredWindow(
            hwnd, Some(screen_dc), None, Some(&size), Some(mem_dc), Some(&pt),
            COLORREF(0), Some(&blend), ULW_ALPHA,
        );
        SelectObject(mem_dc, old);
        let _ = DeleteObject(hbmp.into());
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
        res?;
    }
    Ok(())
}

fn find_host_monitor<'a>(monitors: &'a [Monitor], device_name: &str) -> Option<&'a Monitor> {
    monitors
        .iter()
        .find(|m| if device_name.is_empty() { m.primary } else { m.device_name == device_name })
        .or_else(|| monitors.iter().find(|m| m.primary))
        .or_else(|| monitors.first())
}

// ---------------------------------------------------------------------------
// 后台渲染线程：负责所有耗时 CPU 工作与临时壁纸写入/设置
// ---------------------------------------------------------------------------

struct PreviewJob {
    seq: u64,
    program: Program,
    festivals: Festivals,
    date: NaiveDate,
    asset_root: PathBuf,
    wallpaper_dir: PathBuf,
    monitors: Vec<Monitor>,
}

struct ElementImage {
    kind: PreviewElementKind,
    image: Arc<RgbaImage>,
    img_id: u64,
}

struct PreviewOutcome {
    seq: u64,
    /// 本次确实重新生成并设置了临时壁纸时携带文件列表（仅用于调试/后续清理）
    #[allow(dead_code)]
    wallpaper_files: Option<Vec<PathBuf>>,
    elements: Vec<ElementImage>,
}

enum PreviewMsg {
    Done(PreviewOutcome),
}

#[derive(Default)]
struct WorkerState {
    wallpaper_sig: Option<Vec<(String, i32, i32, WallpaperSetting)>>,
    tmp_files: Vec<PathBuf>,
    elements: [Option<(String, u64, Arc<RgbaImage>)>; 3],
    next_img_id: u64,
}

fn wallpaper_signature(
    program: &Program,
    monitors: &[Monitor],
) -> Vec<(String, i32, i32, WallpaperSetting)> {
    monitors
        .iter()
        .map(|m| {
            (
                m.device_name.clone(),
                m.width,
                m.height,
                program.wallpaper.effective_setting(&m.device_name),
            )
        })
        .collect()
}

fn element_key(
    kind: PreviewElementKind,
    program: &Program,
    festivals: &Festivals,
    date: NaiveDate,
) -> String {
    let ds = date.to_string();
    let res = match kind {
        PreviewElementKind::Calendar => {
            serde_json::to_string(&(&program.calendar, &program.shadow, &ds, festivals))
        }
        PreviewElementKind::MoodPhrase => {
            serde_json::to_string(&(&program.mood_phrase, &program.shadow, &ds))
        }
        PreviewElementKind::FestivalPhrase => {
            serde_json::to_string(&(&program.festival_phrase, &program.shadow, &ds, festivals))
        }
    };
    res.unwrap_or_default()
}

fn element_visible(kind: PreviewElementKind, program: &Program) -> bool {
    match kind {
        PreviewElementKind::Calendar => program.calendar.base().visible,
        PreviewElementKind::MoodPhrase => program.mood_phrase.base.visible,
        PreviewElementKind::FestivalPhrase => program.festival_phrase.base.visible,
    }
}

fn render_element(
    kind: PreviewElementKind,
    program: &Program,
    date: NaiveDate,
    festivals: &Festivals,
    festival_text: &str,
) -> RgbaImage {
    match kind {
        PreviewElementKind::Calendar => {
            render_calendar_element(&program.calendar, date, date, festivals, &program.shadow)
        }
        PreviewElementKind::MoodPhrase => build_mood_phrase(&program.mood_phrase, date, &program.shadow),
        PreviewElementKind::FestivalPhrase => {
            build_festival_phrase(&program.festival_phrase, festival_text, &program.shadow)
        }
    }
}

fn process_job(
    state: &mut WorkerState,
    job: PreviewJob,
    cancel: &AtomicBool,
    latest: &AtomicU64,
    out: &Sender<PreviewMsg>,
) {
    let is_stale = || cancel.load(Ordering::SeqCst) || job.seq < latest.load(Ordering::SeqCst);
    if is_stale() {
        return;
    }

    let mut wallpaper_files: Option<Vec<PathBuf>> = None;
    let sig = wallpaper_signature(&job.program, &job.monitors);
    if state.wallpaper_sig.as_ref() != Some(&sig) {
        let dw = com_desktop_wallpaper();
        let rects = dw.as_ref().map(monitor_rects).unwrap_or_default();
        let ids = match_desktop_wallpaper_ids(&job.monitors, &rects);
        let mut rendered: Vec<(PathBuf, String)> = Vec::with_capacity(job.monitors.len());
        let mut ok = true;
        for (i, m) in job.monitors.iter().enumerate() {
            if is_stale() {
                return;
            }
            let img = build_wallpaper_image(
                &job.program.wallpaper,
                job.date,
                m.size(),
                &m.device_name,
                &job.asset_root,
            );
            let path = job.wallpaper_dir.join(format!("MyWallPaperTmp_{i}.bmp"));
            match img.save(&path) {
                Ok(()) => rendered.push((path, ids.get(i).cloned().unwrap_or_default())),
                Err(_) => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            for (path, id) in &rendered {
                if is_stale() {
                    return;
                }
                let _ = set_wallpaper(
                    &path.to_string_lossy(),
                    if id.is_empty() { None } else { Some(id.as_str()) },
                );
            }
            let files: Vec<PathBuf> = rendered.into_iter().map(|(p, _)| p).collect();
            for old in stale_tmp_files(&state.tmp_files, &files) {
                let _ = std::fs::remove_file(old);
            }
            state.tmp_files = files.clone();
            state.wallpaper_sig = Some(sig);
            wallpaper_files = Some(files);
        }
    }

    if is_stale() {
        return;
    }

    let festival_text = job.festivals.festivals_str(job.date, true, "\n");
    let mut elements: Vec<ElementImage> = Vec::new();
    for kind in ALL_KINDS {
        if is_stale() {
            return;
        }
        if !element_visible(kind, &job.program) {
            continue;
        }
        let key = element_key(kind, &job.program, &job.festivals, job.date);
        let idx = kind.index();
        let (img_id, img) = match &state.elements[idx] {
            Some((old_key, id, cached)) if *old_key == key => (*id, Arc::clone(cached)),
            _ => {
                let image = Arc::new(render_element(
                    kind,
                    &job.program,
                    job.date,
                    &job.festivals,
                    &festival_text,
                ));
                state.next_img_id += 1;
                let id = state.next_img_id;
                state.elements[idx] = Some((key, id, Arc::clone(&image)));
                (id, image)
            }
        };
        elements.push(ElementImage { kind, image: img, img_id });
    }

    if is_stale() {
        return;
    }
    let _ = out.send(PreviewMsg::Done(PreviewOutcome {
        seq: job.seq,
        wallpaper_files,
        elements,
    }));
}

struct PreviewWorker {
    tx: Option<Sender<PreviewJob>>,
    handle: Option<JoinHandle<()>>,
    cancel: Arc<AtomicBool>,
    latest: Arc<AtomicU64>,
    next_seq: u64,
}

impl PreviewWorker {
    fn spawn(out: Sender<PreviewMsg>) -> Self {
        let (tx, rx) = mpsc::channel::<PreviewJob>();
        let cancel = Arc::new(AtomicBool::new(false));
        let latest = Arc::new(AtomicU64::new(0));
        let c = Arc::clone(&cancel);
        let l = Arc::clone(&latest);
        let handle = std::thread::Builder::new()
            .name("wpc-preview".into())
            .spawn(move || {
                // 后台线程也要初始化 COM 才能使用 IDesktopWallpaper 设置各显示器壁纸
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                }
                let mut state = WorkerState::default();
                loop {
                    let mut job = match rx.recv() {
                        Ok(j) => j,
                        Err(_) => break,
                    };
                    // 连续快速点击时只渲染最新的状态，丢弃排队中的中间状态
                    while let Ok(newer) = rx.try_recv() {
                        job = newer;
                    }
                    if c.load(Ordering::SeqCst) {
                        break;
                    }
                    if job.seq < l.load(Ordering::SeqCst) {
                        continue;
                    }
                    process_job(&mut state, job, &c, &l, &out);
                    if c.load(Ordering::SeqCst) {
                        break;
                    }
                }
            })
            .ok();
        Self {
            tx: Some(tx),
            handle,
            cancel,
            latest,
            next_seq: 0,
        }
    }

    fn submit(&mut self, mut job: PreviewJob) -> u64 {
        self.next_seq += 1;
        let seq = self.next_seq;
        job.seq = seq;
        self.latest.store(seq, Ordering::SeqCst);
        if let Some(tx) = &self.tx {
            let _ = tx.send(job);
        }
        seq
    }

    fn latest(&self) -> u64 {
        self.latest.load(Ordering::SeqCst)
    }

    fn stop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        self.tx.take();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn cleanup_tmp_files(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("MyWallPaperTmp_") && name.ends_with(".bmp") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

fn festivals_for(group: &ProgramsGroup, user: &str, date: NaiveDate) -> Festivals {
    match group.cur_user_programs(user) {
        Some(p) => p.get_festivals(&group.sys_fextivals, date),
        None => collect_festivals(&Default::default(), &group.sys_fextivals, &[], date),
    }
}

// ---------------------------------------------------------------------------
// 预览会话（主线程持有）：管理浮窗 HWND 与后台线程通信
// ---------------------------------------------------------------------------

struct PreviewEntry {
    kind: PreviewElementKind,
    hwnd: HWND,
    ctx: Box<PreviewCtx>,
    img_id: u64,
    img_size: (u32, u32),
}

pub struct PreviewSession {
    backups: Vec<(String, String)>,
    entries: Vec<PreviewEntry>,
    monitors: Vec<Monitor>,
    pub shared: Arc<Mutex<PreviewShared>>,
    worker: PreviewWorker,
    rx: Receiver<PreviewMsg>,
    wallpaper_dir: PathBuf,
}

impl PreviewSession {
    pub fn start(
        program: &Program,
        group: &ProgramsGroup,
        user: &str,
        paths: &Paths,
    ) -> Result<Self> {
        ensure_class();
        let date = Local::now().date_naive();
        let monitors = enumerate_monitors();
        let asset_root = paths.config_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        let backups = get_wallpapers();
        std::fs::create_dir_all(&paths.wallpaper_dir)?;
        cleanup_tmp_files(&paths.wallpaper_dir);

        let shared = Arc::new(Mutex::new(PreviewShared::default()));
        let (tx_out, rx) = mpsc::channel();
        let mut worker = PreviewWorker::spawn(tx_out);
        let festivals = festivals_for(group, user, date);
        let job = PreviewJob {
            seq: 0,
            program: program.clone(),
            festivals,
            date,
            asset_root,
            wallpaper_dir: paths.wallpaper_dir.clone(),
            monitors: monitors.clone(),
        };
        worker.submit(job);
        Ok(Self {
            backups,
            entries: Vec::new(),
            monitors,
            shared,
            worker,
            rx,
            wallpaper_dir: paths.wallpaper_dir.clone(),
        })
    }

    fn rect_for(&self, base: &ElementBase) -> (i32, i32, i32, i32) {
        let w = base.size.width.max(10);
        let h = base.size.height.max(10);
        match find_host_monitor(&self.monitors, &base.monitor_device_name) {
            Some(m) => (m.left + base.location.x, m.top + base.location.y, w, h),
            None => (base.location.x, base.location.y, w, h),
        }
    }

    fn destroy_entry(&mut self, kind: PreviewElementKind) {
        if let Some(idx) = self.entries.iter().position(|e| e.kind == kind) {
            let entry = self.entries.remove(idx);
            unsafe {
                SetWindowLongPtrW(entry.hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(entry.hwnd);
            }
        }
    }

    fn create_entry(
        &mut self,
        kind: PreviewElementKind,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        image: &RgbaImage,
        img_id: u64,
    ) -> Result<()> {
        let ctx = Box::new(PreviewCtx {
            kind,
            shared: Arc::clone(&self.shared),
            monitors: self.monitors.clone(),
            drag: None,
        });
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS_NAME,
                windows::core::w!(""),
                WS_POPUP | WS_VISIBLE,
                x, y, w, h,
                None,
                None,
                GetModuleHandleW(None).ok().map(|m| HINSTANCE(m.0)),
                None,
            )
        }?;
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&*ctx as *const PreviewCtx) as isize); }
        update_layered_window(hwnd, image)?;
        // 顶层分层窗口放到 z 序底部：平时贴在桌面上，被其它应用窗口自然遮盖，
        // 不抢占焦点（WS_EX_NOACTIVATE + WM_MOUSEACTIVATE），并可跨显示器自由拖动。
        let _ = unsafe { SetWindowPos(hwnd, Some(HWND_BOTTOM), x, y, w, h, SWP_NOACTIVATE) };
        self.entries.push(PreviewEntry {
            kind,
            hwnd,
            ctx,
            img_id,
            img_size: image.dimensions(),
        });
        Ok(())
    }

    fn apply_outcome(&mut self, out: PreviewOutcome, layout: Option<&PreviewLayout>) {
        let _ = out.wallpaper_files;
        for elem in out.elements {
            let base = layout.map(|l| l.base(elem.kind));
            if let Some(b) = base {
                if !b.visible {
                    self.destroy_entry(elem.kind);
                    continue;
                }
            }
            let dims = elem.image.dimensions();
            let (x, y, w, h) = match base {
                Some(b) => self.rect_for(b),
                None => (0, 0, dims.0 as i32, dims.1 as i32),
            };
            if let Some(entry) = self.entries.iter_mut().find(|e| e.kind == elem.kind) {
                if entry.img_id != elem.img_id || entry.img_size != dims {
                    let _ = update_layered_window(entry.hwnd, &elem.image);
                    entry.img_id = elem.img_id;
                    entry.img_size = dims;
                }
                let _ = unsafe {
                    SetWindowPos(
                        entry.hwnd, None, x, y, w, h,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    )
                };
            } else {
                let _ = self.create_entry(elem.kind, x, y, w, h, &elem.image, elem.img_id);
            }
        }
    }

    /// 主线程轮询后台渲染结果并应用到分层窗口（只做 GDI 位图更新与窗口移动，不阻塞）
    pub fn poll(&mut self, layout: Option<&PreviewLayout>) -> bool {
        let mut changed = false;
        loop {
            match self.rx.try_recv() {
                Ok(PreviewMsg::Done(out)) => {
                    // 已经有更新的任务在排队/渲染时，直接丢弃旧结果
                    if out.seq < self.worker.latest() {
                        continue;
                    }
                    self.apply_outcome(out, layout);
                    changed = true;
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
        if let Some(layout) = layout {
            for kind in ALL_KINDS {
                if !layout.base(kind).visible {
                    self.destroy_entry(kind);
                }
            }
        }
        changed
    }

    /// 对应 C# `PropertyChanged -> DataToForm()`：只做立即可完成的位置/可见性同步，
    /// 然后在后台线程重新渲染图像与临时壁纸（不阻塞 UI）
    pub fn refresh(&mut self, program: &Program, group: &ProgramsGroup, user: &str, paths: &Paths) {
        let date = Local::now().date_naive();
        let asset_root = paths.config_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        let festivals = festivals_for(group, user, date);
        // 立即同步窗口位置/尺寸与可见性（SetWindowPos 很轻）
        let layout = PreviewLayout::from_program(program);
        for kind in ALL_KINDS {
            let base = layout.base(kind);
            if !base.visible {
                self.destroy_entry(kind);
                continue;
            }
            if let Some(entry) = self.entries.iter().find(|e| e.kind == kind) {
                let (x, y, w, h) = self.rect_for(base);
                let _ = unsafe {
                    SetWindowPos(entry.hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER)
                };
            }
        }
        let job = PreviewJob {
            seq: 0,
            program: program.clone(),
            festivals,
            date,
            asset_root,
            wallpaper_dir: self.wallpaper_dir.clone(),
            monitors: self.monitors.clone(),
        };
        self.worker.submit(job);
    }

    pub fn stop(&mut self) {
        self.worker.stop();
        for entry in self.entries.drain(..) {
            unsafe {
                SetWindowLongPtrW(entry.hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(entry.hwnd);
            }
        }
        let _ = restore_wallpapers(&self.backups);
        cleanup_tmp_files(&self.wallpaper_dir);
    }
}

impl Drop for PreviewSession {
    fn drop(&mut self) {
        self.stop();
    }
}
