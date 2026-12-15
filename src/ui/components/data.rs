//! TableRow / Breadcrumb（计划 5.3）。行高 44（计划 5.1）；面包屑末项不可点。

use gpui::{Div, div, prelude::*, px};

use crate::theme::Theme;
use crate::ui::icons::{self, Icon};

use super::ClickCb;

/// 行状态：默认 / 选中 / 禁用（计划 5.3 TableRow）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Default,
    Selected,
    Disabled,
}

/// 文件/应用/传输共用行：图标 + 名称 + 右侧元信息。
pub fn table_row(
    id: String,
    icon: Icon,
    name: &str,
    meta: &str,
    state: RowState,
    theme: &Theme,
    on_click: Option<ClickCb>,
) -> impl IntoElement {
    let enabled = state != RowState::Disabled;
    let selected = state == RowState::Selected;
    let name_color = if enabled {
        theme.text_primary
    } else {
        theme.text_tertiary
    };
    let mut el = div()
        .id(id)
        .h(px(44.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .rounded(theme.radius_control)
        .child(icons::icon(icon, theme.text_tertiary, 16.0))
        .child(
            div()
                .flex_grow(1.0)
                .text_size(theme.font_body)
                .text_color(name_color)
                .child(name.to_string()),
        )
        .child(
            div()
                .text_size(theme.font_caption)
                .text_color(theme.text_tertiary)
                .child(meta.to_string()),
        );

    if selected {
        el = el.bg(theme.bg_selected);
    } else if enabled {
        el = el.hover(|s| s.bg(theme.bg_hover));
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

/// 面包屑：`crumbs` 末项为当前页不可点；其余可点回退。
pub fn breadcrumb(theme: &Theme, crumbs: &[String], on_navigate: Option<super::CrumbCb>) -> Div {
    let mut el = div().flex().flex_row().items_center().gap_1();
    for (idx, crumb) in crumbs.iter().enumerate() {
        if idx > 0 {
            el = el.child(icons::icon(Icon::ChevronRight, theme.text_tertiary, 12.0));
        }
        let last = idx + 1 == crumbs.len();
        let mut item = div()
            .id(format!("crumb-{idx}"))
            .text_size(theme.font_body)
            .child(crumb.clone());
        if last {
            item = item.text_color(theme.text_primary);
        } else if let Some(f) = on_navigate.clone() {
            item = item
                .cursor_pointer()
                .text_color(theme.text_secondary)
                .hover(|s| s.text_color(theme.text_primary))
                .on_click(move |_, _, cx| f(idx, cx));
        } else {
            item = item.text_color(theme.text_secondary);
        }
        el = el.child(item);
    }
    el
}
