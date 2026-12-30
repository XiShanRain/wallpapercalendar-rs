//! 主窗口：无边框 245×600 黑色主体、自绘标题栏、三标签与消息条

use crate::ui::festival_manage::render_festivals;
use crate::ui::program_editor::{EditorInputs, render_editor};
use crate::ui::program_list::{render_list, render_new_dialog};
use crate::ui::state::{AppState, ProgramView, Tab};
use crate::ui::system_settings::render_system;
use crate::ui::text_input::TextInput;
use crate::ui::widgets::state_act;
use gpui::{App, AppContext, BorrowAppContext, Context, Entity, Window, div, prelude::*, px, rgb, white};
use std::time::Duration;

pub struct RootView {
    pub new_name_input: Entity<TextInput>,
    pub festival_name_input: Entity<TextInput>,
    pub editor_inputs: EditorInputs,
    hovering: bool,
}

impl RootView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let new_name_input = cx.new(|cx| {
            TextInput::new(cx, "", |text, app| {
                app.update_global(|s: &mut AppState, cx: &mut App| {
                    s.new_name = text.to_string();
                    cx.refresh_windows();
                });
            })
        });
        let festival_name_input = cx.new(|cx| {
            TextInput::new(cx, "", |text, app| {
                app.update_global(|s: &mut AppState, cx: &mut App| {
                    s.festival_name_buffer = text.to_string();
                    cx.refresh_windows();
                });
            })
        });
        let editor_inputs = EditorInputs {
            name: cx.new(|cx| TextInput::new(cx, "", edit_field_changed(|s, v| {
                if let Some(p) = s.cur_program_mut() { p.name = v.clone(); p.program_info.name = v; }
            }))),
            author: cx.new(|cx| TextInput::new(cx, "", edit_field_changed(|s, v| {
                if let Some(p) = s.cur_program_mut() { p.program_info.author = v; }
            }))),
            desc: cx.new(|cx| TextInput::new(cx, "", edit_field_changed(|s, v| {
                if let Some(p) = s.cur_program_mut() { p.program_info.description = v; }
            }))),
            mood: cx.new(|cx| TextInput::new(cx, "", edit_field_changed(|s, v| {
                if let Some(p) = s.cur_program_mut() { p.mood_phrase.text = v; }
                s.refresh_preview();
            }))),
        };

        // 预览浮窗拖动/缩放的变更轮询：同步回 AppState 并持久化
        // 使用 with_window 安全借 App（窗口关闭、App 已释放、正在退出或暂被借用时不 panic）
        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(150))
                        .await;
                    let updated = cx.with_window(this.entity_id(), |_, app: &mut App| {
                        let pending = app.try_global::<AppState>().and_then(|s| {
                            s.preview.as_ref().and_then(|p| {
                                p.shared.lock().ok().map(|mut m| std::mem::take(&mut m.pending))
                            })
                        }).unwrap_or_default();
                        if pending.is_empty() {
                            return;
                        }
                        app.update_global(|s: &mut AppState, _| {
                            s.apply_preview_changes(pending);
                            let _ = s.save();
                        });
                        app.refresh_windows();
                    });
                    if updated.is_none() && !this.is_upgradable() {
                        break;
                    }
                }
            }
        })
        .detach();

        Self { new_name_input, festival_name_input, editor_inputs, hovering: true }
    }

    fn sync_inputs(
        &mut self,
        new_name: String,
        fest_name: String,
        fields: Option<(String, String, String, String)>,
        cx: &mut Context<Self>,
    ) {
        cx.update_entity(&self.new_name_input, |input, cx| {
            if input.value() != new_name { input.set_value(&new_name, cx); }
        });
        cx.update_entity(&self.festival_name_input, |input, cx| {
            if input.value() != fest_name { input.set_value(&fest_name, cx); }
        });
        if let Some((name, author, desc, mood)) = fields {
            cx.update_entity(&self.editor_inputs.name, |input, cx| {
                if input.value() != name { input.set_value(&name, cx); }
            });
            cx.update_entity(&self.editor_inputs.author, |input, cx| {
                if input.value() != author { input.set_value(&author, cx); }
            });
            cx.update_entity(&self.editor_inputs.desc, |input, cx| {
                if input.value() != desc { input.set_value(&desc, cx); }
            });
            cx.update_entity(&self.editor_inputs.mood, |input, cx| {
                if input.value() != mood { input.set_value(&mood, cx); }
            });
        }
    }
}

