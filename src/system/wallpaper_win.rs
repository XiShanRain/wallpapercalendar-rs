//! Win8+ COM `IDesktopWallpaper` + Win7 `SystemParametersInfoW` 回退 + 壁纸备份/还原

use windows::Win32::Foundation::RECT;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{
    DesktopWallpaper, IDesktopWallpaper, IShellDispatch4, Shell,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER, SystemParametersInfoW,
};
use windows::core::{HSTRING, PCWSTR};

use crate::system::registry;

pub fn com_desktop_wallpaper() -> Option<IDesktopWallpaper> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        CoCreateInstance::<Option<&windows::core::IUnknown>, IDesktopWallpaper>(
            &DesktopWallpaper,
            None,
            CLSCTX_ALL,
        )
        .ok()
    }
}

/// 取得所有显示器 ID 与 RECT
pub fn monitor_rects(dw: &IDesktopWallpaper) -> Vec<(String, RECT)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(count) = dw.GetMonitorDevicePathCount() else { return out };
        for i in 0..count {
            let Ok(path) = dw.GetMonitorDevicePathAt(i) else { continue };
            let id = path.to_string().unwrap_or_default();
            let Ok(rect) = dw.GetMonitorRECT(PCWSTR(path.as_ptr())) else { continue };
            out.push((id, rect));
        }
    }
    out
}

/// 设置指定显示器（或主显示器）壁纸
pub fn set_wallpaper(path: &str, monitor_id: Option<&str>) -> anyhow::Result<()> {
    let wide = HSTRING::from(path);
    if let (Some(dw), Some(id)) = (com_desktop_wallpaper(), monitor_id) {
        if !id.is_empty() {
            let monitor_hstring = HSTRING::from(id);
            let res = unsafe {
                dw.SetWallpaper(PCWSTR(monitor_hstring.as_ptr()), PCWSTR(wide.as_ptr()))
            };
            if res.is_ok() {
                return Ok(());
            }
        }
    }
    // 回退：SystemParametersInfoW(SPI_SETDESKWALLPAPER, 1, path, SPIF_UPDATEINIFILE|SPIF_SENDCHANGE)
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            1,
            Some(wide.as_ptr() as *mut std::ffi::c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )?;
    }
    Ok(())
}

/// 读取所有显示器当前壁纸（用于预览备份）
pub fn get_wallpapers() -> Vec<(String, String)> {
    let Some(dw) = com_desktop_wallpaper() else {
        return vec![(String::new(), registry::read_wallpaper().unwrap_or_default())];
    };
    let mut out = Vec::new();
    for (id, _) in monitor_rects(&dw) {
        let wide = HSTRING::from(&id);
        unsafe {
            if let Ok(p) = dw.GetWallpaper(PCWSTR(wide.as_ptr())) {
                out.push((id, p.to_string().unwrap_or_default()));
            }
        }
    }
    if out.is_empty() {
        out.push((String::new(), registry::read_wallpaper().unwrap_or_default()));
    }
    out
}

pub fn restore_wallpapers(saved: &[(String, String)]) {
    for (id, path) in saved {
        if !path.is_empty() && std::path::Path::new(path).is_file() {
            let _ = set_wallpaper(path, Some(id));
        }
    }
}

/// 对应 `ComFun.ShowDesktop()`：Shell.Application.ToggleDesktop
pub fn show_desktop() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Ok(shell) = CoCreateInstance::<Option<&windows::core::IUnknown>, IShellDispatch4>(
            &Shell, None, CLSCTX_ALL,
        ) {
            let _ = shell.ToggleDesktop();
        }
    }
}
