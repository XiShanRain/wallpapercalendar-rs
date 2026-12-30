//! 「还原壁纸」确认面板：以覆盖层形式展示备份的原始壁纸缩略图、来源与时间，确认后再还原。

use crate::ui::state::{RestorePanelItem, RestorePanelState};
use crate::ui::widgets::{button, primary_button, state_act};
use gpui::{ObjectFit, div, img, prelude::*, px, rgb, rgba, white};

fn render_entry(item: &RestorePanelItem) -> impl IntoElement {
    let thumb_el = match (&item.thumb, item.available, item.thumb_pending) {
        (Some(t), true, _) => img(t.clone())
            .w_full()
            .h(px(108.))
            .rounded(px(4.))
            .border(px(1.))
            .border_color(rgb(0x3a3a3a))
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        (_, true, true) => div()
            .w_full()
            .h(px(72.))
            .rounded(px(4.))
            .border(px(1.))
            .border_color(rgb(0x3a3a3a))
            .bg(rgb(0x202020))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(11.))
            .text_color(rgb(0xa8a8a8))
            .child("缩略图生成中…")
            .into_any_element(),
        _ => div()
            .w_full()
            .h(px(72.))
            .rounded(px(4.))
            .border(px(1.))
            .border_color(rgb(0x553333))
            .bg(rgb(0x241818))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .text_color(rgb(0xd09090))
            .child("原始壁纸文件不可用")
            .into_any_element(),
    };

    let meta = if item.dimensions.is_empty() {
        item.file_name.clone()
    } else {
        format!("{} · {}", item.dimensions, item.file_name)
    };

    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .w_full()
        .p(px(6.))
        .mb(px(6.))
        .rounded(px(6.))
        .bg(rgb(0x252525))
        .border(px(1.))
        .border_color(rgb(0x333333))
        .child(thumb_el)
        .child(div().text_size(px(12.)).text_color(white()).whitespace_nowrap().overflow_hidden().child(item.label.clone()))
        .child(div().text_size(px(10.)).text_color(rgb(0xc0c0c0)).whitespace_nowrap().overflow_hidden().child(meta))
        .child(
            div()
                .text_size(px(9.))
                .text_color(rgb(0x8a8a8a))
                .whitespace_nowrap()
                .overflow_hidden()
                .child(format!("原始路径：{}", item.source_path)),
        )
        .when(!item.available, |el| {
            el.child(div().text_size(px(10.)).text_color(rgb(0xe08080)).child("⚠ 原文件与备份快照均已丢失，无法还原此显示器"))
        })
}

fn render_card(panel: &RestorePanelState) -> impl IntoElement {
    let has_backup = !panel.items.is_empty();
    let mut card = div()
        .flex()
        .flex_col()
        .w_full()
        .max_w(px(336.))
        .max_h(px(560.))
        .rounded(px(10.))
        .bg(rgb(0x1b1b1b))
        .border(px(1.))
        .border_color(rgb(0x4a4a4a))
        .overflow_hidden()
        .text_color(white())
        // 标题栏
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .px(px(12.))
                .py(px(9.))
                .bg(rgb(0x242424))
                .child(div().text_size(px(14.)).text_color(white()).child("还原原始壁纸"))
                .child(button("×", state_act(|s, _| s.close_restore_panel()))),
        );

    if !has_backup {
        return card
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(14.))
                    .text_size(px(12.))
                    .text_color(rgb(0xd0d0d0))
                    .child("还没有原始壁纸备份。")
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(0xa8a8a8))
                            .child("首次点击「应用到桌面」时，程序会自动把当时的各显示器壁纸连同文件快照备份下来，之后可在这里预览并一键还原。"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .pt(px(4.))
                            .child(primary_button("打开系统背景设置", state_act(|s, _| s.open_windows_background_settings())))
                            .child(button("关闭", state_act(|s, _| s.close_restore_panel()))),
                    ),
            );
    }

    let count = panel.items.len();
    let time_text = if panel.backup_time.is_empty() {
        "备份时间：未知（旧版备份）".to_string()
    } else {
        format!("备份时间：{}", panel.backup_time)
    };
    let mut list = div()
        .id(crate::ui::widgets::fixed_id("wpc-restore-list"))
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .overflow_y_scroll()
        .w_full();
    for item in &panel.items {
        list = list.child(render_entry(item));
    }

    card = card
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .px(px(12.))
                .pt(px(8.))
                .pb(px(4.))
                .child(div().text_size(px(11.)).text_color(rgb(0xe0e0e0)).child(time_text))
                .child(div().text_size(px(10.)).text_color(rgb(0x9a9a9a)).child(format!(
                    "将还原以下 {count} 个显示器的壁纸（备份时自动保存了文件快照）："
                ))),
        )
        .child(div().flex_1().min_h(px(0.)).px(px(10.)).pt(px(4.)).child(list))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .px(px(12.))
                .py(px(10.))
                .bg(rgb(0x202020))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(primary_button("还原此壁纸", state_act(|s, _| s.confirm_restore_original_wallpaper_async())))
                        .child(button("取消", state_act(|s, _| s.close_restore_panel()))),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgb(0x9a9a9a))
                        .child("确认后结束桌面预览，并把上面各显示器的原始壁纸恢复到桌面。"),
                ),
        );
    card
}

/// 覆盖整个窗口的半透明遮罩 + 居中确认卡片
pub fn render_restore_overlay(panel: &RestorePanelState) -> impl IntoElement {
    div()
        .id(crate::ui::widgets::fixed_id("wpc-restore-overlay"))
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .p(px(10.))
        .bg(rgba(0x000000cc))
        .occlude()
        .child(render_card(panel))
}
