//! Badge / ProgressBar / Toast / EmptyState（计划 5.3）。
//! Toast 的 4s 自动消隐在接入真实错误流（M2）时由宿主管理；本组件只负责渲染与手动关闭回调。

use gpui::{Div, div, prelude::*, px};

use crate::theme::Theme;
use crate::ui::icons::{self, Icon};

use super::ClickCb;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeKind {
    Success,
    Warning,
    Danger,
    Neutral,
}

impl BadgeKind {
    fn color(self, theme: &Theme) -> gpui::Rgba {
        match self {
            BadgeKind::Success => theme.success,
            BadgeKind::Warning => theme.warning,
            BadgeKind::Danger => theme.danger,
            BadgeKind::Neutral => theme.text_secondary,
        }
    }
}

pub fn badge(theme: &Theme, kind: BadgeKind, label: &str) -> Div {
    let color = kind.color(theme);
    div()
        .px_2()
        .py(px(1.0))
        .rounded(theme.radius_pill)
        .bg(color.opacity(0.16))
        .text_size(theme.font_caption)
        .text_color(color)
        .child(label.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressBarState {
    Normal,
    Paused,
    Failed,
}

impl ProgressBarState {
    fn color(self, theme: &Theme) -> gpui::Rgba {
        match self {
            ProgressBarState::Normal => theme.accent,
            ProgressBarState::Paused => theme.warning,
            ProgressBarState::Failed => theme.danger,
        }
    }
}

/// 进度条。`indeterminate` 画固定比例色段表示「进行中但未知总量」；
/// `value` 取 0.0..=1.0。用 flex 比例实现百分比宽度（gpui 无百分宽度 token）。
pub fn progress_bar(
    theme: &Theme,
    state: ProgressBarState,
    value: f32,
    indeterminate: bool,
) -> Div {
    let frac = if indeterminate {
        0.4
    } else {
        value.clamp(0.0, 1.0)
    };
    let color = state.color(theme);
    div()
        .flex()
        .flex_row()
        .w_full()
        .rounded(theme.radius_pill)
        .overflow_hidden()
        .h(px(6.0))
        .bg(theme.bg_hover)
        .child(div().flex_grow(frac.max(0.02)).bg(color))
        .child(div().flex_grow((1.0 - frac).max(0.0)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

impl ToastKind {
    fn icon(self) -> Icon {
        match self {
            ToastKind::Info => Icon::Info,
            ToastKind::Success => Icon::Check,
            ToastKind::Error => Icon::Close,
        }
    }
    fn color(self, theme: &Theme) -> gpui::Rgba {
        match self {
            ToastKind::Info => theme.accent,
            ToastKind::Success => theme.success,
            ToastKind::Error => theme.danger,
        }
    }
}

/// 浮层提示条。`on_close` 传 None 则不画关闭按钮。
pub fn toast(
    id: Option<String>,
    theme: &Theme,
    kind: ToastKind,
    message: &str,
    on_close: Option<ClickCb>,
) -> Div {
    let color = kind.color(theme);
    let mut el = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .rounded(theme.radius_control)
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.border_default)
        .child(icons::icon(kind.icon(), color, 14.0))
        .child(
            div()
                .flex_grow(1.0)
                .text_size(theme.font_body)
                .text_color(theme.text_primary)
                .child(message.to_string()),
        );

    if let Some(f) = on_close {
        el = el.child(
            div()
                .id(id.unwrap_or_else(|| format!("toast-close-{message}")))
                .cursor_pointer()
                .on_click(move |_, _, cx| f(cx))
                .child(icons::icon(Icon::Close, theme.text_tertiary, 12.0)),
        );
    }
    el
}

/// 空状态：图标 + 标题 + 说明 + 主操作（计划 4.7 错误页复用）。
pub fn empty_state(
    theme: &Theme,
    icon: Icon,
    title: &str,
    desc: &str,
    primary_label: &str,
    on_click: Option<ClickCb>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .w_full()
        .py(px(48.0))
        .child(icons::icon(icon, theme.text_tertiary, 40.0))
        .child(
            div()
                .text_size(theme.font_card_title)
                .text_color(theme.text_primary)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(theme.font_body)
                .text_color(theme.text_secondary)
                .child(desc.to_string()),
        )
        .child(crate::ui::components::button::button(
            format!("empty-state-{}", title.len()),
            primary_label,
            crate::ui::components::button::ButtonVariant::Primary,
            true,
            theme,
            on_click,
        ))
}
