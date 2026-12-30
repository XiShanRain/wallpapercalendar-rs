//! 系统设置页（自启/切换/计划任务/透明/更新/关于/清除痕迹）

use crate::model::{EnumSwitchingFrequency, EnumSwitchingMode};
use crate::ui::state::AppState;
use crate::ui::widgets::{button, checkbox, hint, row, section, state_act, ui_task_err};
use gpui::{div, prelude::*, px, white};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const VERSION_URL: &str = "https://gitee.com/zmr689/wallpapercalendar/raw/master/version.xml";
const HOME_URL: &str = "https://gitee.com/zmr689/wallpapercalendar";

pub fn render_system(state: &AppState) -> impl IntoElement {
    let prefs = state.programs()
        .map(|p| p.preferences.clone())
        .unwrap_or_default();
    let is_use_theme = state.programs().map(|p| p.is_use_theme).unwrap_or(false);

    let mut col = div().flex().flex_col().w_full().gap(px(5.))
        .text_size(px(12.)).text_color(white());
    col = col.child(section("系统设置"));

    col = col.child(checkbox(prefs.auto_run, "开机自动运行", state_act(|s, _| {
        let enabled = !s.programs().map(|p| p.preferences.auto_run).unwrap_or(false);
        s.set_auto_run(enabled);
    })));
    col = col.child(row(
        "切换频率",
        button(freq_text(prefs.switching_frequency), state_act(|s, _| {
            let cur = s.programs().map(|p| p.preferences.switching_frequency).unwrap_or_default();
            let next = EnumSwitchingFrequency::from_i32((cur as i32 + 1) % 5);
            s.set_switching_frequency(next);
        })),
    ));
    col = col.child(row(
        "切换方式",
        button(mode_text(prefs.switching_mode), state_act(|s, _| {
            let cur = s.programs().map(|p| p.preferences.switching_mode).unwrap_or_default();
            let next = EnumSwitchingMode::from_i32((cur as i32 + 1) % 2);
            s.set_switching_mode(next);
        })),
    ));
    col = col.child(checkbox(prefs.auto_refresh, "0 点自动刷新月历（计划任务）", ui_task_err(|cx| {
        cx.update_global(|s: &mut AppState, _| {
            let enabled = !s.programs().map(|p| p.preferences.auto_refresh).unwrap_or(false);
            s.set_auto_refresh(enabled)
        })
    })));
    col = col.child(checkbox(is_use_theme, "Win7 主题幻灯片", ui_task_err(|cx| {
        cx.update_global(|s: &mut AppState, _| s.toggle_theme())
    })));

    col = col.child(checkbox(prefs.alpha_on_mouse_leave, "鼠标移开后透明", state_act(|s, _| {
        let p = s.group.get_cur_user_programs(&s.user);
        p.preferences.alpha_on_mouse_leave = !p.preferences.alpha_on_mouse_leave;
        let _ = s.save();
    })));
    col = col.child(row(
        "透明度",
        button(format!("{:.1}", prefs.alpha_of_mouse_leave.max(0.1)), state_act(|s, _| {
            let p = s.group.get_cur_user_programs(&s.user);
            let v = p.preferences.alpha_of_mouse_leave + 0.1;
            p.preferences.alpha_of_mouse_leave = if v > 0.9 { 0.1 } else { v };
            let _ = s.save();
        })),
    ));

    col = col.child(section("软件升级"));
    col = col.child(checkbox(prefs.auto_update, "自动检查更新", state_act(|s, _| {
        let p = s.group.get_cur_user_programs(&s.user);
        p.preferences.auto_update = !p.preferences.auto_update;
        let _ = s.save();
    })));
    col = col.child(row(
        "当前版本",
        hint(format!("v{VERSION}")),
    ));
    col = col.child(button("立即检查", ui_task_err(|cx| {
        cx.update_global(|s: &mut AppState, _| s.notify_msg("正在检查更新…"));
        cx.refresh_windows();
        let msg = match check_update() {
            Ok(Some(info)) => info,
            Ok(None) => "当前版本已经是最新！".into(),
            Err(e) => format!("检查更新失败：{e}（可在项目主页查看发布）"),
        };
        cx.update_global(|s: &mut AppState, _| s.notify_msg(msg));
        Ok(())
    })));

    col = col.child(section("关于"));
    col = col.child(
        div().flex().gap(px(6.))
            .child(button("项目主页", ui_task_err(|_| {
                open_url(HOME_URL)
            })))
            .child(button("反馈意见", ui_task_err(|_| {
                open_url(&format!("{HOME_URL}/issues"))
            }))),
    );
    col = col.child(button("清除运行痕迹", ui_task_err(|cx| {
        cx.update_global(|s: &mut AppState, _| s.clear_traces());
        Ok(())
    })));
    col
}

fn freq_text(f: EnumSwitchingFrequency) -> &'static str {
    match f {
        EnumSwitchingFrequency::None => "不自动切换",
        EnumSwitchingFrequency::EveryDay => "每天",
        EnumSwitchingFrequency::EveryWeek => "每周",
        EnumSwitchingFrequency::EveryMonth => "每月",
        EnumSwitchingFrequency::EveryBoot => "每次开机",
    }
}

fn mode_text(m: EnumSwitchingMode) -> &'static str {
    match m {
        EnumSwitchingMode::Order => "顺序",
        EnumSwitchingMode::Random => "随机",
    }
}

fn open_url(url: &str) -> anyhow::Result<()> {
    crate::system::shell_open(url)
}

/// 对应 `ZmrSoft.ComFunction.CheckUpdate`：拉取 Gitee version.xml 并对比版本号
fn check_update() -> anyhow::Result<Option<String>> {
    let xml = ureq::get(VERSION_URL)
        .header("User-Agent", "WallPaperCalendar")
        .call()?
        .body_mut()
        .read_to_string()?;
    let remote = pick_tag(&xml, "VersionNum").unwrap_or_default();
    let name = pick_tag(&xml, "VersionName").unwrap_or_default();
    let remark = pick_tag(&xml, "Remark").unwrap_or_default();
    let url = pick_tag(&xml, "UpdateUrl").unwrap_or_else(|| format!("{HOME_URL}/releases"));
    let parse = |s: &str| -> Vec<u32> {
        s.split('.').map(|x| x.trim().parse::<u32>().unwrap_or(0)).collect()
    };
    let cur = parse(VERSION);
    let new = parse(&remote);
    let newer = (0..cur.len().max(new.len()))
        .map(|i| (new.get(i).copied().unwrap_or(0), cur.get(i).copied().unwrap_or(0)))
        .any(|(a, b)| a > b);
    if newer {
        let _ = open_url(&url);
        Ok(Some(format!("发现新版本 {remote} {name}\n{remark}\n已打开更新页面")))
    } else {
        Ok(None)
    }
}

fn pick_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].trim().to_string())
}
