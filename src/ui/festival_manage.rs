//! 节日管理（系统/用户节日组、节日增删改、导入导出）

use crate::model::{Festival, days_in_month};
use crate::storage::{export_festivals_group, import_festivals_group};
use crate::ui::state::AppState;
use crate::ui::text_input::TextInput;
use crate::ui::widgets::{button, checkbox, hint, row, section, state_act, state_act_err, ui_task_err};
use chrono::{Datelike, Local};
use gpui::{Entity, SharedString, div, px, prelude::*, rgb, white};

pub fn render_festivals(name_input: &Entity<TextInput>, state: &AppState) -> impl IntoElement {
    let groups = state.festival_groups();
    let (active_name, active_festivals, active_is_sys) = groups
        .get(state.festival_group_index)
        .cloned()
        .unwrap_or_else(|| ("（无节日组）".to_string(), crate::model::Festivals { enabled: false, items: vec![] }, true));
    let today = Local::now().date_naive();

    let mut col = div().flex().flex_col().w_full().gap(px(2.))
        .text_size(px(10.)).text_color(white());
    col = col.child(section("节日管理"));

    for (i, (name, fs, is_sys)) in groups.iter().enumerate() {
        let active = i == state.festival_group_index;
        let label = if *is_sys { format!("{name} [系统节日]") } else { name.clone() };
        col = col.child(
                div().id(crate::ui::widgets::uid())
                    .flex().items_center().gap(px(3.))
                    .w_full().min_h(px(36.)).px(px(6.)).py(px(3.))
                    .rounded(px(3.))
                    .bg(if active { rgb(0x444444) } else { rgb(0x181818) })
                    .on_click(move |_, _, cx| {
                        state_act(move |s, _| {
                            s.festival_group_index = i;
                            s.festival_index = None;
                            s.festival_form = None;
                        })(cx)
                    })
                .child(div().flex_1().overflow_hidden().whitespace_nowrap().child(SharedString::from(label)))
                .child(checkbox(fs.enabled, "", state_act(move |s, _| {
                    let Some((gname, _, is_sys)) = s.festival_groups().get(i).cloned() else { return };
                    if let Some(f) = s.festival_group_mut(&gname, is_sys) {
                        f.enabled = !f.enabled;
                        let now_on = f.enabled;
                        if is_sys {
                            if let Some(p) = s.programs_mut() {
                                p.enabled_sys_fextivals.retain(|n| n != &gname);
                                if now_on { p.enabled_sys_fextivals.push(gname.clone()); }
                            }
                        }
                    }
                    let _ = s.save();
                })))
                .child(if !is_sys {
                    div().child(button("删组", state_act_err(move |s| {
                        let Some((gname, _, is_sys)) = s.festival_groups().get(i).cloned() else { return Ok(()) };
                        if is_sys { anyhow::bail!("系统节日不可删除！"); }
                        if let Some(p) = s.programs_mut() {
                            p.user_festivals.remove(&gname);
                        }
                        s.festival_group_index = 0;
                        s.save()?;
                        Ok(())
                    })))
                } else {
                    div()
                }),
        );
    }

    col = col.child(
        div().flex().items_center().w_full().pt(px(3.))
            .child(format!("{} ({}项)", active_name, active_festivals.items.len())),
    );
    for (i, f) in active_festivals.items.iter().enumerate() {
        let expired = f.is_expired(today);
        let title = format!("{}{}", f.name, if expired { " [已过期]" } else { "" });
        let details = f.details();
        col = col.child(
                div().id(crate::ui::widgets::uid())
                    .flex().items_center().gap(px(3.))
                    .w_full().min_h(px(36.)).px(px(6.)).py(px(3.))
                    .bg(if state.festival_index == Some(i) { rgb(0x3a3a3a) } else { rgb(0x141414) })
                    .on_click(move |_, _, cx| {
                        state_act(move |s, _| {
                            s.festival_index = Some(i);
                            s.festival_form = None;
                        })(cx)
                    })
                .child(div().flex_1().overflow_hidden().whitespace_nowrap().child(SharedString::from(title)))
                .child(div().text_size(px(9.)).text_color(gpui::rgb(0xaaaaaa)).child(SharedString::from(details)))
                .child(if !active_is_sys {
                    div().child(button("改", state_act(move |s, _| {
                        let groups = s.festival_groups();
                        let Some((_, fs, _)) = groups.get(s.festival_group_index) else { return };
                        let Some(f) = fs.items.get(i).cloned() else { return };
                        s.festival_form = Some(f.clone());
                        s.festival_name_buffer = f.name.clone();
                        s.festival_edit_index = Some(i);
                    })))
                } else { div() })
                .child(if !active_is_sys {
                    div().child(button("×", state_act_err(move |s| {
                        let groups = s.festival_groups();
                        let Some((gname, _, is_sys)) = groups.get(s.festival_group_index).cloned() else { return Ok(()) };
                        if is_sys { anyhow::bail!("系统节日不可删除！"); }
                        if let Some(p) = s.programs_mut() {
                            if let Some(g) = p.user_festivals.get_mut(&gname) {
                                if i < g.items.len() { g.items.remove(i); }
                            }
                        }
                        s.festival_index = None;
                        s.save()?;
                        Ok(())
                    })))
                } else { div() }),
        );
    }

    // 工具栏
    col = col.child(
        div().flex().flex_wrap().gap(px(2.)).pt(px(4.))
            .child(button("加节日", state_act(|s, _| {
                let f = Festival::default();
                s.festival_name_buffer = f.name.clone();
                s.festival_form = Some(f);
                s.festival_edit_index = None;
            })))
            .child(button("加组", state_act_err(|s| {
                let name = format!("我的节日{}", s.programs().map(|p| p.user_festivals.len() + 1).unwrap_or(1));
                let sys_len = s.group.sys_fextivals.len();
                let user = s.user.clone();
                let p = s.group.get_cur_user_programs(&user);
                p.user_festivals.insert(name, crate::model::Festivals {
                    enabled: true,
                    items: Vec::new(),
                });
                s.festival_group_index = sys_len + p.user_festivals.len() - 1;
                s.festival_form = None;
                s.save()?;
                Ok(())
            })))
            .child(button("导出组", ui_task_err(|cx| {
                let (name, fs) = {
                    let s = cx.global::<AppState>();
                    let groups = s.festival_groups();
                    let (name, fs, _) = groups.get(s.festival_group_index).cloned()
                        .ok_or_else(|| anyhow::anyhow!("未选择节日组"))?;
                    (name, fs)
                };
                let path = rfd::FileDialog::new().set_file_name(&format!("{name}.fg"))
                    .add_filter("节日组", &["fg"]).save_file();
                if let Some(path) = path { export_festivals_group(&path, &name, &fs)?; }
                Ok(())
            })))
            .child(button("导入组", ui_task_err(|cx| {
                let path = rfd::FileDialog::new().add_filter("节日组", &["fg"]).pick_file();
                let Some(path) = path else { return Ok(()) };
                let (name, fs) = import_festivals_group(&path)?;
                cx.update_global(|s: &mut AppState, _| {
                    let p = s.group.get_cur_user_programs(&s.user);
                    let name = if p.user_festivals.contains_key(&name) {
                        format!("{name}(导入)")
                    } else { name };
                    p.user_festivals.insert(name, fs);
                    let _ = s.save();
                });
                Ok(())
            }))),
    );

    if let Some(form) = &state.festival_form {
        col = col.child(render_form(name_input, form, state));
    }
    col
}

