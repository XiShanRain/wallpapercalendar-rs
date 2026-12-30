//! 壁纸方案列表、工具栏与新建方案对话框

use crate::render::calendar_classic;
use crate::storage::{export_program, export_programs, import_program, import_programs};
use crate::system::monitors::enumerate_monitors;
use crate::ui::state::{AppState, ProgramView, template_names};
use crate::ui::text_input::TextInput;
use crate::ui::widgets::{
    button, icon_button, primary_button, state_act, state_act_err, state_apply, ui_task_err,
};
use gpui::{Entity, SharedString, div, px, prelude::*, rgb, white};

pub fn render_list(state: &AppState) -> impl IntoElement {
    let programs = state.programs().map(|p| p.programs.clone()).unwrap_or_default();
    let in_use = state.programs().map(|p| p.last_program_id.clone()).unwrap_or_default();
    let mut col = div().flex().flex_col().w_full().gap(px(2.));

    for (idx, program) in programs.iter().enumerate() {
        let active = state.cur_index == Some(idx);
        let is_cur = !in_use.is_empty() && in_use == program.id;
        let name = SharedString::from(program.name.clone());
        let author = program.program_info.author.clone();
        let desc = program.program_info.description.clone();
        let _ = (author, desc);
        let cal_kind = crate::ui::state::calendar_kind(&program.calendar);
        let wp_count = program.wallpaper.library.len();
        let subtitle = if wp_count > 0 {
            format!("{cal_kind} · 壁纸 {wp_count} 张")
        } else {
            format!("{cal_kind} · 纯背景色")
        };

        let mut row = div()
                .id(crate::ui::widgets::uid())
                .flex()
                .items_center()
                .gap(px(4.))
                .w_full()
                .min_h(px(if active { 52.0 } else { 42.0 }))
                .py(px(3.))
                .px(px(6.))
                .rounded(px(4.))
                .bg(if active { rgb(0x3c3c3c) } else { rgb(0x181818) })
                .text_color(white())
                .cursor(gpui::CursorStyle::PointingHand)
                .on_click(move |_, _, cx| {
                    cx.update_global(|s: &mut AppState, _| {
                        s.cur_index = Some(idx);
                        // 预览开启时切换到所选方案，方便直接在桌面拖动调整
                        s.refresh_preview();
                    });
                    cx.refresh_windows();
                })
            .child(div().w(px(12.)).text_size(px(12.)).child(if is_cur { "●" } else { "" }))
            .child(
                    // 命中区域放大到 26×26，内部绘制 16×16 方框，点击更顺手
                    div()
                        .id(crate::ui::widgets::uid())
                        .flex()
                        .w(px(26.))
                        .h(px(26.))
                        .items_center()
                        .justify_center()
                        .cursor(gpui::CursorStyle::PointingHand)
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            cx.update_global(|s: &mut AppState, _| {
                                if let Some(p) = s.programs_mut() {
                                    if let Some(item) = p.programs.get_mut(idx) {
                                        item.selected = !item.selected;
                                    }
                                }
                                let _ = s.save();
                            });
                            cx.refresh_windows();
                        })
                        .child(
                            div()
                                .flex()
                                .w(px(16.))
                                .h(px(16.))
                                .items_center()
                                .justify_center()
                                .text_size(px(12.))
                                .border(px(1.))
                                .border_color(rgb(0x999999))
                                .rounded(px(3.))
                                .bg(if program.selected { rgb(0x4a90d9) } else { rgb(0x111111) })
                                .child(if program.selected { "✓" } else { "" }),
                        ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(1.))
                    .overflow_hidden()
                    .child(
                        div()
                            .text_size(if active { px(13.) } else { px(12.) })
                            .text_color(white())
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(name),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(gpui::rgb(0x9f9f9f))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(subtitle),
                    ),
            );

        if active {
            row = row
                .child(icon_button("设", state_act(move |s, _| {
                    s.cur_index = Some(idx);
                    s.program_view = ProgramView::Editor;
                    s.editor_section = crate::ui::state::EditorSection::Wallpaper;
                    s.start_preview();
                })))
                .child(icon_button("用", state_apply(Some(idx))))
                .child(icon_button("删", state_act_err(move |s| {
                    s.cur_index = Some(idx);
                    s.delete_current()
                })));
        }
        col = col.child(row);
    }

    let preview_on = state.preview.is_some();
    let mut toolbar = div()
        .flex()
        .flex_wrap()
        .gap(px(4.))
        .w_full()
        .pt(px(4.))
        .child(primary_button("应用到桌面", state_apply(None)))
        .child(button("新建", state_act(|s, _| {
            s.new_name = template_names(&s.user).first().cloned().unwrap_or_default();
            s.new_template_index = 0;
            s.program_view = ProgramView::NewDialog;
        })))
        .child(button("导出", ui_task_err(|cx| {
            let p = cx.global::<AppState>().cur_program().cloned()
                .ok_or_else(|| anyhow::anyhow!("未选中方案！"))?;
            let path = rfd::FileDialog::new()
                .set_file_name(&format!("{}[{}].Pro", p.name, p.program_info.author))
                .add_filter("壁纸月历方案", &["Pro"])
                .save_file();
            if let Some(path) = path { export_program(&path, &p)?; }
            Ok(())
        })))
        .child(button("全导", ui_task_err(|cx| {
            let ps = cx.global::<AppState>().programs().cloned()
                .ok_or_else(|| anyhow::anyhow!("无方案！"))?;
            let user = cx.global::<AppState>().user.clone();
            let path = rfd::FileDialog::new()
                .set_file_name(&format!("壁纸月历方案[{user}].Prs"))
                .add_filter("壁纸月历方案组", &["Prs"])
                .save_file();
            if let Some(path) = path { export_programs(&path, &ps)?; }
            Ok(())
        })))
        .child(button("导入", ui_task_err(|cx| {
            let path = rfd::FileDialog::new()
                .add_filter("方案文件", &["Pro", "Prs"])
                .pick_file();
            let Some(path) = path else { return Ok(()) };
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let mut added = Vec::new();
            if ext == "pro" {
                added.push(import_program(&path)?);
            } else if ext == "prs" {
                added = import_programs(&path)?;
            } else {
                anyhow::bail!("仅支持 .Pro / .Prs 文件！");
            }
            cx.update_global(|s: &mut AppState, _| {
                let ps = s.group.get_cur_user_programs(&s.user);
                ps.programs.extend(added);
                s.cur_index = Some(ps.programs.len() - 1);
                let _ = s.save();
            });
            Ok(())
        })))
        .child(button("↑", state_act(|s, _| s.move_current(-1))))
        .child(button("↓", state_act(|s, _| s.move_current(1))))
        .child(button("月历图", ui_task_err(|cx| {
            let p = cx.global::<AppState>().cur_program().cloned()
                .ok_or_else(|| anyhow::anyhow!("未选中方案！"))?;
            let path = rfd::FileDialog::new()
                .set_file_name(&format!("{}.png", p.name))
                .add_filter("PNG 图片", &["png"])
                .save_file();
            if let Some(path) = path {
                let cal = p.calendar.clone();
                let img = match cal {
                    crate::model::CalendarConfig::Classic(c) => {
                        calendar_classic::build_classic(&c, chrono::Local::now().date_naive(), &p.shadow)
                    }
                    other => crate::render::compose::render_calendar_element(
                        &other,
                        chrono::Local::now().date_naive(),
                        chrono::Local::now().date_naive(),
                        &Default::default(),
                        &p.shadow,
                    ),
                };
                img.save(&path)?;
            }
            Ok(())
        })))
        .child(button("主题", ui_task_err(|cx| {
            cx.update_global(|s: &mut AppState, _| s.toggle_theme())
        })))
        .child(button(if preview_on { "结束预览" } else { "位置预览" }, state_act(|s, _| {
            if s.preview.is_some() { s.stop_preview(); } else { s.start_preview(); }
        })));

    toolbar = toolbar.child(button("还原壁纸", state_act(|s, _| s.open_restore_panel())));

    let hint_text = if preview_on {
        "桌面预览中：直接按住桌面上的月历/短语拖动位置，拖边缘可缩放；调好后点「应用到桌面」固化到壁纸（退出程序会还原原壁纸）。"
    } else {
        "当前桌面显示的是已固化的月历壁纸（不可拖动）。点「位置预览」即可在桌面上直接拖动调整，再点「应用到桌面」。"
    };

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(4.))
        .child(crate::ui::widgets::hint(hint_text))
        .child(crate::ui::widgets::hint("点方案行内「设」可查看/管理该方案壁纸（添加、换图、删除、选用）；行首勾选框仅用于「主题幻灯片」轮换，桌面显示哪个方案由「应用到桌面」决定。"))
        .child(col)
        .child(toolbar)
}

