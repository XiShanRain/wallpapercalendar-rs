//! 方案设置页（信息 / 壁纸 / 日历 / 节日短语 / 心情短语 / 阴影）

use crate::model::{
    CalendarConfig, CnSpace, EnumDisplayArea, EnumTodayStyle, EnumWallpaperAlignment,
    EnumWallpaperAlignmentGeometric, EnumWallpaperStyle, EnumWeekOrder, EnumWeekStyle, Rgba,
};
use crate::storage::store_image;
use crate::system::monitors::enumerate_monitors;
use crate::ui::state::{AppState, EditorSection, ProgramView, calendar_kind, replace_calendar};
use crate::ui::text_input::TextInput;
use crate::ui::widgets::{
    Action, button, checkbox, hint, icon_button, row, section, state_act, state_apply,
    state_result, ui_task_err,
};
use gpui::{Entity, SharedString, div, prelude::*, px, rgb, white};

pub struct EditorInputs {
    pub name: Entity<TextInput>,
    pub author: Entity<TextInput>,
    pub desc: Entity<TextInput>,
    pub mood: Entity<TextInput>,
}

fn stepper(
    label: &'static str,
    value: i32,
    dec: Action,
    inc: Action,
) -> impl IntoElement {
    row(
        label,
        div().flex().items_center().gap(px(3.))
            .child(button("-", dec))
            .child(div().min_w(px(36.)).text_center().text_size(px(12.)).text_color(white())
                .child(SharedString::from(value.to_string())))
            .child(button("+", inc)),
    )
}

fn toggle_row(label: &'static str, checked: bool, on_click: Action) -> impl IntoElement {
    div().w_full().child(checkbox(checked, label, on_click))
}

fn font_btn_row(
    label: &'static str,
    style: &crate::model::FontStyle,
    apply: fn(&mut crate::model::Program, crate::model::FontStyle),
) -> impl IntoElement {
    let initial = style.clone();
    let text = format!("{} {:.0}{}", style.family, style.size, if style.bold { " B" } else { "" });
    row(
        label,
        button(text, ui_task_err(move |cx| {
            let mut next = initial.clone();
            if crate::system::dialogs::pick_font(&mut next) {
                cx.update_global(|s: &mut AppState, _| {
                    mut_program(s, |p| apply(p, next.clone()));
                });
            }
            Ok(())
        })),
    )
}

fn color_btn_row(
    label: &'static str,
    color: Rgba,
    apply: fn(&mut crate::model::Program, Rgba),
) -> impl IntoElement {
    row(
        label,
        button(
            div().flex().items_center().gap(px(4.))
                .child(div().w(px(12.)).h(px(10.)).bg(rgb(color.hex())))
                .child(format!("{:02X}{:02X}{:02X}", color.r, color.g, color.b)),
            ui_task_err(move |cx| {
                if let Some(next) = crate::system::dialogs::pick_color(color) {
                    cx.update_global(|s: &mut AppState, _| {
                        mut_program(s, |p| apply(p, next));
                    });
                }
                Ok(())
            }),
        ),
    )
}

fn device_label(device: &str, monitors: &[crate::system::monitors::Monitor]) -> String {
    if device.is_empty() {
        return "主屏".into();
    }
    match monitors.iter().position(|m| m.device_name == device) {
        Some(i) => crate::system::monitors::monitor_label(i, &monitors[i]),
        None => "其它显示器".into(),
    }
}

fn mut_program(state: &mut AppState, f: impl FnOnce(&mut crate::model::Program)) {
    if let Some(p) = state.cur_program_mut() {
        f(p);
    }
    let _ = state.save();
    state.refresh_preview();
}

fn section_nav(state: &AppState) -> impl IntoElement {
    let items = [
        ("信息", EditorSection::Info),
        ("壁纸", EditorSection::Wallpaper),
        ("日历", EditorSection::Calendar),
        ("节日语", EditorSection::FestivalPhrase),
        ("心情语", EditorSection::MoodPhrase),
        ("阴影", EditorSection::Shadow),
    ];
    let mut bar = div().flex().flex_wrap().gap(px(2.)).w_full();
    for (label, sec) in items {
        let active = state.editor_section == sec;
        bar = bar.child(button(label, state_act(move |s, _| {
            s.editor_section = sec;
        })).bg(if active { rgb(0x5a5a5a) } else { rgb(0x2d2d2d) }));
    }
    bar
}

