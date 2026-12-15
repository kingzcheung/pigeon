//! Card / StatCard（计划 5.3）：Card 普通/可点击/强调；StatCard 大数字 + 单位 + 说明，缺值「—」。

use gpui::{Div, IntoElement, div, prelude::*};

use crate::theme::Theme;

/// 卡片容器。`clickable` 加 hover 反馈，`emphasis` 换强调描边（概览页活动卡片）。
pub fn card(theme: &Theme, clickable: bool, emphasis: bool, content: impl IntoElement) -> Div {
    let mut el = div()
        .bg(theme.bg_card)
        .rounded(theme.radius_card)
        .border_1()
        .border_color(if emphasis {
            theme.accent
        } else {
            theme.border_default
        })
        .p_4()
        .child(content);

    if clickable {
        el = el
            .cursor_pointer()
            .hover(|s| s.border_color(theme.border_strong).bg(theme.bg_hover));
    }
    el
}

/// 统计卡：value 缺值传 "—"（计划 3.3：不可用显示「—」而非 0）。
pub fn stat_card(theme: &Theme, value: &str, unit: &str, caption: &str) -> Div {
    div()
        .bg(theme.bg_card)
        .rounded(theme.radius_card)
        .border_1()
        .border_color(theme.border_default)
        .p_4()
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .gap_1()
                .child(
                    div()
                        .text_size(theme.font_page_title)
                        .text_color(theme.text_primary)
                        .child(value.to_string()),
                )
                .child(
                    div()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_secondary)
                        .child(unit.to_string()),
                ),
        )
        .child(
            div()
                .mt_2()
                .text_size(theme.font_caption)
                .text_color(theme.text_secondary)
                .child(caption.to_string()),
        )
}