fn render_form(name_input: &Entity<TextInput>, form: &Festival, state: &AppState) -> impl IntoElement {
    let max_day = if form.month > 0 {
        days_in_month(if form.year > 0 { form.year } else { today_year() }, form.month)
    } else { 31 };
    let is_sys = state.festival_groups().get(state.festival_group_index).map(|(_, _, s)| *s).unwrap_or(true);

    let mut col = div().flex().flex_col().w_full().gap(px(3.))
        .bg(rgb(0x222222)).p(px(4.)).rounded(px(3.))
        .text_size(px(10.)).text_color(white());
    col = col.child(section(if state.festival_edit_index.is_some() { "编辑节日" } else { "添加节日" }));
    col = col.child(row("名称", name_input.clone()));
    col = col.child(row(
        "年份",
        button(if form.year <= 0 { "每年".to_string() } else { form.year.to_string() },
            state_act(move |s, _| {
                if let Some(f) = &mut s.festival_form {
                    f.year = if f.year <= 0 { today_year() } else { 0 };
                }
            })),
    ));
    col = col.child(row(
        "月份",
        button(if form.month == 0 { "每月".to_string() } else { format!("{}月", form.month) },
            state_act(move |s, _| {
                if let Some(f) = &mut s.festival_form {
                    f.month = if f.month >= 12 { 0 } else { f.month + 1 };
                }
            })),
    ));
    col = col.child(row(
        "日期",
        button(if form.day == 0 { "每日".to_string() } else { format!("{}日", form.day) },
            state_act(move |s, _| {
                if let Some(f) = &mut s.festival_form {
                    let max = if f.month > 0 {
                        days_in_month(if f.year > 0 { f.year } else { today_year() }, f.month)
                    } else { 31 };
                    f.day = if f.day >= max { 0 } else { f.day + 1 };
                }
            })),
    ));
    col = col.child(hint(format!("当月最多 {max_day} 天")));
    col = col.child(checkbox(form.auto_delete_when_expired, "过期自动删除", state_act(move |s, _| {
        if let Some(f) = &mut s.festival_form {
            f.auto_delete_when_expired = !f.auto_delete_when_expired;
        }
    })));
    col = col.child(checkbox(form.countdown, "启用倒计时", state_act(move |s, _| {
        if let Some(f) = &mut s.festival_form {
            f.countdown = !f.countdown;
        }
    })));
    col = col.child(row(
        "最大天数",
        button(form.countdown_max_days.to_string(), state_act(move |s, _| {
            if let Some(f) = &mut s.festival_form {
                f.countdown_max_days = if f.countdown_max_days >= 99 { 1 } else { f.countdown_max_days + 1 };
            }
            })),
    ));
    col = col.child(
        div().flex().gap(px(6.)).pt(px(2.))
            .child(button("取消", state_act(|s, _| {
                s.festival_form = None;
                s.festival_edit_index = None;
            })))
            .child(button("确定", state_act_err(move |s| {
                if is_sys { anyhow::bail!("系统节日不可编辑！"); }
                let Some(mut f) = s.festival_form.clone() else { return Ok(()) };
                f.name = s.festival_name_buffer.clone();
                if f.name.trim().is_empty() { anyhow::bail!("节日名称不能为空！"); }
                if f.is_expired(Local::now().date_naive()) { anyhow::bail!("输入的时间已过期！"); }
                let group_idx = s.festival_group_index;
                let (gname, is_sys) = s.festival_groups().get(group_idx)
                    .map(|(n, _, sys)| (n.clone(), *sys))
                    .ok_or_else(|| anyhow::anyhow!("未选择节日组"))?;
                if is_sys { anyhow::bail!("系统节日不可编辑！"); }
                let edit_idx = s.festival_edit_index;
                if let Some(p) = s.programs_mut() {
                    if let Some(g) = p.user_festivals.get_mut(&gname) {
                        match edit_idx {
                            Some(i) if i < g.items.len() => g.items[i] = f,
                            _ => g.items.push(f),
                        }
                    }
                }
                s.festival_form = None;
                s.festival_edit_index = None;
                s.save()?;
                Ok(())
            }))),
    );
    col
}

fn today_year() -> i32 {
    Local::now().date_naive().year()
}