pub fn render_editor(inputs: &EditorInputs, state: &AppState) -> impl IntoElement {
    let Some(program) = state.cur_program() else {
        return div().flex().flex_col().items_center().justify_center().size_full()
            .text_color(white()).child("请先选择一个方案");
    };
    let name = program.name.clone();
    let cal_kind = calendar_kind(&program.calendar);

    let mut col = div().flex().flex_col().w_full().gap(px(5.))
        .text_size(px(12.)).text_color(white());
    let preview_on = state.preview.is_some();
    col = col.child(
        div().flex().flex_wrap().gap(px(6.)).w_full()
            .child(button("← 返回", state_act(|s, _| {
                // 保留桌面预览，返回列表后仍可继续拖动调整
                s.program_view = ProgramView::List;
            })))
            .child(crate::ui::widgets::primary_button("应用到桌面", state_apply(None)))
            .child(button(if preview_on { "结束预览" } else { "位置预览" }, state_act(|s, _| {
                if s.preview.is_some() { s.stop_preview(); } else { s.start_preview(); }
            }))),
    );
    col = col.child(div().px(px(2.)).text_size(px(11.)).text_color(white()).child(SharedString::from(name)));
    col = col.child(hint(if preview_on {
        "桌面预览中：可直接拖动桌面上的月历/短语调整位置，拖边缘缩放；调好后点「应用到桌面」固化到壁纸。"
    } else {
        "点「位置预览」后可在桌面上直接拖动月历/短语调整位置，再点「应用到桌面」。"
    }));
    col = col.child(section_nav(state));

    match state.editor_section {
        EditorSection::Info => {
            col = col.child(section("方案信息"));
            col = col.child(row("名称", inputs.name.clone()));
            col = col.child(row("作者", inputs.author.clone()));
            col = col.child(row("描述", inputs.desc.clone()));
        }
        EditorSection::Wallpaper => {
            let monitors = enumerate_monitors();
            let idx = state.monitor_index.min(monitors.len() - 1);
            let device = if monitors[idx].primary {
                String::new()
            } else {
                monitors[idx].device_name.clone()
            };
            let selected_label = crate::system::monitors::monitor_label(idx, &monitors[idx]);
            let setting = program.wallpaper.effective_setting(&device);
            let root = state.paths.config_path.parent().unwrap_or_else(|| std::path::Path::new("."));
            let dev_clear = device.clone();
            let dev_add = device.clone();
            let dev_color = device.clone();
            let dev_style = device.clone();
            let dev_align = device.clone();

            col = col.child(section("壁纸设置"));
            // 主/副屏用并排标签直接切换（主屏固定为第 1 个），当前编辑的显示器高亮
            let mut monitor_tabs = div().flex().flex_wrap().items_center().gap(px(4.));
            for (i, m) in monitors.iter().enumerate() {
                let key = if m.primary { String::new() } else { m.device_name.clone() };
                let count = program
                    .wallpaper
                    .library
                    .iter()
                    .filter(|it| it.device == key)
                    .count();
                let label = format!("{}（{}）", crate::system::monitors::monitor_label(i, m), count);
                let active = i == idx;
                monitor_tabs = monitor_tabs.child(
                    button(label, state_act(move |s, _| {
                        s.monitor_index = i;
                    }))
                    .bg(if active { rgb(0x2f6fb2) } else { rgb(0x2d2d2d) }),
                );
            }
            col = col.child(row(
                "显示器",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .flex_1()
                    .child(monitor_tabs)
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(gpui::rgb(0xa8a8a8))
                            .child(format!(
                                "正在设置：{selected_label}（{}×{}），点标签切换主/副屏",
                                monitors[idx].width, monitors[idx].height
                            )),
                    ),
            ));

            // 方案壁纸库：按当前显示器筛选展示，点击选用，支持添加/换图/删除
            let all_items = program.wallpaper.library.clone();
            let total = all_items.len();
            let items: Vec<_> = all_items.into_iter().filter(|i| i.device == device).collect();
            col = col.child(section(format!(
                "方案壁纸（共 {total} 张，{selected_label} {} 张）",
                items.len()
            )));
            col = col.child(hint(format!(
                "下面只列出「{selected_label}」的壁纸：点条目即设为该屏当前背景；「＋ 添加壁纸」也会加到该屏；改动会即时更新桌面预览，未开启预览时请点「位置预览」或「应用到桌面」生效。"
            )));
            if items.is_empty() {
                col = col.child(
                    div()
                        .w_full()
                        .py(px(6.))
                        .px(px(4.))
                        .text_size(px(11.))
                        .text_color(gpui::rgb(0xa8a8a8))
                        .child(format!(
                            "「{selected_label}」还没有壁纸，点下方「＋ 添加壁纸」选择图片，或直接使用纯背景色。"
                        )),
                );
            }
            for item in &items {
                let active = program.wallpaper.is_item_active(item);
                let is_cur_device = item.device == device;
                let abs = crate::storage::resolve_image_from(root, &item.image_path);
                // 缓存未命中时后台生成缩略图，不阻塞界面渲染
                let thumb = crate::storage::thumb_state(&state.paths, &abs);
                let thumb_el = match thumb {
                    crate::storage::ThumbState::Ready(t) => gpui::img(t)
                        .w(px(58.))
                        .h(px(36.))
                        .rounded(px(3.))
                        .border(px(1.))
                        .border_color(rgb(0x3a3a3a))
                        .object_fit(gpui::ObjectFit::Cover)
                        .into_any_element(),
                    crate::storage::ThumbState::Pending => div()
                        .w(px(58.))
                        .h(px(36.))
                        .rounded(px(3.))
                        .border(px(1.))
                        .border_color(rgb(0x3a3a3a))
                        .bg(rgb(0x202020))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(9.))
                        .text_color(gpui::rgb(0xa8a8a8))
                        .child("…")
                        .into_any_element(),
                    crate::storage::ThumbState::Missing => div()
                        .w(px(58.))
                        .h(px(36.))
                        .rounded(px(3.))
                        .border(px(1.))
                        .border_color(rgb(0x553333))
                        .bg(rgb(0x241818))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(10.))
                        .text_color(gpui::rgb(0xd09090))
                        .child("缺失")
                        .into_any_element(),
                };
                let item_id = item.id.clone();
                let item_id_replace = item.id.clone();
                let item_id_delete = item.id.clone();
                let dev_tag = device_label(&item.device, &monitors);
                let name = item.name.clone();
                let row_bg = if active {
                    rgb(0x233a55)
                } else if is_cur_device {
                    rgb(0x1f1f1f)
                } else {
                    rgb(0x181818)
                };
                let border_color = if active { rgb(0x4a90d9) } else { rgb(0x2c2c2c) };
                let status = if active {
                    div()
                        .text_size(px(10.))
                        .text_color(gpui::rgb(0x7fd18a))
                        .child("✓ 当前使用")
                        .into_any_element()
                } else {
                    div()
                        .text_size(px(10.))
                        .text_color(gpui::rgb(0x9a9a9a))
                        .child("点击选用")
                        .into_any_element()
                };
                col = col.child(
                    div()
                        .id(crate::ui::widgets::uid())
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .w_full()
                        .p(px(4.))
                        .rounded(px(5.))
                        .bg(row_bg)
                        .border(px(1.))
                        .border_color(border_color)
                        .cursor(gpui::CursorStyle::PointingHand)
                        .on_click(move |_, _, cx| {
                            let id = item_id.clone();
                            state_result(move |s| s.select_wallpaper_item(&id))(cx)
                        })
                        .child(thumb_el)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w(px(0.))
                                .gap(px(2.))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(white())
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(div().text_size(px(10.)).text_color(gpui::rgb(0xb0b0b0)).child(dev_tag))
                                        .child(status),
                                ),
                        )
                        .child(icon_button(
                            "换",
                            ui_task_err(move |cx| {
                                let path = rfd::FileDialog::new()
                                    .add_filter("壁纸图片", &["jpg", "jpeg", "png", "bmp", "gif"])
                                    .pick_file();
                                let Some(path) = path else { return Ok(()) };
                                let rel = {
                                    let paths = cx.global::<AppState>().paths.clone();
                                    store_image(&paths, &path)?
                                };
                                let name = path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("壁纸")
                                    .to_string();
                                let id = item_id_replace.clone();
                                cx.update_global(|s: &mut AppState, _| {
                                    if let Err(e) = s.replace_wallpaper_item(&id, name, rel) {
                                        s.notify_msg(format!("{e:#}"));
                                    }
                                });
                                Ok(())
                            }),
                        ))
                        .child(icon_button(
                            "删",
                            state_result(move |s| s.delete_wallpaper_item(&item_id_delete)),
                        )),
                );
            }
            col = col.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .w_full()
                    .pt(px(2.))
                    .child(crate::ui::widgets::primary_button(
                        "＋ 添加壁纸",
                        ui_task_err(move |cx| {
                            let dev = dev_add.clone();
                            let picked = rfd::FileDialog::new()
                                .add_filter("壁纸图片", &["jpg", "jpeg", "png", "bmp", "gif"])
                                .pick_files();
                            let Some(picked) = picked else { return Ok(()) };
                            let mut copied: Vec<(String, String)> = Vec::new();
                            for p in &picked {
                                let paths = cx.global::<AppState>().paths.clone();
                                let rel = store_image(&paths, p)?;
                                let name = p
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("壁纸")
                                    .to_string();
                                copied.push((name, rel));
                            }
                            cx.update_global(|s: &mut AppState, _| {
                                if let Err(e) = s.add_wallpaper_items(&dev, &copied) {
                                    s.notify_msg(format!("{e:#}"));
                                }
                            });
                            Ok(())
                        }),
                    ))
                    .child(button(
                        "清除当前选用",
                        state_result(move |s| s.clear_active_wallpaper(&dev_clear)),
                    )),
            );
            let current_bg_label = program
                .wallpaper
                .library
                .iter()
                .find(|i| i.device == device && program.wallpaper.is_item_active(i))
                .map(|i| i.name.clone())
                .unwrap_or_else(|| "（纯背景色）".into());
            col = col.child(hint(format!(
                "当前显示器背景：{selected_label} → {current_bg_label}"
            )));
            col = col.child(row(
                "背景色",
                button(
                    div().flex().items_center().gap(px(4.))
                        .child(div().w(px(12.)).h(px(10.)).bg(rgb(setting.back_color.hex())))
                        .child(format!("{:02X}{:02X}{:02X}", setting.back_color.r, setting.back_color.g, setting.back_color.b)),
                    ui_task_err(move |cx| {
                        if let Some(next) = crate::system::dialogs::pick_color(setting.back_color) {
                            let dev = dev_color.clone();
                            cx.update_global(|s: &mut AppState, _| {
                                mut_program(s, |p| {
                                    let c = if dev.is_empty() {
                                        &mut p.wallpaper.back_color
                                    } else {
                                        &mut p.wallpaper.get_or_create_monitor_setting(&dev).back_color
                                    };
                                    *c = next;
                                });
                            });
                        }
                        Ok(())
                    }),
                ),
            ));
            let style_name = match setting.wallpaper_style {
                EnumWallpaperStyle::Tensile => "拉伸图片",
                EnumWallpaperStyle::KeepSize => "保持尺寸",
                EnumWallpaperStyle::KeepProportion => "保持比例",
            };
            col = col.child(row("布局", button(style_name, state_act(move |s, _| {
                let dev = dev_style.clone();
                mut_program(s, |p| {
                    let st = if dev.is_empty() {
                        &mut p.wallpaper.wallpaper_style
                    } else {
                        &mut p.wallpaper.get_or_create_monitor_setting(&dev).wallpaper_style
                    };
                    *st = match *st {
                        EnumWallpaperStyle::Tensile => EnumWallpaperStyle::KeepSize,
                        EnumWallpaperStyle::KeepSize => EnumWallpaperStyle::KeepProportion,
                        EnumWallpaperStyle::KeepProportion => EnumWallpaperStyle::Tensile,
                    };
                });
            }))));
            let align_name = wallpaper_align_text(setting.wallpaper_style, setting.wallpaper_alignment, setting.wallpaper_alignment_geometric);
            col = col.child(row("对齐", button(align_name, state_act(move |s, _| {
                let dev = dev_align.clone();
                mut_program(s, |p| {
                    let (st, al, geo) = if dev.is_empty() {
                        (&p.wallpaper.wallpaper_style, &mut p.wallpaper.wallpaper_alignment, &mut p.wallpaper.wallpaper_alignment_geometric)
                    } else {
                        let set = p.wallpaper.get_or_create_monitor_setting(&dev);
                        (&set.wallpaper_style, &mut set.wallpaper_alignment, &mut set.wallpaper_alignment_geometric)
                    };
                    match *st {
                        EnumWallpaperStyle::KeepSize => {
                            *al = EnumWallpaperAlignment::from_i32((*al as i32 + 1) % 10);
                        }
                        EnumWallpaperStyle::KeepProportion => {
                            *geo = EnumWallpaperAlignmentGeometric::from_i32((*geo as i32 + 1) % 6);
                        }
                        EnumWallpaperStyle::Tensile => {}
                    }
                });
            }))));
        }
        EditorSection::Calendar => {
            let base = program.calendar.base().clone();
            col = col.child(section(format!("日历设置（当前：{cal_kind}）")));
            col = col.child(hint("选择日历类型（点击后生效并采用对应推荐尺寸）："));
            col = col.child(
                div().flex().flex_wrap().gap(px(6.)).py(px(2.))
                    .children([
                        (0usize, "经典月历", matches!(program.calendar, CalendarConfig::Classic(_))),
                        (1usize, "横向月历", matches!(program.calendar, CalendarConfig::Horizontal(_))),
                        (2usize, "周历", matches!(program.calendar, CalendarConfig::Week(_))),
                        (3usize, "纵向月历", matches!(program.calendar, CalendarConfig::Vertical(_))),
                    ].into_iter().map(|(kind, label, active)| {
                        button(label, state_act(move |s, _| {
                            mut_program(s, |p| replace_calendar(&mut p.calendar, kind));
                        }))
                        .bg(if active { rgb(0x2f6fb2) } else { rgb(0x2d2d2d) })
                    }).collect::<Vec<_>>()),
            );
            col = col.child(toggle_row("显示月历", base.visible, state_act(|s, _| {
                mut_program(s, |p| p.calendar.base_mut().visible = !p.calendar.base().visible);
            })));
            col = col.child(stepper("X", base.location.x,
                state_act(|s, _| mut_program(s, |p| p.calendar.base_mut().location.x -= 10)),
                state_act(|s, _| mut_program(s, |p| p.calendar.base_mut().location.x += 10))));
            col = col.child(stepper("Y", base.location.y,
                state_act(|s, _| mut_program(s, |p| p.calendar.base_mut().location.y -= 10)),
                state_act(|s, _| mut_program(s, |p| p.calendar.base_mut().location.y += 10))));
            col = col.child(stepper("宽", base.size.width,
                state_act(|s, _| mut_program(s, |p| {
                    let v = (p.calendar.base_mut().size.width - 10).max(10);
                    p.calendar.base_mut().size.width = v;
                })),
                state_act(|s, _| mut_program(s, |p| p.calendar.base_mut().size.width += 10))));
            col = col.child(stepper("高", base.size.height,
                state_act(|s, _| mut_program(s, |p| {
                    let v = (p.calendar.base_mut().size.height - 10).max(10);
                    p.calendar.base_mut().size.height = v;
                })),
                state_act(|s, _| mut_program(s, |p| p.calendar.base_mut().size.height += 10))));

            match &program.calendar {
                CalendarConfig::Classic(c) => {
                    col = col.child(toggle_row("显示年月", c.show_year, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Classic(c) = &mut p.calendar { c.show_year = !c.show_year; }))));
                    col = col.child(toggle_row("显示农历", c.show_cn_cander, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Classic(c) = &mut p.calendar { c.show_cn_cander = !c.show_cn_cander; }))));
                    col = col.child(toggle_row("显示周数", c.show_week_num, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Classic(c) = &mut p.calendar { c.show_week_num = !c.show_week_num; }))));
                    col = col.child(toggle_row("标记假日/补班", c.show_holiday, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Classic(c) = &mut p.calendar { c.show_holiday = !c.show_holiday; }))));
                    col = col.child(toggle_row("补齐前后日期", c.is_fill, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Classic(c) = &mut p.calendar { c.is_fill = !c.is_fill; }))));
                    col = col.child(toggle_row("突出周末", c.show_week_end, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Classic(c) = &mut p.calendar { c.show_week_end = !c.show_week_end; }))));
                    col = col.child(toggle_row("突出今天", c.show_today, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Classic(c) = &mut p.calendar { c.show_today = !c.show_today; }))));
                    col = col.child(row("星期顺序", button(week_order_text(c.week_order), state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Classic(c) = &mut p.calendar { c.week_order = EnumWeekOrder::from_i32((c.week_order as i32 + 1) % 3); })))));
                    col = col.child(row("星期样式", button(week_style_text(c.week_show_style), state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Classic(c) = &mut p.calendar { c.week_show_style = EnumWeekStyle::from_i32((c.week_show_style as i32 + 1) % 5); })))));
                    col = col.child(row("今天样式", button(today_style_text(c.today_style), state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Classic(c) = &mut p.calendar { c.today_style = EnumTodayStyle::from_i32((c.today_style as i32 + 1) % 2); })))));
                    col = col.child(row("农历位置", button(if c.cn_space == CnSpace::Bottom { "下方" } else { "右侧" }, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Classic(c) = &mut p.calendar { c.cn_space = if c.cn_space == CnSpace::Bottom { CnSpace::Right } else { CnSpace::Bottom }; })))));
                    col = col.child(color_btn_row("统一文字色", c.day_style.color, |p, col| if let CalendarConfig::Classic(c) = &mut p.calendar {
                        c.day_style.color = col; c.cn_day_style.color = col; c.week_style.color = col;
                        c.year_style.color = col; c.cn_year_style.color = col; c.week_num_style.color = col;
                    }));
                    col = col.child(font_btn_row("年字体", &c.year_style, |p, f| if let CalendarConfig::Classic(c) = &mut p.calendar { c.year_style = f; }));
                    col = col.child(font_btn_row("农历年字体", &c.cn_year_style, |p, f| if let CalendarConfig::Classic(c) = &mut p.calendar { c.cn_year_style = f; }));
                    col = col.child(font_btn_row("星期字体", &c.week_style, |p, f| if let CalendarConfig::Classic(c) = &mut p.calendar { c.week_style = f; }));
                    col = col.child(font_btn_row("日字体", &c.day_style, |p, f| if let CalendarConfig::Classic(c) = &mut p.calendar { c.day_style = f; }));
                    col = col.child(font_btn_row("农历日字体", &c.cn_day_style, |p, f| if let CalendarConfig::Classic(c) = &mut p.calendar { c.cn_day_style = f; }));
                    col = col.child(font_btn_row("周数字体", &c.week_num_style, |p, f| if let CalendarConfig::Classic(c) = &mut p.calendar { c.week_num_style = f; }));
                }
                CalendarConfig::Horizontal(c) => {
                    col = col.child(toggle_row("显示年份", c.show_year, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Horizontal(c) = &mut p.calendar { c.show_year = !c.show_year; }))));
                    col = col.child(toggle_row("显示农历", c.show_cn_cander, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Horizontal(c) = &mut p.calendar { c.show_cn_cander = !c.show_cn_cander; }))));
                    col = col.child(toggle_row("标记假日/补班", c.show_holiday, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Horizontal(c) = &mut p.calendar { c.show_holiday = !c.show_holiday; }))));
                    col = col.child(toggle_row("突出周末", c.show_week_end, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Horizontal(c) = &mut p.calendar { c.show_week_end = !c.show_week_end; }))));
                    col = col.child(toggle_row("突出今天", c.show_today, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Horizontal(c) = &mut p.calendar { c.show_today = !c.show_today; }))));
                    col = col.child(row("农历位置", button(if c.cn_space == CnSpace::Bottom { "下方" } else { "右侧" }, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Horizontal(c) = &mut p.calendar { c.cn_space = if c.cn_space == CnSpace::Bottom { CnSpace::Right } else { CnSpace::Bottom }; })))));
                    col = col.child(font_btn_row("年份字体", &c.year_style, |p, f| if let CalendarConfig::Horizontal(c) = &mut p.calendar { c.year_style = f; }));
                    col = col.child(font_btn_row("农历年字体", &c.cn_year_style, |p, f| if let CalendarConfig::Horizontal(c) = &mut p.calendar { c.cn_year_style = f; }));
                    col = col.child(font_btn_row("日字体", &c.day_style, |p, f| if let CalendarConfig::Horizontal(c) = &mut p.calendar { c.day_style = f; }));
                    col = col.child(font_btn_row("农历日字体", &c.cn_day_style, |p, f| if let CalendarConfig::Horizontal(c) = &mut p.calendar { c.cn_day_style = f; }));
                }
                CalendarConfig::Week(c) => {
                    col = col.child(toggle_row("显示年月", c.show_year, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Week(c) = &mut p.calendar { c.show_year = !c.show_year; }))));
                    col = col.child(toggle_row("显示农历", c.show_cn_cander, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Week(c) = &mut p.calendar { c.show_cn_cander = !c.show_cn_cander; }))));
                    col = col.child(toggle_row("显示周数", c.show_week_num, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Week(c) = &mut p.calendar { c.show_week_num = !c.show_week_num; }))));
                    col = col.child(toggle_row("标记假日/补班", c.show_holiday, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Week(c) = &mut p.calendar { c.show_holiday = !c.show_holiday; }))));
                    col = col.child(toggle_row("突出周末", c.show_week_end, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Week(c) = &mut p.calendar { c.show_week_end = !c.show_week_end; }))));
                    col = col.child(toggle_row("突出今天", c.show_today, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Week(c) = &mut p.calendar { c.show_today = !c.show_today; }))));
                    col = col.child(row("星期顺序", button(week_order_text(c.week_order), state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Week(c) = &mut p.calendar { c.week_order = EnumWeekOrder::from_i32((c.week_order as i32 + 1) % 3); })))));
                    col = col.child(row("星期样式", button(week_style_text(c.week_show_style), state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Week(c) = &mut p.calendar { c.week_show_style = EnumWeekStyle::from_i32((c.week_show_style as i32 + 1) % 5); })))));
                    col = col.child(color_btn_row("统一文字色", c.day_style.color, |p, col| if let CalendarConfig::Week(c) = &mut p.calendar {
                        c.day_style.color = col; c.cn_day_style.color = col; c.week_style.color = col;
                        c.year_style.color = col; c.cn_year_style.color = col; c.week_num_style.color = col;
                    }));
                    col = col.child(font_btn_row("年字体", &c.year_style, |p, f| if let CalendarConfig::Week(c) = &mut p.calendar { c.year_style = f; }));
                    col = col.child(font_btn_row("星期字体", &c.week_style, |p, f| if let CalendarConfig::Week(c) = &mut p.calendar { c.week_style = f; }));
                    col = col.child(font_btn_row("日字体", &c.day_style, |p, f| if let CalendarConfig::Week(c) = &mut p.calendar { c.day_style = f; }));
                    col = col.child(font_btn_row("农历日字体", &c.cn_day_style, |p, f| if let CalendarConfig::Week(c) = &mut p.calendar { c.cn_day_style = f; }));
                }
                CalendarConfig::Vertical(c) => {
                    col = col.child(toggle_row("突出周末", c.show_week_end, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.show_week_end = !c.show_week_end; }))));
                    col = col.child(toggle_row("突出今天", c.show_today, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.show_today = !c.show_today; }))));
                    col = col.child(toggle_row("标记假日/补班", c.show_holiday, state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.show_holiday = !c.show_holiday; }))));
                    col = col.child(row("显示区间", button(display_area_text(c.display_area), state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.display_area = EnumDisplayArea::from_i32((c.display_area as i32 + 1) % 3); })))));
                    col = col.child(stepper("天数", c.display_days,
                        state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.display_days = (c.display_days - 1).max(1); })),
                        state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.display_days = (c.display_days + 1).min(60); }))));
                    col = col.child(row("星期顺序", button(week_order_text(c.week_order), state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.week_order = EnumWeekOrder::from_i32((c.week_order as i32 + 1) % 3); })))));
                    col = col.child(row("星期样式", button(week_style_text(c.week_show_style), state_act(|s, _| mut_program(s, |p| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.week_show_style = EnumWeekStyle::from_i32((c.week_show_style as i32 + 1) % 5); })))));
                    col = col.child(color_btn_row("统一文字色", c.day_style.color, |p, col| if let CalendarConfig::Vertical(c) = &mut p.calendar {
                        c.day_style.color = col; c.year_style.color = col; c.cn_year_style.color = col;
                        c.cn_day_style.color = col; c.week_style.color = col; c.festival_style.color = col;
                    }));
                    col = col.child(font_btn_row("年字体", &c.year_style, |p, f| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.year_style = f; }));
                    col = col.child(font_btn_row("日字体", &c.day_style, |p, f| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.day_style = f; }));
                    col = col.child(font_btn_row("星期字体", &c.week_style, |p, f| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.week_style = f; }));
                    col = col.child(font_btn_row("节日字体", &c.festival_style, |p, f| if let CalendarConfig::Vertical(c) = &mut p.calendar { c.festival_style = f; }));
                }
            }
        }
        EditorSection::FestivalPhrase => {
            let p = &program.festival_phrase;
            col = col.child(section("节日短语"));
            col = col.child(toggle_row("显示节日短语", p.base.visible, state_act(|s, _| mut_program(s, |p| p.festival_phrase.base.visible = !p.festival_phrase.base.visible))));
            col = col.child(font_btn_row("字体", &p.font_style, |p, f| p.festival_phrase.font_style = f));
            col = col.child(stepper("X", p.base.location.x,
                state_act(|s, _| mut_program(s, |p| p.festival_phrase.base.location.x -= 10)),
                state_act(|s, _| mut_program(s, |p| p.festival_phrase.base.location.x += 10))));
            col = col.child(stepper("Y", p.base.location.y,
                state_act(|s, _| mut_program(s, |p| p.festival_phrase.base.location.y -= 10)),
                state_act(|s, _| mut_program(s, |p| p.festival_phrase.base.location.y += 10))));
            col = col.child(stepper("宽", p.base.size.width,
                state_act(|s, _| mut_program(s, |p| p.festival_phrase.base.size.width = (p.festival_phrase.base.size.width - 10).max(10))),
                state_act(|s, _| mut_program(s, |p| p.festival_phrase.base.size.width += 10))));
            col = col.child(stepper("高", p.base.size.height,
                state_act(|s, _| mut_program(s, |p| p.festival_phrase.base.size.height = (p.festival_phrase.base.size.height - 10).max(10))),
                state_act(|s, _| mut_program(s, |p| p.festival_phrase.base.size.height += 10))));
            col = col.child(hint("内容由当日节日与倒计时自动生成"));
        }
        EditorSection::MoodPhrase => {
            let p = &program.mood_phrase;
            col = col.child(section("心情短语"));
            col = col.child(toggle_row("显示心情短语", p.base.visible, state_act(|s, _| mut_program(s, |p| p.mood_phrase.base.visible = !p.mood_phrase.base.visible))));
            col = col.child(row("内容", inputs.mood.clone()));
            col = col.child(font_btn_row("字体", &p.font_style, |p, f| p.mood_phrase.font_style = f));
            col = col.child(stepper("X", p.base.location.x,
                state_act(|s, _| mut_program(s, |p| p.mood_phrase.base.location.x -= 10)),
                state_act(|s, _| mut_program(s, |p| p.mood_phrase.base.location.x += 10))));
            col = col.child(stepper("Y", p.base.location.y,
                state_act(|s, _| mut_program(s, |p| p.mood_phrase.base.location.y -= 10)),
                state_act(|s, _| mut_program(s, |p| p.mood_phrase.base.location.y += 10))));
            col = col.child(stepper("宽", p.base.size.width,
                state_act(|s, _| mut_program(s, |p| p.mood_phrase.base.size.width = (p.mood_phrase.base.size.width - 10).max(10))),
                state_act(|s, _| mut_program(s, |p| p.mood_phrase.base.size.width += 10))));
            col = col.child(stepper("高", p.base.size.height,
                state_act(|s, _| mut_program(s, |p| p.mood_phrase.base.size.height = (p.mood_phrase.base.size.height - 10).max(10))),
                state_act(|s, _| mut_program(s, |p| p.mood_phrase.base.size.height += 10))));
        }
        EditorSection::Shadow => {
            let sh = &program.shadow;
            col = col.child(section("阴影设置"));
            col = col.child(toggle_row("启用阴影", sh.enabled, state_act(|s, _| mut_program(s, |p| p.shadow.enabled = !p.shadow.enabled))));
            col = col.child(color_btn_row("颜色", sh.color, |p, c| p.shadow.color = c));
            col = col.child(stepper("透明度", sh.alpha as i32,
                state_act(|s, _| mut_program(s, |p| p.shadow.alpha = p.shadow.alpha.saturating_sub(20))),
                state_act(|s, _| mut_program(s, |p| p.shadow.alpha = p.shadow.alpha.saturating_add(20)))));
            col = col.child(stepper("半径", sh.radius,
                state_act(|s, _| mut_program(s, |p| p.shadow.radius = p.shadow.radius.saturating_sub(1))),
                state_act(|s, _| mut_program(s, |p| p.shadow.radius = (p.shadow.radius + 1).min(10)))));
            col = col.child(stepper("距离", sh.distance,
                state_act(|s, _| mut_program(s, |p| p.shadow.distance = p.shadow.distance.saturating_sub(1))),
                state_act(|s, _| mut_program(s, |p| p.shadow.distance = (p.shadow.distance + 1).min(10)))));
            col = col.child(stepper("角度", sh.angle as i32,
                state_act(|s, _| mut_program(s, |p| p.shadow.angle = (p.shadow.angle + 330.0) % 360.0)),
                state_act(|s, _| mut_program(s, |p| p.shadow.angle = (p.shadow.angle + 30.0) % 360.0))));
            col = col.child(stepper("层数", sh.layers as i32,
                state_act(|s, _| mut_program(s, |p| p.shadow.layers = p.shadow.layers.saturating_sub(1).max(1))),
                state_act(|s, _| mut_program(s, |p| p.shadow.layers = (p.shadow.layers + 1).min(10)))));
        }
    }
    col
}

