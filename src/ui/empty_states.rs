//! 错误引导空状态（M2-5）：探针每一类错误都给三句式指引 + 可复制命令。
//! 三句式文案复用 `HdcError::Display`，这里只补标题与命令。

use gpui::{ClipboardItem, Entity, div, prelude::*};

use crate::hdc::{HdcError, paths};
use crate::state::AppState;
use crate::theme::Theme;
use crate::ui::RootView;
use crate::ui::components::button::ButtonVariant;
use crate::ui::components::{button, cards};
use crate::ui::icons::{self, Icon};

/// 空状态页主体：图标 + 标题 + 三句式 + 命令复制 + 重新检测。
pub fn page(state: &AppState, this: Entity<RootView>, theme: &Theme) -> impl IntoElement {
    let err = state.probe_error.as_ref();
    let (icon, title, cmd) = match err.map(|e| e.kind()) {
        None => (Icon::Folder, "未检测到设备", "hdc list targets"),
        Some("unauthorized") => (Icon::Info, "手机未授权", "hdc kill"),
        Some("version-mismatch") => (Icon::Info, "版本不匹配", "hdc kill"),
        Some("binary-not-found") => (
            Icon::Info,
            "未找到 hdc",
            // 复制 DevEco 默认路径，方便用户核对/粘贴
            paths::DEVECO_DEFAULT,
        ),
        Some(_) => (Icon::Info, "hdc 命令异常", "hdc kill"),
    };
    // 三句式正文：有错误用真实错误，启动首轮未探测完用 NoDevice 口径兜底
    let detail = err.cloned().unwrap_or(HdcError::NoDevice);

    let copy_cb = {
        let cmd = cmd.to_string();
        let this = this.clone();
        Box::new(move |cx: &mut gpui::App| {
            cx.write_to_clipboard(ClipboardItem::new_string(cmd.clone()));
            this.update(cx, |view, cx| {
                view.last_action = Some("命令已复制到剪贴板".to_string());
                cx.notify();
            });
        })
    };

    cards::card(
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
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(icons::icon(icon, theme.text_tertiary, 20.0))
                    .child(
                        div()
                            .text_size(theme.font_card_title)
                            .text_color(theme.text_primary)
                            .child(title.to_string()),
                    ),
            )
            .child(
                div()
                    .text_size(theme.font_body)
                    .text_color(theme.text_secondary)
                    .child(detail.to_string()),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(theme.font_caption)
                            .text_color(theme.text_tertiary)
                            .child("可复制命令："),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded(theme.radius_control)
                            .bg(theme.bg_hover)
                            .text_size(theme.font_caption)
                            .text_color(theme.text_secondary)
                            .child(cmd.to_string()),
                    )
                    .child(button::button(
                        "empty-copy".to_string(),
                        "复制命令",
                        ButtonVariant::Secondary,
                        true,
                        theme,
                        Some(copy_cb),
                    )),
            )
            .child(button::button(
                "empty-reprobe".to_string(),
                "重新检测",
                ButtonVariant::Primary,
                true,
                theme,
                Some(Box::new({
                    let this = this.clone();
                    move |cx| {
                        this.update(cx, |view, cx| view.reprobe(cx));
                    }
                })),
            )),
    )
}
