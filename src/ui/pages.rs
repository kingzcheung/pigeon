//! 页面主体（M1-6 路由容器化）：容器（内边距/滚动/调试行）由 `RootView::content` 统一提供，
//! 本模块只产出页内元素，切页仅替换子树，避免容器重排抖动。

use gpui::{AnyElement, Context, Div, Entity, div, prelude::*};

use crate::state::{AppState, Page};
use crate::theme::{Theme, ThemeMode};
use crate::ui::RootView;
use crate::ui::components::{button::ButtonVariant, cards};

/// 按当前路由产出页内元素。
pub fn page_body(
    state: &AppState,
    this: Entity<RootView>,
    theme: &Theme,
    cw: f32,
    cx: &mut Context<RootView>,
    apps_search: &Option<gpui::Entity<crate::ui::components::text_input::TextInput>>,
    logs_search: &Option<gpui::Entity<crate::ui::components::text_input::TextInput>>,
) -> AnyElement {
    match state.page {
        Page::Settings => settings(state, this, theme).into_any_element(),
        Page::Overview => crate::ui::overview::page(state, this, theme).into_any_element(),
        Page::Files => crate::ui::files::page(state, this, theme, cw, cx).into_any_element(),
        Page::Apps => {
            crate::ui::apps::page(state, this, theme, cw, cx, apps_search).into_any_element()
        }
        Page::Logs => {
            crate::ui::logs::page(state, this, theme, cw, cx, logs_search).into_any_element()
        }
    }
}

/// 设置页：外观主题三态（M1-2 的临时胶囊在此落地为正式入口）+ 写盘错误提示。
fn settings(state: &AppState, this: Entity<RootView>, theme: &Theme) -> Div {
    let modes = ThemeMode::ALL.into_iter().map(|mode| {
        let selected = state.theme_mode == mode;
        let this = this.clone();
        crate::ui::components::button::button(
            format!("theme-{}", mode.as_str()),
            mode.label(),
            if selected {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            true,
            theme,
            Some(Box::new(move |cx| {
                this.update(cx, |view, cx| view.set_mode(mode, cx));
            })),
        )
    });

    let mut body = div()
        .flex()
        .flex_col()
        .items_start()
        .gap_3()
        .child(
            div()
                .text_size(theme.font_card_title)
                .text_color(theme.text_primary)
                .child("外观"),
        )
        .child(
            div()
                .text_size(theme.font_body)
                .text_color(theme.text_secondary)
                .child("浅色/深色跟随系统或手动指定；切换后写入本地配置，下次启动保持。"),
        )
        .child(div().flex().flex_row().gap_2().children(modes));

    if let Some(err) = &state.save_error {
        body = body.child(
            div()
                .text_size(theme.font_caption)
                .text_color(theme.danger)
                .child(format!(
                    "主题保存失败：{err}。现在做什么：检查磁盘与目录权限后重试切换。"
                )),
        );
    }

    let appearance_card = cards::card(theme, false, false, body).w_full();

    // 连接：hdc 路径覆盖（M4-5）。
    let hdc_value = state
        .hdc_override
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "自动探测（未设置）".to_string());
    let this_pick_hdc = this.clone();
    let this_reset_hdc = this.clone();
    let conn_card = cards::card(
        theme,
        false,
        false,
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(
                div()
                    .text_size(theme.font_card_title)
                    .text_color(theme.text_primary)
                    .child("连接"),
            )
            .child(
                div()
                    .text_size(theme.font_body)
                    .text_color(theme.text_secondary)
                    .child("hdc 通道可执行文件路径；设置覆盖后优先于自动探测，修改即时生效。"),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .w_full()
                    .child(
                        div()
                            .flex_grow(1.0)
                            .text_ellipsis()
                            .text_size(theme.font_body)
                            .text_color(theme.text_primary)
                            .child(hdc_value),
                    )
                    .child(crate::ui::components::button::button(
                        "hdc-pick".to_string(),
                        "更改…",
                        ButtonVariant::Secondary,
                        true,
                        theme,
                        Some(Box::new(move |cx: &mut gpui::App| {
                            this_pick_hdc.update(cx, |view, cx| view.pick_hdc(cx));
                        })),
                    ))
                    .child(crate::ui::components::button::button(
                        "hdc-reset".to_string(),
                        "恢复自动探测",
                        ButtonVariant::Secondary,
                        true,
                        theme,
                        Some(Box::new(move |cx: &mut gpui::App| {
                            this_reset_hdc.update(cx, |view, cx| view.reset_hdc(cx));
                        })),
                    )),
            ),
    )
    .w_full();

    // 传输：下载目录（M4-5 显式入口；M3-6 已有记住逻辑）。
    let dl_value = state
        .download_dir
        .clone()
        .unwrap_or_else(|| "未设置（首次下载时再选）".to_string());
    let this_pick_dl = this.clone();
    let transfer_card = cards::card(
        theme,
        false,
        false,
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(
                div()
                    .text_size(theme.font_card_title)
                    .text_color(theme.text_primary)
                    .child("传输"),
            )
            .child(
                div()
                    .text_size(theme.font_body)
                    .text_color(theme.text_secondary)
                    .child("下载文件的默认落盘目录；修改即时生效并写盘。"),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .w_full()
                    .child(
                        div()
                            .flex_grow(1.0)
                            .text_ellipsis()
                            .text_size(theme.font_body)
                            .text_color(theme.text_primary)
                            .child(dl_value),
                    )
                    .child(crate::ui::components::button::button(
                        "dl-pick".to_string(),
                        "更改…",
                        ButtonVariant::Secondary,
                        true,
                        theme,
                        Some(Box::new(move |cx: &mut gpui::App| {
                            this_pick_dl.update(cx, |view, cx| view.pick_download_dir(cx));
                        })),
                    )),
            ),
    )
    .w_full();

    // 关于：版本 + 定位 + 第三方署名。
    let about_card = cards::card(
        theme,
        false,
        false,
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .child(
                div()
                    .text_size(theme.font_card_title)
                    .text_color(theme.text_primary)
                    .child(format!("关于 · v{}", env!("CARGO_PKG_VERSION"))),
            )
            .child(
                div()
                    .text_size(theme.font_body)
                    .text_color(theme.text_secondary)
                    .child("斑鸠助手：macOS 上的鸿蒙设备桌面客户端，文件传输 + 开发者小工具。"),
            )
            .child(
                div()
                    .text_size(theme.font_caption)
                    .text_color(theme.text_tertiary)
                    .child("图标 Lucide（ISC）；内联输入组件移植自 gpui examples（Apache-2.0）。"),
            ),
    )
    .w_full();

    div()
        .flex()
        .flex_col()
        .items_start()
        .gap_3()
        .w_full()
        .child(conn_card)
        .child(transfer_card)
        .child(appearance_card)
        .child(about_card)
}