fn week_order_text(o: EnumWeekOrder) -> &'static str {
    match o {
        EnumWeekOrder::Sunday => "星期日在前",
        EnumWeekOrder::Monday => "星期一在前",
        EnumWeekOrder::Saturday => "星期六在前",
    }
}

fn week_style_text(s: EnumWeekStyle) -> &'static str {
    match s {
        EnumWeekStyle::Chinese => "中文全称",
        EnumWeekStyle::CnZy => "周X",
        EnumWeekStyle::Cn => "X",
        EnumWeekStyle::English => "English",
        EnumWeekStyle::En => "EN",
    }
}

fn today_style_text(s: EnumTodayStyle) -> &'static str {
    match s {
        EnumTodayStyle::Circle => "圆圈",
        EnumTodayStyle::Highlight => "高亮",
    }
}

fn display_area_text(a: EnumDisplayArea) -> &'static str {
    match a {
        EnumDisplayArea::OneWeek => "一个星期",
        EnumDisplayArea::OneMonth => "一个月",
        EnumDisplayArea::NearDays => "最近几天",
    }
}

fn wallpaper_align_text(
    style: EnumWallpaperStyle,
    al: EnumWallpaperAlignment,
    geo: EnumWallpaperAlignmentGeometric,
) -> String {
    match style {
        EnumWallpaperStyle::Tensile => "无（拉伸铺满）".into(),
        EnumWallpaperStyle::KeepSize => match al {
            EnumWallpaperAlignment::LeftTop => "左上",
            EnumWallpaperAlignment::Top => "上",
            EnumWallpaperAlignment::RightTop => "右上",
            EnumWallpaperAlignment::Left => "左",
            EnumWallpaperAlignment::Center => "居中",
            EnumWallpaperAlignment::Right => "右",
            EnumWallpaperAlignment::LeftBottom => "左下",
            EnumWallpaperAlignment::Bottom => "下",
            EnumWallpaperAlignment::RightBottom => "右下",
            EnumWallpaperAlignment::Spelling => "平铺",
        }
        .into(),
        EnumWallpaperStyle::KeepProportion => match geo {
            EnumWallpaperAlignmentGeometric::WidthEqualAndTop => "宽度相等，上对齐",
            EnumWallpaperAlignmentGeometric::WidthEqualAndCenter => "宽度相等，居中",
            EnumWallpaperAlignmentGeometric::WidthEqualAndBottom => "宽度相等，下对齐",
            EnumWallpaperAlignmentGeometric::HieghtEqualAndLeft => "高度相等，左对齐",
            EnumWallpaperAlignmentGeometric::HieghtEqualAndCenter => "高度相等，居中",
            EnumWallpaperAlignmentGeometric::HieghtEqualAndRight => "高度相等，右对齐",
        }
        .into(),
    }
}
