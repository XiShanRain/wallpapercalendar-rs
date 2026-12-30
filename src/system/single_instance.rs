//! 单实例互斥（对应 VB WindowsFormsApplicationBase.IsSingleInstance）

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM};
use windows::Win32::System::Threading::{
    CreateMutexW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SW_RESTORE, SetForegroundWindow,
    ShowWindow,
};
use windows::core::BOOL;
use windows::core::HSTRING;

const MUTEX_NAME: &str = r"Global\WallPaperCalendarRsSingleInstance";

/// 返回 `true` 表示当前进程是第一个实例，`false` 表示已有实例在运行
pub fn acquire_single_instance() -> bool {
    unsafe {
        let name = HSTRING::from(MUTEX_NAME);
        let handle = CreateMutexW(None, true, &name);
        if handle.is_err() {
            return false;
        }
        // 保持句柄不关闭，进程退出时由 OS 自动释放
        let _ = std::mem::forget(handle);
        GetLastError().0 != ERROR_ALREADY_EXISTS.0
    }
}

unsafe extern "system" fn activate_cb(hwnd: HWND, _lparam: LPARAM) -> BOOL {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return BOOL(1);
        }
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return BOOL(1);
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            windows::Win32::System::Threading::PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = windows::Win32::Foundation::CloseHandle(process);
        if ok.is_ok() {
            let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
            if let Ok(cur) = std::env::current_exe() {
                if path == cur.to_string_lossy().to_lowercase() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                    return BOOL(0);
                }
            }
        }
        BOOL(1)
    }
}

/// 二次启动时激活已有实例的主窗口
pub fn activate_existing_window() {
    unsafe {
        let _ = EnumWindows(Some(activate_cb), LPARAM(0));
    }
}
