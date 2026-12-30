//! Windows 原生字体对话框（`ChooseFontW`）与颜色对话框（`ChooseColorW`）
//! 对应 C# `FontDialog`（含颜色）与 `ColorDialog`

use crate::model::{FontStyle, Rgba};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Gdi::{
    DEFAULT_CHARSET, FW_BOLD, FW_NORMAL, GetDC, GetDeviceCaps, LOGFONTW, LOGPIXELSY, ReleaseDC,
};
use windows::Win32::UI::Controls::Dialogs::{
    CC_FULLOPEN, CC_RGBINIT, CF_EFFECTS, CF_FORCEFONTEXIST, CF_INITTOLOGFONTSTRUCT, CF_SCREENFONTS,
    CHOOSECOLORW, CHOOSEFONTW, ChooseColorW, ChooseFontW,
};

/// 弹出系统颜色选择器；用户确认返回 Some(颜色)，取消返回 None
pub fn pick_color(initial: Rgba) -> Option<Rgba> {
    unsafe {
        let mut custom_colors = [COLORREF(0); 16];
        let mut cc = CHOOSECOLORW {
            lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
            rgbResult: COLORREF((initial.r as u32) | ((initial.g as u32) << 8) | ((initial.b as u32) << 16)),
            lpCustColors: custom_colors.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            ..Default::default()
        };
        if ChooseColorW(&mut cc).as_bool() {
            let v = cc.rgbResult.0;
            Some(Rgba {
                a: initial.a,
                r: (v & 0xff) as u8,
                g: ((v >> 8) & 0xff) as u8,
                b: ((v >> 16) & 0xff) as u8,
            })
        } else {
            None
        }
    }
}

/// 弹出系统字体选择器（含颜色与粗斜体）；确认后更新 `FontStyle` 并返回 true
pub fn pick_font(style: &mut FontStyle) -> bool {
    unsafe {
        let hdc = GetDC(None);
        let dpi = if hdc.0.is_null() { 96 } else { GetDeviceCaps(Some(hdc), LOGPIXELSY).max(72) };
        if !hdc.0.is_null() { ReleaseDC(None, hdc); }

        let mut lf = LOGFONTW {
            lfHeight: -((style.size.round() as i32) * dpi / 72).max(6),
            lfWeight: if style.bold { FW_BOLD.0 as i32 } else { FW_NORMAL.0 as i32 },
            lfItalic: u8::from(style.italic),
            lfCharSet: DEFAULT_CHARSET,
            ..Default::default()
        };
        for (i, ch) in style.family.encode_utf16().take(31).enumerate() {
            lf.lfFaceName[i] = ch;
        }
        let mut cf = CHOOSEFONTW {
            lStructSize: std::mem::size_of::<CHOOSEFONTW>() as u32,
            lpLogFont: &mut lf,
            iPointSize: (style.size.round() as i32) * 10,
            Flags: CF_INITTOLOGFONTSTRUCT | CF_SCREENFONTS | CF_EFFECTS | CF_FORCEFONTEXIST,
            rgbColors: COLORREF((style.color.r as u32) | ((style.color.g as u32) << 8) | ((style.color.b as u32) << 16)),
            ..Default::default()
        };
        if ChooseFontW(&mut cf).as_bool() {
            let end = lf.lfFaceName.iter().position(|&c| c == 0).unwrap_or(32);
            let family = String::from_utf16_lossy(&lf.lfFaceName[..end]);
            if !family.trim().is_empty() {
                style.family = family;
            }
            style.bold = (lf.lfWeight as u32) >= FW_BOLD.0;
            style.italic = lf.lfItalic != 0;
            if cf.iPointSize > 0 {
                style.size = (cf.iPointSize / 10) as f32;
            }
            let rgb = cf.rgbColors.0;
            style.color = Rgba {
                a: style.color.a,
                r: (rgb & 0xff) as u8,
                g: ((rgb >> 8) & 0xff) as u8,
                b: ((rgb >> 16) & 0xff) as u8,
            };
            true
        } else {
            false
        }
    }
}
