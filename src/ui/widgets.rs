//! 黑色主题通用控件与全局状态动作辅助

use crate::model::Rgba;
use crate::ui::state::AppState;
use gpui::{
    App, BorrowAppContext, ElementId, IntoElement, SharedString, div, prelude::*, px, rgb,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

pub type Action = Arc<dyn Fn(&mut App) + 'static>;

static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

/// 每帧渲染开始时重置序号，保证同一控件在相邻帧获得完全相同的 `ElementId`。
/// GPUI 将鼠标按下状态（pending_mouse_down）存放在按 ElementId 索引的元素状态里，
/// 若每次 render 都生成新 ID，mousedown 后的重绘会使 mouseup 匹配不到按下记录，导致点击失效。
pub fn reset_uid_counter() {
    NEXT_ID.store(1, Ordering::Relaxed);
}

pub fn uid() -> ElementId {
    ElementId::Name(SharedString::from(format!(
        "wpc-{}",
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    )))
}

/// 固定字符串 ElementId，用于根节点、标题栏按钮等长期存在的控件。
pub fn fixed_id(name: &'static str) -> ElementId {
    ElementId::Name(SharedString::from(name))
}

pub fn act(f: impl Fn(&mut App) + 'static) -> Action {
    Arc::new(f)
}

/// 修改全局 AppState 并立即刷新窗口
pub fn state_act(f: impl Fn(&mut AppState, &mut App) + 'static) -> Action {
    act(move |cx| {
        cx.update_global(|state: &mut AppState, cx: &mut App| {
            f(state, cx);
        });
        cx.refresh_windows();
    })
}

/// 带错误提示的状态修改动作
pub fn state_act_err(f: impl Fn(&mut AppState) -> anyhow::Result<()> + 'static) -> Action {
    act(move |cx| {
        let result = cx.update_global(|state: &mut AppState, _| f(state));
        cx.update_global(|state: &mut AppState, _| match result {
            Err(e) => state.notify_msg(format!("{e:#}")),
            Ok(()) => state.message = None,
        });
        cx.refresh_windows();
    })
}

/// 执行可能失败的状态操作：成功时保留操作内部设置的提示消息，失败时在底部消息条显示错误
pub fn state_result(f: impl Fn(&mut AppState) -> anyhow::Result<()> + 'static) -> Action {
    act(move |cx| {
        let result = cx.update_global(|state: &mut AppState, _| f(state));
        if let Err(e) = result {
            cx.update_global(|state: &mut AppState, _| state.notify_msg(format!("{e:#}")));
        }
        cx.refresh_windows();
    })
}

/// 应用当前方案到桌面壁纸（可先切换选中项）；成功/失败均在底部消息条反馈
pub fn state_apply(idx: Option<usize>) -> Action {
    act(move |cx| {
        let result = cx.update_global(|state: &mut AppState, _| {
            if let Some(i) = idx {
                state.cur_index = Some(i);
            }
            state.apply_current()
        });
        if let Err(e) = result {
            cx.update_global(|state: &mut AppState, _| state.notify_msg(format!("{e:#}")));
        }
        cx.refresh_windows();
    })
}

/// 用于弹出模态对话框（文件/字体/颜色选择）或执行可能阻塞/耗时操作的动作。
/// 闭包在 `update_global` 之外执行：模态对话框会启动嵌套 Windows 消息循环并触发本窗口重绘，
/// 若闭包处于 global lease 期间，租出的 `AppState` 不在全局表中，重绘/读取时会直接 panic。
pub fn ui_task_err(f: impl Fn(&mut App) -> anyhow::Result<()> + 'static) -> Action {
    act(move |cx| {
        let result = f(cx);
        cx.update_global(|state: &mut AppState, _| match result {
            Err(e) => state.notify_msg(format!("{e:#}")),
            Ok(()) => {}
        });
        cx.refresh_windows();
    })
}

pub fn button(label: impl IntoElement, on_click: Action) -> gpui::Stateful<gpui::Div> {
    div()
        .id(uid())
        .flex()
        .h(px(28.))
        .min_w(px(38.))
        .px(px(10.))
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .bg(rgb(0x2d2d2d))
        .hover(|s| s.bg(rgb(0x3f3f3f)))
        .text_size(px(12.))
        .text_color(rgb(0xffffff))
        .whitespace_nowrap()
        .cursor(gpui::CursorStyle::PointingHand)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            on_click(cx);
        })
        .child(label)
}

