//! 显示器枚举（`EnumDisplayMonitors` + `GetMonitorInfoW`），与 WinForms `Screen.AllScreens` 对应

use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::BOOL;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor {
    /// 如 `\\.\DISPLAY1`（对应 Screen.DeviceName）
    pub device_name: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub primary: bool,
}

impl Monitor {
    pub fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }
}

unsafe extern "system" fn enum_callback(
    hmonitor: HMONITOR,
    _hdc: windows::Win32::Graphics::Gdi::HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let out = unsafe { &mut *(lparam.0 as *mut Vec<Monitor>) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    let ok = unsafe {
        GetMonitorInfoW(
            hmonitor,
            &mut info as *mut MONITORINFOEXW as *mut MONITORINFO,
        )
    };
    if ok.as_bool() {
        let name_len = info.szDevice.iter().position(|&c| c == 0).unwrap_or(32);
        out.push(Monitor {
            device_name: String::from_utf16_lossy(&info.szDevice[..name_len]),
            left: info.monitorInfo.rcMonitor.left,
            top: info.monitorInfo.rcMonitor.top,
            width: info.monitorInfo.rcMonitor.right - info.monitorInfo.rcMonitor.left,
            height: info.monitorInfo.rcMonitor.bottom - info.monitorInfo.rcMonitor.top,
            primary: (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0,
        });
    }
    BOOL(1)
}

pub fn enumerate_monitors() -> Vec<Monitor> {
    let mut monitors: Vec<Monitor> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_callback),
            LPARAM(&mut monitors as *mut Vec<Monitor> as isize),
        );
    }
    if monitors.is_empty() {
        monitors.push(Monitor {
            device_name: r"\\.\DISPLAY1".into(),
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
            primary: true,
        });
    }
    // 固定排序：主屏永远排第一，其余按从左到右、从上到下；界面上的「1 主屏 / 2 副屏」编号才稳定
    monitors.sort_by_key(|m| (!m.primary, m.left, m.top, m.device_name.clone()));
    monitors
}

/// 当前主显示器的设备名（如 `\\.\DISPLAY1`）
pub fn primary_device_name() -> String {
    enumerate_monitors()
        .into_iter()
        .find(|m| m.primary)
        .map(|m| m.device_name)
        .unwrap_or_default()
}

/// 界面用显示器名称：`1 主屏` / `2 副屏`
pub fn monitor_label(index: usize, m: &Monitor) -> String {
    format!("{} {}", index + 1, if m.primary { "主屏" } else { "副屏" })
}

/// 设备名对应的界面名称（空串表示主屏；设备名未找到时回退为「副屏」）
pub fn device_display_label(device: &str) -> String {
    if device.is_empty() {
        return "主屏".into();
    }
    let monitors = enumerate_monitors();
    match monitors.iter().position(|m| m.device_name == device) {
        Some(i) => monitor_label(i, &monitors[i]),
        None => "副屏".into(),
    }
}

fn rects_overlap(a: &Monitor, r: &RECT) -> i64 {
    let l = a.left.max(r.left);
    let t = a.top.max(r.top);
    let rr = (a.left + a.width).min(r.right);
    let bb = (a.top + a.height).min(r.bottom);
    if rr > l && bb > t {
        (rr - l) as i64 * (bb - t) as i64
    } else {
        0
    }
}

/// 给每台显示器分配唯一一个 `IDesktopWallpaper` 显示器 ID。
/// 先按矩形重叠面积匹配（容忍不同 DPI 下的坐标误差），找不到时取中心点最近的未被占用 ID；
/// 忽略空 ID（系统偶尔会返回一个没有实际屏幕的伪条目），避免多台显示器被分到同一个 ID。
pub fn match_desktop_wallpaper_ids(monitors: &[Monitor], rects: &[(String, RECT)]) -> Vec<String> {
    let mut out = vec![String::new(); monitors.len()];
    let mut used = vec![false; rects.len()];
    for (mi, m) in monitors.iter().enumerate() {
        let mut best: Option<(usize, i64)> = None;
        for (ri, (id, r)) in rects.iter().enumerate() {
            if used[ri] || id.is_empty() {
                continue;
            }
            let overlap = rects_overlap(m, r);
            if overlap <= 0 {
                continue;
            }
            // 重叠面积优先，完全同坐标额外加权，避免异常宽矩形抢走匹配
            let exact = if r.left == m.left && r.top == m.top { 1 } else { 0 };
            let score = overlap * 4 + exact;
            if best.map(|(_, s)| score > s).unwrap_or(true) {
                best = Some((ri, score));
            }
        }
        if best.is_none() {
            let mcx = m.left as i64 + m.width as i64 / 2;
            let mcy = m.top as i64 + m.height as i64 / 2;
            let mut nearest: Option<(usize, i64)> = None;
            for (ri, (id, r)) in rects.iter().enumerate() {
                if used[ri] || id.is_empty() {
                    continue;
                }
                let cx = r.left as i64 + (r.right - r.left) as i64 / 2;
                let cy = r.top as i64 + (r.bottom - r.top) as i64 / 2;
                let d = (cx - mcx).pow(2) + (cy - mcy).pow(2);
                if nearest.map(|(_, bd)| d < bd).unwrap_or(true) {
                    nearest = Some((ri, d));
                }
            }
            best = nearest;
        }
        if let Some((ri, _)) = best {
            used[ri] = true;
            out[mi] = rects[ri].0.clone();
        }
    }
    out
}
