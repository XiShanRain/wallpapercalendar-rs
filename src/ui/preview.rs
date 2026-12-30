//! P5：Win32 桌面分层浮窗等价复刻（对应 C# `frmPreview` / `AlphaForm`）
//!
//! - 临时替换各显示器壁纸为仅背景图 `MyWallPaperTmp_<i>.bmp`
//! - 每个元素（月历 / 心情短语 / 节日短语）一个 `WS_EX_LAYERED` 透明浮窗，
//!   `SetParent` 到 `Progman` 桌面底层，`UpdateLayeredWindow` 绘制 CPU 合成 RGBA
//! - 拖动窗口自动重判所属显示器并写回相对 Location；边缘拖动缩放写回 Size
//! - 退出预览时销毁浮窗并还原原壁纸

use crate::model::{Program, ProgramsGroup, collect_festivals};
use crate::render::compose::render_calendar_element;
use crate::render::phrase::{build_festival_phrase, build_mood_phrase};
use crate::render::wallpaper::build_wallpaper_image;
use crate::storage::Paths;
use crate::system::monitors::{Monitor, enumerate_monitors};
use crate::system::wallpaper_win::{get_wallpapers, restore_wallpapers, set_wallpaper};
use anyhow::Result;
use chrono::Local;
use image::RgbaImage;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection,
    DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, DIB_USAGE,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowLongPtrW,
    GetWindowRect, HWND_BOTTOM, HCURSOR, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENWSE, IDC_SIZENS,
    IDC_SIZEWE, LoadCursorW, MA_NOACTIVATE, RegisterClassW, SWP_NOACTIVATE, SWP_NOZORDER, SetCursor,
    SetWindowLongPtrW, SetWindowPos, ULW_ALPHA, UpdateLayeredWindow, WM_CAPTURECHANGED, WM_DESTROY,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOVE, WM_NCDESTROY,
    WM_NCHITTEST, WM_SETCURSOR, WM_SIZE, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    WS_VISIBLE, GWLP_USERDATA,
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

#[derive(Debug, Clone)]
pub struct PreviewChange {
    pub kind: PreviewElementKind,
    pub device: String,
    pub location: (i32, i32),
    pub size: (i32, i32),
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
    render: Arc<dyn Fn((i32, i32)) -> RgbaImage + Send + Sync>,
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
        // 桌面浮窗是顶层 WS_POPUP 窗口（不再作为 Progman 子窗口，避免子窗口无法拖动/缩放与跨屏被裁剪），
        // 因此手动处理鼠标按下、拖动移动/缩放、抬起，行为与 C# AlphaForm 的 MouseDown/Move/Up 一致。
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
                    // 尺寸变化时重新渲染元素图像；位置变化仅同步坐标
                    if msg == WM_SIZE {
                        let img = (ctx.render)((w, h));
                        let _ = update_layered_window(hwnd, &img);
                    }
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
                // Alpha=1/255：肉眼不可见，但让分层窗口整块矩形可被鼠标命中（对应 C# BackAlphaValue=1）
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

type RenderFn = Arc<dyn Fn((i32, i32)) -> RgbaImage + Send + Sync>;

fn build_render_fns(
    program: &Program,
    group: &ProgramsGroup,
    user: &str,
    date: chrono::NaiveDate,
) -> Vec<(PreviewElementKind, RenderFn)> {
    let festivals = match group.cur_user_programs(user) {
        Some(p) => p.get_festivals(&group.sys_fextivals, date),
        None => collect_festivals(&Default::default(), &group.sys_fextivals, &[], date),
    };
    let calendar_img_fn: RenderFn = {
        let cal = program.calendar.clone();
        let shadow = program.shadow.clone();
        let festivals_for_cal = festivals.clone();
        Arc::new(move |size| {
            let mut cal = cal.clone();
            cal.base_mut().size.width = size.0.max(10);
            cal.base_mut().size.height = size.1.max(10);
            render_calendar_element(&cal, date, date, &festivals_for_cal, &shadow)
        })
    };
    let mood_img_fn: RenderFn = {
        let phrase = program.mood_phrase.clone();
        let shadow = program.shadow.clone();
        Arc::new(move |size| {
            let mut p = phrase.clone();
            p.base.size.width = size.0.max(10);
            p.base.size.height = size.1.max(10);
            build_mood_phrase(&p, date, &shadow)
        })
    };
    let festival_img_fn: RenderFn = {
        let phrase = program.festival_phrase.clone();
        let shadow = program.shadow.clone();
        let text = festivals.festivals_str(date, true, "\n");
        Arc::new(move |size| {
            let mut p = phrase.clone();
            p.base.size.width = size.0.max(10);
            p.base.size.height = size.1.max(10);
            build_festival_phrase(&p, &text, &shadow)
        })
    };
    vec![
        (PreviewElementKind::Calendar, calendar_img_fn),
        (PreviewElementKind::MoodPhrase, mood_img_fn),
        (PreviewElementKind::FestivalPhrase, festival_img_fn),
    ]
}

fn find_host_monitor<'a>(monitors: &'a [Monitor], device_name: &str) -> Option<&'a Monitor> {
    monitors
        .iter()
        .find(|m| if device_name.is_empty() { m.primary } else { m.device_name == device_name })
        .or_else(|| monitors.iter().find(|m| m.primary))
        .or_else(|| monitors.first())
}

