pub mod autostart;
pub mod backup;
pub mod dialogs;
pub mod monitors;
pub mod registry;
pub mod scheduler;
pub mod single_instance;
pub mod theme;
pub mod wallpaper_win;

/// 使用 ShellExecuteW 按文件关联或协议打开目标（如 `.theme` 主题文件、http 链接、ms-settings: 协议）。
/// 注意：不能用 `Command::new(path)` 启动 `.theme` 等非可执行文件，否则 CreateProcess 会报
/// `%1 不是有效的 Win32 应用程序。 (os error 193)`。
pub fn shell_open(target: &str) -> anyhow::Result<()> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;

    let abs_target = if target.contains("://") || target.starts_with("ms-settings:") {
        target.to_string()
    } else {
        std::path::absolute(target)
            .unwrap_or_else(|_| std::path::PathBuf::from(target))
            .to_string_lossy()
            .into_owned()
    };
    let wide: Vec<u16> = OsStr::new(&abs_target).encode_wide().chain(Some(0)).collect();
    let open_op: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let ret = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(open_op.as_ptr()),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (ret.0 as isize) > 32 {
        Ok(())
    } else {
        anyhow::bail!("无法打开 {abs_target}（ShellExecute 返回码 {}）", ret.0 as isize);
    }
}
