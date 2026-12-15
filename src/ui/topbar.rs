//! 顶栏：页标题、面包屑插槽、操作区（M1-4）。
//! 计划 5.1：高 56px；透明标题栏的红绿灯落在侧栏顶部，顶栏只覆盖内容区，无碰撞。
//! 面包屑插槽在 M3-4 接文件页导航栈（Crumb），当前为空结构占位。

use gpui::{Div, Entity, div, prelude::*, px};

use crate::state::{AppState, Page};
use crate::theme::Theme;
use crate::ui::components::button::{ButtonVariant, button};
use crate::ui::components::data;
use crate::ui::icons;

/// 顶栏高度（计划 5.1：56px）。
pub const HEIGHT: f32 = 56.0;

pub fn topbar(this: Entity<crate::ui::RootView>, theme: &Theme, state: &AppState) -> Div {
    // 文件页：返回/刷新是真按钮（用户指定放顶部）；其余页保持标签式动作。
    let mut actions: Vec<gpui::AnyElement> = Vec::new();
    if state.page == Page::Files {
        let this_up = this.clone();
        actions.push(
            button(
                "topbar-upload".to_string(),
                "上传",
                ButtonVariant::Secondary,
                !state.nav.loading,
                theme,
                Some(Box::new(move |cx: &mut gpui::App| {
                    this_up.update(cx, |view, cx| view.start_upload_pick(cx));
                })),
            )
            .into_any_element(),
        );
        let this_back = this.clone();
        actions.push(
            button(
                "topbar-back".to_string(),
                "返回",
                ButtonVariant::Secondary,
                state.nav.crumbs.len() > 1,
                theme,
                Some(Box::new(move |cx: &mut gpui::App| {
                    this_back.update(cx, |view, cx| view.nav_up(cx));
                })),
            )
            .into_any_element(),
        );
        let this_refresh = this.clone();
        actions.push(
            button(
                "topbar-refresh".to_string(),
                "刷新",
                ButtonVariant::Secondary,
                !state.nav.loading,
                theme,
                Some(Box::new(move |cx: &mut gpui::App| {
                    this_refresh.update(cx, |view, cx| view.load_dir(cx));
                })),
            )
            .into_any_element(),
        );
    } else {
        for label in Page::topbar_actions(state.page) {
            let this = this.clone();
            let label = label.to_string();
            actions.push(
                div()
                    .id(format!("action-{label}"))
                    .px_3()
                    .py_1()
                    .rounded(theme.radius_control)
                    .cursor_pointer()
                    .text_size(theme.font_body)
                    .text_color(theme.text_secondary)
                    .on_click({
                        let label = label.clone();
                        move |_, _, cx| {
                            this.update(cx, |view, cx| view.trigger_action(label.clone(), cx));
                        }
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .when_some(icons::for_action(state.page, &label), |el, ic| {
                                el.child(icons::icon(ic, theme.text_secondary, 14.0))
                            })
                            .child(label),
                    )
                    .into_any_element(),
            );
        }
    }

    div()
        .h(px(HEIGHT))
        .flex_shrink_0()
        .px_6()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .border_b_1()
        .border_color(theme.border_default)
        // 页标题
        .child(
            div()
                .text_size(theme.font_page_title)
                .font_weight(theme.weight_page_title)
                .text_color(theme.text_primary)
                .child(state.page.label()),
        )
        // 面包屑插槽：文件页接导航栈（末级不可点、可点回退）
        .child(if state.page == Page::Files {
            let names: Vec<String> = state.nav.crumbs.iter().map(|c| c.name.clone()).collect();
            let this_crumb = this.clone();
            data::breadcrumb(
                theme,
                &names,
                Some(std::rc::Rc::new(move |idx: usize, cx: &mut gpui::App| {
                    this_crumb.update(cx, |view, cx| view.nav_to(idx, cx));
                })),
            )
        } else {
            div()
        })
        // 操作区靠右
        .child(div().flex_1())
        .child(div().flex().flex_row().gap_2().children(actions))
}
