//! M4-2 应用页：搜索 + 统计 + bundle 名列表（真机 `bm dump -a` 数据）。
//! 搜索框实时过滤（TextInput 按键 notify → observer）；错误三句式不写「读取失败」。

use gpui::{Context, Entity, div, prelude::*, px};

use crate::state::AppState;
use crate::theme::Theme;
use crate::ui::RootView;
use crate::ui::components::button::{ButtonVariant, button, icon_button};
use crate::ui::icons::Icon;

pub fn page(
    state: &AppState,
    this: Entity<RootView>,
    theme: &Theme,
    _cw: f32,
    cx: &mut Context<RootView>,
    search: &Option<gpui::Entity<crate::ui::components::text_input::TextInput>>,
) -> impl gpui::IntoElement {
    let filter = state.apps.filter.to_lowercase();
    let entries: Vec<String> = if filter.is_empty() {
        state.apps.entries.clone()
    } else {
        state
            .apps
            .entries
            .iter()
            .filter(|name| {
                name.to_lowercase().contains(&filter)
                    || crate::appnames::display_name(name)
                        .is_some_and(|d| d.to_lowercase().contains(&filter))
            })
            .cloned()
            .collect()
    };

    let this_install = this.clone();
    let install_btn = button(
        "apps-install".to_string(),
        "安装 hap",
        ButtonVariant::Secondary,
        !state.install.loading,
        theme,
        Some(Box::new(move |cx: &mut gpui::App| {
            this_install.update(cx, |view, cx| view.install_hap(cx));
        })),
    );

    let this_refresh = this.clone();
    let refresh = icon_button(
        "apps-refresh".to_string(),
        Icon::Refresh,
        16.0,
        !state.apps.loading,
        theme,
        Some(Box::new(move |cx: &mut gpui::App| {
            this_refresh.update(cx, |view, cx| view.load_apps(cx));
        })),
    );

    let stat = if state.apps.loading {
        "读取中…".to_string()
    } else if let Some(err) = &state.apps.error {
        err.clone()
    } else {
        format!("共 {} 个应用", state.apps.entries.len())
    };

    // uniform_list 靠 flex_grow 撑高：列必须 h_full，否则列表高度 0。
    let mut col = div().flex().flex_col().gap_3().w_full().h_full().child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .child(div().w(px(320.0)).child(match search.clone() {
                Some(input) => div().child(input),
                None => div(),
            }))
            .child(
                div()
                    .flex_grow(1.0)
                    .text_size(theme.font_caption)
                    .text_color(if state.apps.error.is_some() {
                        theme.danger
                    } else {
                        theme.text_tertiary
                    })
                    .child(stat),
            )
            .child(div().flex_shrink_0().child(install_btn))
            .child(div().flex_shrink_0().child(refresh)),
    );

    // 安装/卸载结果行 + 卸载二次确认（M4-3）。
    if let Some(msg) = &state.install.message {
        col = col.child(
            div()
                .text_size(theme.font_body)
                .text_color(if state.install.ok {
                    theme.success
                } else {
                    theme.danger
                })
                .child(msg.clone()),
        );
    } else if state.install.loading {
        col = col.child(
            div()
                .text_size(theme.font_body)
                .text_color(theme.text_tertiary)
                .child("执行中…"),
        );
    }
    if let Some(bundle) = &state.uninstall_confirm {
        let this_confirm = this.clone();
        let this_cancel = this.clone();
        col = col.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .text_size(theme.font_body)
                        .text_color(theme.text_primary)
                        .child(format!("确认卸载 {bundle}？应用数据将一并删除。")),
                )
                .child(button(
                    "uninstall-confirm".to_string(),
                    "确认卸载",
                    ButtonVariant::Danger,
                    true,
                    theme,
                    Some(Box::new(move |cx: &mut gpui::App| {
                        this_confirm.update(cx, |view, cx| view.confirm_uninstall(cx));
                    })),
                ))
                .child(button(
                    "uninstall-cancel".to_string(),
                    "取消",
                    ButtonVariant::Secondary,
                    true,
                    theme,
                    Some(Box::new(move |cx: &mut gpui::App| {
                        this_cancel.update(cx, |view, cx| {
                            view.state.uninstall_confirm = None;
                            cx.notify();
                        });
                    })),
                )),
        );
    }

    if state.apps.loading {
        col = col.child(
            div()
                .text_size(theme.font_body)
                .text_color(theme.text_tertiary)
                .child("读取应用列表中…"),
        );
    } else if state.apps.error.is_none() && entries.is_empty() {
        col = col.child(
            div()
                .text_size(theme.font_body)
                .text_color(theme.text_tertiary)
                .child(if state.apps.entries.is_empty() {
                    "没有应用数据：先连接设备，或点「刷新」重新读取。"
                } else {
                    "没有匹配的应用：换个关键词试试。"
                }),
        );
    } else if state.apps.error.is_none() {
        let count = entries.len();
        col = col.child(
            gpui::uniform_list("app-list", count, {
                let rows_src = entries.clone();
                let theme_val = *theme; // Theme 是 Copy，按值进 'static 闭包
                let rows_this = this.clone();
                cx.processor(move |_this, range, _window, _cx| {
                    let mut rows: Vec<gpui::AnyElement> = Vec::new();
                    for ix in range {
                        let name = rows_src.get(ix).cloned();
                        if let Some(name) = name {
                            rows.push(app_row(name, ix, theme_val, &rows_this).into_any_element());
                        }
                    }
                    rows
                })
            })
            .flex_grow(1.0)
            .w_full(),
        );
    }
    col.into_any_element()
}

fn app_row(
    name: String,
    idx: usize,
    theme: Theme,
    this: &Entity<RootView>,
) -> impl gpui::IntoElement {
    div()
        .id(format!("app-row-{idx}"))
        .w_full()
        .h(px(40.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .rounded(theme.radius_control)
        .hover(|s| s.bg(theme.bg_hover))
        .child(gpui::div().child(crate::ui::icons::icon(
            Icon::Apps,
            theme.text_tertiary,
            16.0,
        )))
        .child(
            div()
                .flex_grow(1.0)
                .flex()
                .flex_col()
                .justify_center()
                .child(
                    div()
                        .text_ellipsis()
                        .text_size(theme.font_body)
                        .text_color(theme.text_primary)
                        .child(
                            crate::appnames::display_name(&name)
                                .unwrap_or(name.as_str())
                                .to_string(),
                        ),
                )
                // 有映射才显副行：bundle 名是真实标识，映射名是展示名，两者不混。
                .when_some(crate::appnames::display_name(&name), |el, _cn| {
                    el.child(
                        div()
                            .text_ellipsis()
                            .text_size(theme.font_caption)
                            .text_color(theme.text_tertiary)
                            .child(name.clone()),
                    )
                }),
        )
        // 行内卸载（M4-3）：二次确认在页头面板里做。
        .child(icon_button(
            format!("app-uninstall-{idx}"),
            Icon::Trash,
            14.0,
            true,
            &theme,
            Some(Box::new({
                let this = this.clone();
                let name = name.clone();
                move |cx: &mut gpui::App| {
                    this.update(cx, |view, cx| {
                        view.state.uninstall_confirm = Some(name.clone());
                        cx.notify();
                    });
                }
            })),
        ))
        .into_any_element()
}
