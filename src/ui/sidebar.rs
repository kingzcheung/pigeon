//! 侧栏：品牌区、设备胶囊、页面导航、底部传输摘要（M1-3）。
//! 计划 5.1：宽 248px 固定；4.3：胶囊指示点与可用页面随连接状态变化。
//! NavItem 已提升为 `components::nav`（M1-5），此处只负责算 tint 与回调。

use gpui::{Div, Entity, div, prelude::*, px};

use crate::state::{AppState, ConnState, Page};
use crate::theme::Theme;
use crate::ui::components::nav;
use crate::ui::icons;

/// 侧栏宽度（计划 5.1：248px 固定，折叠为 P2）。
pub const WIDTH: f32 = 248.0;

/// 整条侧栏。`this` 用于导航点击回写路由。
pub fn sidebar(this: Entity<crate::ui::RootView>, theme: &Theme, state: &AppState) -> Div {
    let nav = Page::ALL.into_iter().map(|page| {
        let selected = state.page == page;
        let enabled = page.available_for(state.conn);
        // 图标与文字同色：选中/可点/禁用三态共用 tint
        let tint = if selected {
            theme.text_primary
        } else if enabled {
            theme.text_secondary
        } else {
            theme.text_tertiary
        };
        let this = this.clone();
        nav::nav_item(
            page.label().to_string(),
            page.label(),
            Some(icons::icon(icons::for_page(page), tint, 16.0)),
            selected,
            enabled,
            theme,
            Some(Box::new(move |cx| {
                this.update(cx, |view, cx| view.go_to(page, cx));
            })),
        )
    });

    div()
        .w(px(WIDTH))
        .flex_shrink_0()
        .h_full()
        .bg(theme.bg_sidebar)
        .border_r_1()
        .border_color(theme.border_default)
        .flex()
        .flex_col()
        // 品牌区
        // pt_12 = 48px：系统红绿灯占据窗口顶部约 28px，侧栏全高布局下
        // 品牌区必须让开该区域，否则与窗口按钮视觉重叠。
        .child(
            div()
                .px_4()
                .pt_12()
                .pb_3()
                .child(
                    div()
                        .text_size(theme.font_card_title)
                        .font_weight(theme.weight_card_title)
                        .text_color(theme.text_primary)
                        .child("斑鸠助手"),
                )
                .child(
                    div()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_tertiary)
                        .child("鸿蒙设备桌面客户端"),
                ),
        )
        // 设备胶囊
        .child(device_capsule(theme, state.conn))
        // 页面导航
        .child(div().px_2().flex().flex_col().gap_1().children(nav))
        // 弹性spacer：把传输摘要压到底部
        .child(div().flex_1())
        // 底部传输摘要（M3 填真实队列数据）
        .child(
            div()
                .px_4()
                .py_3()
                .border_t_1()
                .border_color(theme.border_default)
                .child(
                    div()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_secondary)
                        .child("传输 · 无任务"),
                ),
        )
}

/// 设备胶囊：指示点颜色随连接状态（4.3：灰/黄/绿/橙）。
fn device_capsule(theme: &Theme, conn: ConnState) -> Div {
    let dot = match conn {
        ConnState::Disconnected => theme.text_tertiary,
        ConnState::HdcOnly => theme.warning,
        ConnState::Ready => theme.success,
        ConnState::MtpBlocked => theme.occupied,
    };
    div()
        .mx_4()
        .mb_2()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(dot))
        .child(
            div()
                .text_size(theme.font_caption)
                .text_color(theme.text_secondary)
                .child(conn.label()),
        )
}