/// 新建方案表单（名称输入框由 RootView 持有并传入）
pub fn render_new_dialog(name_input: &Entity<TextInput>, s: &AppState) -> impl IntoElement {
    let names = template_names(&s.user);
    let template = names.get(s.new_template_index).cloned().unwrap_or_default();
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(4.))
        .text_size(px(11.))
        .text_color(white())
        .child(crate::ui::widgets::section("新建壁纸方案"))
        .child(crate::ui::widgets::row(
            "月历样式",
            button(template, state_act(|s, _| {
                let options = template_names(&s.user);
                s.new_template_index = (s.new_template_index + 1) % options.len().max(1);
                s.new_name = options[s.new_template_index].clone();
            })),
        ))
        .child(crate::ui::widgets::row("方案名称", name_input.clone()))
        .child(crate::ui::widgets::hint("选图将应用到所有显示器；也可创建后逐屏设置壁纸"))
        .child(
            div().flex().gap(px(6.)).pt(px(4.))
                .child(button("选图并创建", ui_task_err(|cx| {
                    let path = rfd::FileDialog::new()
                        .add_filter("壁纸图片", &["jpg", "jpeg", "png", "bmp", "gif"])
                        .pick_file();
                    let wallpapers = match path {
                        Some(p) => {
                            let monitors = enumerate_monitors();
                            monitors.iter().map(|m| {
                                (if m.primary { String::new() } else { m.device_name.clone() },
                                 p.to_string_lossy().into_owned())
                            }).collect::<Vec<_>>()
                        }
                        None => Vec::new(),
                    };
                    cx.update_global(|s: &mut AppState, _| {
                        let name = s.new_name.clone();
                        if let Err(e) = s.create_program(&name, &wallpapers) {
                            s.notify_msg(format!("{e:#}"));
                        }
                    });
                    Ok(())
                })))
                .child(button("仅用背景色创建", state_act_err(|s| {
                    let name = s.new_name.clone();
                    s.create_program(&name, &[])?;
                    Ok(())
                })))
                .child(button("取消", state_act(|s, _| {
                    s.program_view = ProgramView::List;
                }))),
        )
}
