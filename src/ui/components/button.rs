//! Button / IconButton（计划 5.3）：变体 primary/secondary/ghost/danger；
//! 状态 default/hover/active/disabled；loading 以「禁用外观 + 文案」简化表达（动画留 M1-7 走查时补）。

use gpui::{div, prelude::*, px};

use crate::theme::Theme;
use crate::ui::icons::{self, Icon};

use super::ClickCb;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// 按钮。`enabled=false` 呈现禁用态；loading 请由调用方改文案并传 enabled=false。
pub fn button(
    id: String,
    label: &str,
    variant: ButtonVariant,
    enabled: bool,
    theme: &Theme,
    on_click: Option<ClickCb>,
) -> impl IntoElement {
    let mut el = div()
        .id(id)
        .px_4()
        .py_2()
        .rounded(theme.radius_control)
        .text_size(theme.font_body)
        .child(label.to_string());

    el = match variant {
        ButtonVariant::Primary => el
            .bg(theme.accent)
            .text_color(theme.on_accent)
            .hover(|s| s.opacity(0.85))
            .active(|s| s.opacity(0.7)),
        ButtonVariant::Secondary => el
            .border_1()
            .border_color(theme.border_strong)
            .text_color(theme.text_primary)
            .hover(|s| s.bg(theme.bg_hover))
            .active(|s| s.bg(theme.bg_selected)),
        ButtonVariant::Ghost => el
            .text_color(theme.text_secondary)
            .hover(|s| s.bg(theme.bg_hover))
            .active(|s| s.bg(theme.bg_selected)),
        ButtonVariant::Danger => el
            .bg(theme.danger)
            .text_color(theme.on_accent)
            .hover(|s| s.opacity(0.85))
            .active(|s| s.opacity(0.7)),
    };

    if enabled {
        el = el.cursor_pointer().on_click(move |_, _, cx| {
            if let Some(f) = on_click.as_ref() {
                f(cx);
            }
        });
    } else {
        // 禁用态：透明底 + 弱色 + 不响应点击
        el = el
            .bg(gpui::transparent_black())
            .text_color(theme.text_tertiary);
    }
    el
}

/// 图标按钮：`size_px` 为控件边长（24 / 32，计划 5.3）。
pub fn icon_button(
    id: String,
    icon: Icon,
    size_px: f32,
    enabled: bool,
    theme: &Theme,
    on_click: Option<ClickCb>,
) -> impl IntoElement {
    let tint = if enabled {
        theme.text_secondary
    } else {
        theme.text_tertiary
    };
    let mut el = div()
        .id(id)
        .w(px(size_px))
        .h(px(size_px))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.radius_control)
        .child(icons::icon(icon, tint, (size_px * 0.62).max(12.0)))
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(|s| s.bg(theme.bg_hover))
                .active(|s| s.bg(theme.bg_selected))
        });

    if enabled {
        el = el.on_click(move |_, _, cx| {
            if let Some(f) = on_click.as_ref() {
                f(cx);
            }
        });
    }
    el
}