pub struct PreviewSession {
    backups: Vec<(String, String)>,
    entries: Vec<(PreviewElementKind, HWND, Box<PreviewCtx>)>,
    tmp_files: Vec<std::path::PathBuf>,
    monitors: Vec<Monitor>,
    last_wallpaper: crate::model::Wallpaper,
    pub shared: Arc<Mutex<PreviewShared>>,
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
        let asset_root = paths.config_path.parent().unwrap_or_else(|| Path::new("."));
        let backups = get_wallpapers();
        std::fs::create_dir_all(&paths.wallpaper_dir)?;

        let tmp_files = Self::apply_tmp_wallpapers(program, &monitors, asset_root, paths.wallpaper_dir.clone())?;

        let shared = Arc::new(Mutex::new(PreviewShared::default()));
        let mut entries = Vec::new();
        let render_fns = build_render_fns(program, group, user, date);

        let bases = [
            (PreviewElementKind::Calendar, program.calendar.base()),
            (PreviewElementKind::MoodPhrase, &program.mood_phrase.base),
            (PreviewElementKind::FestivalPhrase, &program.festival_phrase.base),
        ];
        for (kind, base) in bases {
            if !base.visible { continue; }
            if let Some(render_fn) = render_fns.iter().find(|(k, _)| *k == kind).map(|(_, f)| f.clone()) {
                if let Some(entry) = Self::create_entry(kind, &base, render_fn, &monitors, &shared)? {
                    entries.push(entry);
                }
            }
        }

