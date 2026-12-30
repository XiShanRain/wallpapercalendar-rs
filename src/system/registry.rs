//! 注册表读写：开机自启、当前壁纸、当前主题

use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_ALL_ACCESS, KEY_QUERY_VALUE, REG_SZ, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::HSTRING;

const RUN_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "WallPaperMonthlyCalendar";
const DESKTOP_PATH: &str = r"Control Panel\Desktop";
const THEMES_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes";

fn open_key(path: &str, access: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Option<HKEY> {
    let mut hkey = HKEY::default();
    let wide = HSTRING::from(path);
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &wide, None, access, &mut hkey) };
    if status.0 == 0 { Some(hkey) } else { None }
}

fn read_string(path: &str, name: &str) -> Option<String> {
    let hkey = open_key(path, KEY_QUERY_VALUE)?;
    let name_w = HSTRING::from(name);
    let mut kind = REG_SZ;
    let mut size = 0u32;
    unsafe {
        let st = RegQueryValueExW(
            hkey, &name_w, None, Some(&mut kind), None, Some(&mut size),
        );
        if st.0 != 0 || size == 0 { return None; }
        let mut buf = vec![0u8; size as usize];
        let st = RegQueryValueExW(
            hkey, &name_w, None, Some(&mut kind), Some(buf.as_mut_ptr()), Some(&mut size),
        );
        if st.0 != 0 { return None; }
        let units = (size as usize / 2).min(buf.len() / 2);
        let words: Vec<u16> = buf.chunks_exact(2).take(units).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&words).trim_end_matches('\0').to_string())
    }
}

pub fn read_wallpaper() -> Option<String> {
    read_string(DESKTOP_PATH, "Wallpaper")
}

pub fn read_current_theme() -> Option<String> {
    read_string(THEMES_PATH, "CurrentTheme")
}

/// 写入或删除自启项 `HKCU\...\Run\WallPaperMonthlyCalendar = "<exe>" -a`
pub fn set_autorun(exe_path: &str, enabled: bool) -> anyhow::Result<()> {
    let Some(hkey) = open_key(RUN_PATH, KEY_ALL_ACCESS) else {
        anyhow::bail!("无法打开 HKCU\\...\\Run");
    };
    let name = HSTRING::from(RUN_VALUE);
    let status = unsafe {
        if enabled {
            let data = format!("\"{exe_path}\" -a");
            let bytes: Vec<u8> = data.encode_utf16().flat_map(|u| u.to_le_bytes()).chain([0, 0]).collect();
            RegSetValueExW(hkey, &name, None, REG_SZ, Some(&bytes))
        } else {
            RegDeleteValueW(hkey, &name)
        }
    };
    if status.0 == 0 {
        Ok(())
    } else {
        anyhow::bail!("写入自启项失败: {:?}", status)
    }
}
