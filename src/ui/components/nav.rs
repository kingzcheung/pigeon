//! NavItem（计划 5.3）：普通 / 选中 / 禁用 + hover。
//! 从 sidebar.rs 提升为通用组件；图标与 tint 由调用方算好传入。

use gpui::{Styled, div, prelude::*};

use crate::theme::Theme;

use super::ClickCb;

#[allow(dead_code)]
pub fn nav_item(
    id: String,
    label: &str,
    icon: Option<gpui::Svg>,
    selected: bool,
    enabled: bool,
    theme: &Theme,
    on_click: Option<ClickCb>,
) -> impl IntoElement {
    let mut el = div()
        .id(id)
        .px_3()
        .py_2()
        .rounded(theme.radius_control)
        .text_size(theme.font_body)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .when_some(icon, |el, ic| el.child(ic))
                .child(label.to_string()),
        );

    if selected {
        el = el.bg(theme.bg_selected).text_color(theme.text_primary);
    } else if enabled {
        el = el
            .text_color(theme.text_secondary)
            .hover(|s| s.bg(theme.bg_hover));
    } else {
        el = el.text_color(theme.text_tertiary);
    }

    if enabled {
        el = el.cursor_pointer().on_click(move |_, _, cx| {
            if let Some(f) = on_click.as_ref() {
                f(cx);
            }
        });
    }
    el
}