pub fn primary_button(label: impl IntoElement, on_click: Action) -> impl IntoElement {
    div()
        .id(uid())
        .flex()
        .h(px(28.))
        .min_w(px(72.))
        .px(px(12.))
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .bg(rgb(0x4a6fa5))
        .hover(|s| s.bg(rgb(0x5b82bd)))
        .text_size(px(12.))
        .text_color(rgb(0xffffff))
        .cursor(gpui::CursorStyle::PointingHand)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            on_click(cx);
        })
        .child(label)
}

pub fn icon_button(label: impl IntoElement, on_click: Action) -> impl IntoElement {
    div()
        .id(uid())
        .flex()
        .w(px(28.))
        .h(px(26.))
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .bg(rgb(0x353535))
        .hover(|s| s.bg(rgb(0x4d4d4d)))
        .text_size(px(12.))
        .text_color(rgb(0xffffff))
        .cursor(gpui::CursorStyle::PointingHand)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            on_click(cx);
        })
        .child(label)
}

pub fn checkbox(checked: bool, label: impl IntoElement, on_click: Action) -> impl IntoElement {
    div()
        .id(uid())
        .flex()
        .items_center()
        .gap(px(6.))
        .min_h(px(26.))
        .text_size(px(12.))
        .text_color(rgb(0xffffff))
        .cursor(gpui::CursorStyle::PointingHand)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            on_click(cx);
        })
        .child(
            div()
                .w(px(16.))
                .h(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .border(px(1.))
                .border_color(rgb(0x999999))
                .rounded(px(3.))
                .bg(if checked { rgb(0x4a90d9) } else { rgb(0x1a1a1a) })
                .child(if checked { "✓" } else { "" }),
        )
        .child(label)
}

pub fn section(title: impl IntoElement) -> impl IntoElement {
    div()
        .w_full()
        .py(px(5.))
        .px(px(8.))
        .bg(rgb(0x1f1f1f))
        .text_size(px(12.))
        .text_color(gpui::rgb(0xdcdcdc))
        .child(title)
}

pub fn row(label: impl IntoElement, child: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .min_h(px(30.))
        .text_size(px(12.))
        .text_color(gpui::rgb(0xc8c8c8))
        .child(div().w(px(66.)).flex_shrink_0().child(label))
        .child(child)
}

pub fn hint(text: impl IntoElement) -> impl IntoElement {
    div().text_size(px(11.)).text_color(gpui::rgb(0xa8a8a8)).child(text)
}

pub fn color_swatch(color: Rgba, on_click: Action) -> impl IntoElement {
    div()
        .id(uid())
        .w(px(30.))
        .h(px(22.))
        .rounded(px(3.))
        .border(px(1.))
        .border_color(rgb(0x999999))
        .bg(gpui::rgb(color.hex()))
        .cursor(gpui::CursorStyle::PointingHand)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            on_click(cx);
        })
}

pub fn tab_button(id: &'static str, label: impl IntoElement, active: bool, on_click: Action) -> impl IntoElement {
    div()
        .id(fixed_id(id))
        .flex()
        .flex_1()
        .h(if active { px(28.) } else { px(26.) })
        .px(px(10.))
        .items_center()
        .justify_center()
        .rounded_t(px(4.))
        .bg(if active { rgb(0xf0f0f0) } else { rgb(0x202020) })
        .hover(|s| if active { s.bg(rgb(0xffffff)) } else { s.bg(rgb(0x303030)) })
        .text_size(px(13.))
        .text_color(if active { rgb(0x111111) } else { rgb(0xffffff) })
        .whitespace_nowrap()
        .cursor(gpui::CursorStyle::PointingHand)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            on_click(cx);
        })
        .child(label)
}