fn edit_field_changed(f: fn(&mut AppState, String)) -> impl Fn(&str, &mut App) {
    move |text, app| {
        let value = text.to_string();
        app.update_global(|s: &mut AppState, cx: &mut App| {
            f(s, value.clone());
            let _ = s.save();
            cx.refresh_windows();
        });
    }
}

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 每帧重置自动 ID 序号，保证按钮 ElementId 跨帧稳定（点击依赖此机制）
        crate::ui::widgets::reset_uid_counter();
        // 先取状态快照，避免后续 cx 可变借用冲突
        let (tab, program_view, prefs, message) = {
            let s = cx.global::<AppState>();
            let prefs = s.programs().map(|p| p.preferences.clone()).unwrap_or_default();
            (s.tab, s.program_view, prefs, s.message.clone())
        };
        let restore_panel = cx.global::<AppState>().restore_panel.clone();
        let (new_name, fest_name, fields) = {
            let s = cx.global::<AppState>();
            (
                s.new_name.clone(),
                s.festival_name_buffer.clone(),
                s.cur_program().map(|p| (
                    p.name.clone(),
                    p.program_info.author.clone(),
                    p.program_info.description.clone(),
                    p.mood_phrase.text.clone(),
                )),
            )
        };
        self.sync_inputs(new_name, fest_name, fields, cx);

        let opacity = if !self.hovering && prefs.alpha_on_mouse_leave {
            prefs.alpha_of_mouse_leave.clamp(0.1, 0.9) as f32
        } else {
            1.0
        };

        let mut body = div().flex().flex_col().w_full();
        match tab {
            Tab::Programs => match program_view {
                ProgramView::List => body = body.child(render_list(cx.global::<AppState>())),
                ProgramView::Editor => body = body.child(render_editor(&self.editor_inputs, cx.global::<AppState>())),
                ProgramView::NewDialog => body = body.child(render_new_dialog(&self.new_name_input, cx.global::<AppState>())),
            },
            Tab::Festivals => body = body.child(render_festivals(&self.festival_name_input, cx.global::<AppState>())),
            Tab::System => body = body.child(render_system(cx.global::<AppState>())),
        }

        div()
            .id(crate::ui::widgets::fixed_id("wpc-root"))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x0a0a0a))
            .text_color(white())
            .on_hover(cx.listener(|this, hovered, _, cx| {
                if this.hovering != *hovered {
                    this.hovering = *hovered;
                    cx.notify();
                }
            }))
            .child(
                // 标题栏：
                // 1) Drag 命中区只放在左侧 flex_1 子区域，绝不覆盖最小化/关闭按钮
                //    （父容器挂 Drag 会让 hit_test_window_control 先命中 Drag 而返回 HTCAPTION，吞掉按钮点击）；
                // 2) 最小化/关闭按钮不使用 window_control_area，保持客户区鼠标事件，由 on_click 直接触发。
                div()
                    .flex()
                    .items_center()
                    .h(px(32.))
                    .px(px(8.))
                    .gap(px(6.))
                    .bg(rgb(0x000000))
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .window_control_area(gpui::WindowControlArea::Drag)
                            .text_size(px(13.))
                            .text_color(gpui::rgb(0xc8c8c8))
                            .child("壁纸月历3"),
                    )
                    .child(
                        div()
                            .id(crate::ui::widgets::fixed_id("wpc-btn-min"))
                            .flex()
                            .w(px(32.))
                            .h(px(24.))
                            .items_center()
                            .justify_center()
                            .rounded(px(3.))
                            .bg(rgb(0x353535))
                            .hover(|s| s.bg(rgb(0x555555)))
                            .text_size(px(14.))
                            .text_color(white())
                            .cursor(gpui::CursorStyle::PointingHand)
                            .on_click(cx.listener(|_, _, window, cx| {
                                cx.stop_propagation();
                                window.minimize_window();
                            }))
                            .child("−"),
                    )
                    .child(
                        div()
                            .id(crate::ui::widgets::fixed_id("wpc-btn-close"))
                            .flex()
                            .w(px(32.))
                            .h(px(24.))
                            .items_center()
                            .justify_center()
                            .rounded(px(3.))
                            .bg(rgb(0x353535))
                            .hover(|s| s.bg(rgb(0xcc3333)))
                            .text_size(px(15.))
                            .text_color(white())
                            .cursor(gpui::CursorStyle::PointingHand)
                            .on_click(cx.listener(|_, _, window, cx| {
                                cx.stop_propagation();
                                cx.update_global(|s: &mut AppState, _| {
                                    s.stop_preview();
                                    let _ = s.save();
                                });
                                window.remove_window();
                                cx.quit();
                            }))
                            .child("×"),
                    ),
            )
            .child(
                // 标签栏
                div()
                    .flex()
                    .gap(px(4.))
                    .px(px(8.))
                    .pt(px(2.))
                    .bg(rgb(0x0a0a0a))
                    .child(crate::ui::widgets::tab_button("tab-programs", "壁纸方案", tab == Tab::Programs, state_act(|s, _| {
                        s.stop_preview();
                        s.tab = Tab::Programs;
                    })))
                    .child(crate::ui::widgets::tab_button("tab-festivals", "节日管理", tab == Tab::Festivals, state_act(|s, _| {
                        s.stop_preview();
                        s.tab = Tab::Festivals;
                    })))
                    .child(crate::ui::widgets::tab_button("tab-system", "系统设置", tab == Tab::System, state_act(|s, _| {
                        s.stop_preview();
                        s.tab = Tab::System;
                    }))),
            )
            .child(
                div()
                    .id(crate::ui::widgets::fixed_id("wpc-body-scroll"))
                    .flex_1()
                    .w_full()
                    .overflow_y_scroll()
                    .opacity(opacity)
                    .px(px(8.))
                    .pt(px(4.))
                    .pb(px(6.))
                    .child(body),
            )
            .child(if let Some(msg) = message {
                div()
                    .id(crate::ui::widgets::fixed_id("wpc-message"))
                    .w_full()
                    .flex_shrink_0()
                    .px(px(8.))
                    .py(px(5.))
                    .bg(rgb(0x3a2a1a))
                    .text_size(px(11.))
                    .text_color(gpui::rgb(0xffd28a))
                    .cursor(gpui::CursorStyle::PointingHand)
                    .on_click(move |_, _, cx| state_act(|s, _| s.message = None)(cx))
                    .child(msg)
                    .into_any_element()
            } else {
                div().into_any_element()
            })
            .when(restore_panel.is_some(), |el| {
                el.child(crate::ui::restore_panel::render_restore_overlay(
                    restore_panel.as_ref().unwrap(),
                ))
            })
    }
}
