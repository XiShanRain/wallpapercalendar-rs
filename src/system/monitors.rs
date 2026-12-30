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
    monitors
}

/// 按屏幕左上角坐标匹配 IDesktopWallpaper 的显示器 ID（规避 DPI 虚拟化差异）
pub fn match_desktop_wallpaper_id(
    _monitors: &[Monitor],
    rects: &[(String, RECT)],
    monitor: &Monitor,
) -> String {
    rects
        .iter()
        .find(|(_, r)| r.left == monitor.left && r.top == monitor.top)
        .map(|(id, _)| id.clone())
        .or_else(|| rects.first().map(|(id, _)| id.clone()))
        .unwrap_or_default()
}