        Ok(Self {
            backups,
            entries,
            tmp_files,
            monitors,
            last_wallpaper: program.wallpaper.clone(),
            shared,
        })
    }

    fn apply_tmp_wallpapers(
        program: &Program,
        monitors: &[Monitor],
        asset_root: &Path,
        wallpaper_dir: std::path::PathBuf,
    ) -> Result<Vec<std::path::PathBuf>> {
        let dw_rects = crate::system::wallpaper_win::com_desktop_wallpaper()
            .map(|dw| crate::system::wallpaper_win::monitor_rects(&dw))
            .unwrap_or_default();
        let mut tmp_files = Vec::new();
        let ids = crate::system::monitors::match_desktop_wallpaper_ids(monitors, &dw_rects);
        for (i, m) in monitors.iter().enumerate() {
            let img = build_wallpaper_image(&program.wallpaper, Local::now().date_naive(), m.size(), &m.device_name, asset_root);
            let path = wallpaper_dir.join(format!("MyWallPaperTmp_{i}.bmp"));
            img.save(&path)?;
            tmp_files.push(path.clone());
            let id = ids.get(i).map(|s| s.as_str()).unwrap_or("");
            set_wallpaper(&path.to_string_lossy(), if id.is_empty() { None } else { Some(id) })?;
        }
        Ok(tmp_files)
    }

    fn create_entry(
        kind: PreviewElementKind,
        base: &crate::model::ElementBase,
        render_fn: RenderFn,
        monitors: &[Monitor],
        shared: &Arc<Mutex<PreviewShared>>,
    ) -> Result<Option<(PreviewElementKind, HWND, Box<PreviewCtx>)>> {
        let Some(host) = find_host_monitor(monitors, &base.monitor_device_name) else {
            return Ok(None);
        };
        let w = base.size.width.max(10);
        let h = base.size.height.max(10);
        let x = host.left + base.location.x;
        let y = host.top + base.location.y;
        let ctx = Box::new(PreviewCtx {
            kind,
            shared: shared.clone(),
            monitors: monitors.to_vec(),
            render: render_fn,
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
                GetModuleHandleW(None).ok().map(|m| windows::Win32::Foundation::HINSTANCE(m.0)),
                None,
            )
        }?;
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&*ctx as *const PreviewCtx) as isize); }
        let img = (ctx.render)((w, h));
        update_layered_window(hwnd, &img)?;
        // 顶层分层窗口放到 z 序底部：平时贴在桌面上，被其它应用窗口自然遮盖，
        // 不抢占焦点（WS_EX_NOACTIVATE + WM_MOUSEACTIVATE），并可跨显示器自由拖动。
        let _ = unsafe { SetWindowPos(hwnd, Some(HWND_BOTTOM), x, y, w, h, SWP_NOACTIVATE) };
        Ok(Some((kind, hwnd, ctx)))
    }

    /// 对应 C# `PropertyChanged -> DataToForm()`：原地刷新图像/位置/尺寸与临时壁纸，不重置原壁纸备份
    pub fn refresh(&mut self, program: &Program, group: &ProgramsGroup, user: &str, paths: &Paths) {
        let date = Local::now().date_naive();
        let asset_root = paths.config_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        if program.wallpaper != self.last_wallpaper {
            // 注意：新临时壁纸沿用 MyWallPaperTmp_<i>.bmp 文件名并直接覆盖写入，
            // 因此只能在写入成功后清理“新列表之外”的旧文件，不能先写新文件再把同路径的旧文件删掉，
            // 否则刚设置好的预览壁纸会被立刻删除，桌面看起来毫无变化（副屏壁纸尤其明显）。
            if let Ok(files) = Self::apply_tmp_wallpapers(program, &self.monitors, &asset_root, paths.wallpaper_dir.clone()) {
                for f in stale_tmp_files(&self.tmp_files, &files) {
                    let _ = std::fs::remove_file(f);
                }
                self.tmp_files = files;
                self.last_wallpaper = program.wallpaper.clone();
            }
        }

        let render_fns = build_render_fns(program, group, user, date);
        let bases = [
            (PreviewElementKind::Calendar, program.calendar.base()),
            (PreviewElementKind::MoodPhrase, &program.mood_phrase.base),
            (PreviewElementKind::FestivalPhrase, &program.festival_phrase.base),
        ];
        for (kind, base) in bases {
            let render_fn = render_fns.iter().find(|(k, _)| *k == kind).map(|(_, f)| f.clone());
            let existing = self.entries.iter().position(|(k, _, _)| *k == kind);
            if !base.visible {
                if let Some(idx) = existing {
                    let (_, hwnd, _) = self.entries.remove(idx);
                    unsafe {
                        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                        let _ = DestroyWindow(hwnd);
                    }
                }
                continue;
            }
            let Some(render_fn) = render_fn else { continue };
            if let Some(idx) = existing {
                let w = base.size.width.max(10);
                let h = base.size.height.max(10);
                let (x, y) = match find_host_monitor(&self.monitors, &base.monitor_device_name) {
                    Some(host) => (host.left + base.location.x, host.top + base.location.y),
                    None => (base.location.x, base.location.y),
                };
                self.entries[idx].2.render = render_fn;
                let img = (self.entries[idx].2.render)((w, h));
                let hwnd = self.entries[idx].1;
                let _ = update_layered_window(hwnd, &img);
                let _ = unsafe { SetWindowPos(hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER) };
            } else if let Ok(Some(entry)) = Self::create_entry(kind, base, render_fn, &self.monitors, &self.shared) {
                self.entries.push(entry);
            }
        }
    }

    pub fn stop(&mut self) {
        for (_, hwnd, _) in self.entries.drain(..) {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(hwnd);
            }
        }
        let _ = restore_wallpapers(&self.backups);
        for f in self.tmp_files.drain(..) {
            let _ = std::fs::remove_file(f);
        }
    }
}

impl Drop for PreviewSession {
    fn drop(&mut self) {
        self.stop();
    }
}

