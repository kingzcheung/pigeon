//! Switch / Select（计划 5.3）。Select 仅壳（值 + 下拉箭头）；下拉菜单在 M4-5 接设置项时实现。

use gpui::{Div, IntoElement, div, prelude::*, px};

use crate::theme::Theme;
use crate::ui::icons::{self, Icon};

/// 开关。`on` 为当前状态；点击回调收到翻转后的新值。
pub fn switch(
    id: String,
    on: bool,
    enabled: bool,
    theme: &Theme,
    on_toggle: Option<super::ToggleCb>,
) -> impl IntoElement {
    let mut el = div()
        .id(id)
        .w(px(36.0))
        .h(px(20.0))
        .rounded(theme.radius_pill)
        .px(px(2.0))
        .flex()
        .items_center()
        .when(on, |el| el.bg(theme.accent).justify_end())
        .when(!on, |el| {
            el.bg(theme.bg_hover)
                .border_1()
                .border_color(theme.border_strong)
                .justify_start()
        })
        .child(
            div()
                .w(px(16.0))
                .h(px(16.0))
                .rounded(theme.radius_pill)
                .bg(theme.on_accent),
        );

    if enabled {
        el = el.cursor_pointer().on_click(move |_, _, cx| {
            if let Some(f) = on_toggle.as_ref() {
                f(!on, cx);
            }
        });
    } else {
        el = el.opacity(0.4);
    }
    el
}

/// 下拉选择壳：显示当前值 + chevron-down；禁用态弱色。
pub fn select(theme: &Theme, label: &str, enabled: bool) -> Div {
    let mut el = div()
        .px_3()
        .py_2()
        .rounded(theme.radius_control)
        .border_1()
        .border_color(theme.border_default)
        .bg(theme.bg_card)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .text_size(theme.font_body)
        .text_color(if enabled {
            theme.text_primary
        } else {
            theme.text_tertiary
        })
        .child(label.to_string())
        .child(icons::icon(Icon::ChevronDown, theme.text_tertiary, 14.0));
    if enabled {
        el = el.cursor_pointer();
    } else {
        el = el.opacity(0.6);
    }
    el
}
