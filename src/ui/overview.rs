//! 概览页（M2-3/M2-4，M5 布局重构）：设备身份 header + 指标 tile + 最近传输 + 紧凑快捷按钮。
//! 布局原则：设备身份是一行 header 而非主视觉（手机壳 skeuomorph 已弃）；
//! tile 必须有真内容（空卡删除）；留白用传输历史填，不用空壳填。
//! 未连接时整页让位给错误引导（`empty_states`）。

use gpui::{Entity, div, prelude::*, px};

use crate::format::human_bytes;
use crate::hdc::DeviceInfo;
use crate::mtp::transfer::TransferState;
use crate::state::{AppState, ConnState, Page};
use crate::theme::Theme;
use crate::ui::RootView;
use crate::ui::components::button::ButtonVariant;
use crate::ui::components::{button, cards};
use crate::ui::icons::{self, Icon};

/// 概览页主体：有设备 → 仪表盘；无设备 → 错误引导。
pub fn page(state: &AppState, this: Entity<RootView>, theme: &Theme) -> gpui::AnyElement {
    match &state.device {
        Some(device) => connected(state, this, theme, device).into_any_element(),
        None => crate::ui::empty_states::page(state, this, theme).into_any_element(),
    }
}

/// 序列号脱敏：只保留后 4 位（AGENTS：不把设备数据外传）。
fn masked_serial(serial: &str) -> String {
    let mut chars: Vec<char> = serial.chars().collect();
    let tail: String = chars.drain(chars.len().saturating_sub(4)..).collect();
    format!("…{tail}")
}

/// 手机壳（视觉锚点，用户定调保留）：beautified 版——细边框 + 投影 + 大圆角，
/// 屏幕内径 268×593 与真机截图同比例；idle 态屏内显品牌斑鸠标，不显空壳。
fn phone_shell(theme: &Theme, shot: Option<&crate::state::ShotView>) -> impl IntoElement {
    const SCREEN_W: f32 = 268.0;
    const SCREEN_H: f32 = 593.0;
    let screen = div()
        .w(px(SCREEN_W))
        .h(px(SCREEN_H))
        .rounded(px(40.0))
        .bg(theme.bg_content)
        .overflow_hidden()
        .flex()
        .flex_col()
        // 屏幕内子元素水平居中：灵动岛与 home 条都要居中（漏了会贴左）。
        .items_center()
        // 灵动岛胶囊：负下边距净占 0，叠在内容顶部。
        .child(
            div()
                .w(px(84.0))
                .h(px(24.0))
                .mb(px(-24.0))
                .rounded(px(12.0))
                .bg(gpui::black()),
        )
        .child(match shot.and_then(|s| s.image.clone()) {
            // 截图满屏：屏幕内径与截图同比例，不缩放失真。
            Some(image) => gpui::img(std::sync::Arc::new(image))
                .w_full()
                .flex_1()
                .rounded(px(39.0))
                .into_any_element(),
            // idle 态：相机图标 + 两行引导居中，空壳感消除。
            // （brand svg 走 gpui svg 渲染器不出图，usvg 兼容性存疑，不赌。）
            None => div()
                .flex_1()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(icons::icon(Icon::Camera, theme.text_tertiary, 40.0))
                .child(
                    div()
                        .text_size(theme.font_body)
                        .text_color(theme.text_secondary)
                        .child("未抓取截图".to_string()),
                )
                .child(
                    div()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_tertiary)
                        .child("点右上「截图」抓取真机画面".to_string()),
                )
                .into_any_element(),
        })
        // home 指示条：负上边距净占 0，叠在底部。
        .child(
            div()
                .w(px(90.0))
                .h(px(4.0))
                .mt(px(-4.0))
                .rounded(theme.radius_pill)
                .bg(theme.border_strong),
        );
    // 机身：细边框 + 投影（现代质感）+ 右缘侧键拼轮廓（gpui 0.3 无绝对定位）。
    div()
        .flex()
        .flex_row()
        .gap(px(2.0))
        .child(
            div()
                .rounded(px(52.0))
                .border_1()
                .border_color(theme.border_strong)
                .bg(theme.bg_sidebar)
                .p(px(10.0))
                .shadow_lg()
                .child(screen),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .pt(px(140.0))
                .child(
                    div()
                        .w(px(3.0))
                        .h(px(30.0))
                        .rounded(theme.radius_pill)
                        .bg(theme.border_strong),
                )
                .child(
                    div()
                        .w(px(3.0))
                        .h(px(60.0))
                        .rounded(theme.radius_pill)
                        .bg(theme.border_strong),
                ),
        )
}

/// 最近传输单行：方向 / 文件名 / 大小 / 耗时 / 状态（最新在前，调用方截断）。
fn transfer_row(theme: &Theme, t: &crate::state::TransferItem) -> gpui::AnyElement {
    let dir = match t.kind {
        crate::state::TransferKind::Download => "下载",
        crate::state::TransferKind::Upload => "上传",
    };
    let (status, color) = match t.shared.current_state() {
        TransferState::Done => ("完成".to_string(), theme.success),
        TransferState::Failed => ("失败".to_string(), theme.danger),
        TransferState::Cancelled => ("取消".to_string(), theme.text_tertiary),
        TransferState::Running => {
            let done = t.shared.done.load(std::sync::atomic::Ordering::Relaxed);
            let total = t
                .shared
                .total
                .load(std::sync::atomic::Ordering::Relaxed)
                .max(1);
            (
                format!("{}%", (done as f32 / total as f32 * 100.0).round() as i32),
                theme.accent,
            )
        }
        TransferState::Queued => ("排队".to_string(), theme.text_tertiary),
    };
    let dur = match (t.started, t.ended) {
        (Some(s), Some(e)) => format!("{:.1}s", e.saturating_duration_since(s).as_secs_f64()),
        _ => String::new(),
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .w_full()
        .child(
            div()
                .w(px(28.0))
                .text_size(theme.font_caption)
                .text_color(theme.text_tertiary)
                .child(dir.to_string()),
        )
        .child(
            div()
                .flex_1()
                .overflow_hidden()
                .text_size(theme.font_body)
                .text_color(theme.text_primary)
                .truncate()
                .child(t.name.clone()),
        )
        .child(
            div()
                .w(px(70.0))
                .text_size(theme.font_caption)
                .text_color(theme.text_tertiary)
                .child(human_bytes(
                    t.shared.done.load(std::sync::atomic::Ordering::Relaxed),
                )),
        )
        .child(
            div()
                .w(px(48.0))
                .text_size(theme.font_caption)
                .text_color(theme.text_tertiary)
                .child(dur),
        )
        .child(
            div()
                .w(px(48.0))
                .text_size(theme.font_caption)
                .text_color(color)
                .child(status),
        )
        .into_any_element()
}

/// 已连接：header（身份+截图）→ 截图结果条 → 存储/传输 tile → 最近传输 → 快捷按钮。
fn connected(
    state: &AppState,
    this: Entity<RootView>,
    theme: &Theme,
    device: &DeviceInfo,
) -> impl IntoElement {
    let dot = match state.conn {
        ConnState::Disconnected => theme.text_tertiary,
        ConnState::HdcOnly => theme.warning,
        ConnState::Ready => theme.success,
        ConnState::MtpBlocked => theme.occupied,
    };
    let pill = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(dot))
        .child(
            div()
                .text_size(theme.font_caption)
                .text_color(theme.text_secondary)
                .child(state.conn.label()),
        );

    // 身份 header：缩略图 + 型号/芯片组信息行 + 连接胶囊 + 截图按钮。
    let header = cards::card(
        theme,
        false,
        false,
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_4()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .child(
                        div()
                            .text_size(theme.font_card_title)
                            .font_weight(theme.weight_card_title)
                            .text_color(theme.text_primary)
                            .child(device.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(theme.font_caption)
                            .text_color(theme.text_secondary)
                            .child(format!(
                                "{} · API {} · {} · {}",
                                device.os_version,
                                device.api_level,
                                device.kernel,
                                masked_serial(&device.serial)
                            )),
                    ),
            )
            .child(pill)
            .child(button::button(
                "overview-shot".to_string(),
                "截图",
                ButtonVariant::Primary,
                true,
                theme,
                Some(Box::new({
                    let this = this.clone();
                    move |cx| {
                        this.update(cx, |view, cx| view.take_screenshot(cx));
                    }
                })),
            )),
    )
    .w_full();

    // 指标 tile：存储 + 本次传输（均速并入小字）；空卡形态删除。
    let storage_tile = match state.storages.iter().max_by_key(|s| s.total) {
        Some(s) => {
            let used = s.total.saturating_sub(s.free);
            let frac = if s.total > 0 {
                (used as f32 / s.total as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            cards::card(
                theme,
                false,
                false,
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_baseline()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(theme.font_page_title)
                                    .text_color(theme.text_primary)
                                    .child(human_bytes(s.free)),
                            )
                            .child(
                                div()
                                    .text_size(theme.font_caption)
                                    .text_color(theme.text_secondary)
                                    .child(s.description.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(theme.font_caption)
                                    .text_color(theme.text_tertiary)
                                    .child(format!("可用 · 总 {}", human_bytes(s.total))),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(6.0))
                            .rounded(theme.radius_pill)
                            .bg(theme.border_default)
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::DefiniteLength::Fraction(frac))
                                    .rounded(theme.radius_pill)
                                    .bg(theme.accent),
                            ),
                    )
                    .child(
                        div()
                            .text_size(theme.font_caption)
                            .text_color(theme.text_tertiary)
                            .child(format!(
                                "已用 {} / {}",
                                human_bytes(used),
                                human_bytes(s.total)
                            )),
                    ),
            )
            .w_full()
        }
        None => cards::card(
            theme,
            false,
            false,
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_secondary)
                        .child("存储".to_string()),
                )
                .child(
                    div()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_tertiary)
                        .child("— 需要 MTP 连接".to_string()),
                ),
        )
        .w_full(),
    };

    let mut bytes = 0u64;
    let mut secs = 0f64;
    for t in &state.transfers {
        if let (true, Some(s), Some(e)) = (t.shared.finished(), t.started, t.ended) {
            bytes += t.shared.done.load(std::sync::atomic::Ordering::Relaxed);
            secs += e.saturating_duration_since(s).as_secs_f64();
        }
    }
    let avg_caption = match crate::state::avg_speed(bytes, secs) {
        Some(v) => format!("均速 {} /s", human_bytes(v as u64)),
        None => "均速 — · 待有完成传输".to_string(),
    };
    let active = state.transfers.iter().find(|t| !t.shared.finished());
    let transfer_tile = match active {
        Some(t) => {
            let done = t.shared.done.load(std::sync::atomic::Ordering::Relaxed);
            let total = t
                .shared
                .total
                .load(std::sync::atomic::Ordering::Relaxed)
                .max(1);
            let pct = (done as f32 / total as f32 * 100.0).round() as i32;
            cards::card(
                theme,
                false,
                false,
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .w_full()
                    .child(
                        div()
                            .text_size(theme.font_caption)
                            .text_color(theme.text_secondary)
                            .child("本次传输".to_string()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_baseline()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(theme.font_page_title)
                                    .text_color(theme.text_primary)
                                    .child(format!("{pct}%")),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .text_size(theme.font_caption)
                                    .text_color(theme.text_secondary)
                                    .truncate()
                                    .child(t.name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(theme.font_caption)
                            .text_color(theme.text_tertiary)
                            .child(avg_caption),
                    ),
            )
            .w_full()
        }
        None => cards::card(
            theme,
            false,
            false,
            div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .child(
                    div()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_secondary)
                        .child("本次传输".to_string()),
                )
                .child(
                    div()
                        .text_size(theme.font_page_title)
                        .text_color(theme.text_primary)
                        .child("空闲".to_string()),
                )
                .child(
                    div()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_tertiary)
                        .child(format!("排队为空 · {avg_caption}")),
                ),
        )
        .w_full(),
    };
    let tiles = div()
        .flex()
        .flex_row()
        .gap_3()
        .w_full()
        .child(div().flex_1().child(storage_tile))
        .child(div().flex_1().child(transfer_tile));

    // 最近传输：用真实历史填留白（最新在前，最多 5 行）；有完成项时给清理入口。
    let has_finished = state.transfers.iter().any(|t| t.shared.finished());
    let history_rows: Vec<gpui::AnyElement> = state
        .transfers
        .iter()
        .rev()
        .take(5)
        .map(|t| transfer_row(theme, t))
        .collect();
    let history = cards::card(
        theme,
        false,
        false,
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .text_size(theme.font_caption)
                            .text_color(theme.text_secondary)
                            .child("最近传输".to_string()),
                    )
                    .child(div().flex_1())
                    .when(has_finished, |el| {
                        el.child(button::button(
                            "clear-transfers".to_string(),
                            "清空完成",
                            ButtonVariant::Ghost,
                            true,
                            theme,
                            Some(Box::new({
                                let this = this.clone();
                                move |cx| {
                                    this.update(cx, |view, cx| view.clear_finished_transfers(cx));
                                }
                            })),
                        ))
                    }),
            )
            // 空态居中：撑满后的历史卡若只有一行贴顶文字会像未完工面板。
            .when(history_rows.is_empty(), |el| {
                el.child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(icons::icon(Icon::Download, theme.text_tertiary, 24.0))
                        .child(
                            div()
                                .text_size(theme.font_body)
                                .text_color(theme.text_secondary)
                                .child("暂无传输记录".to_string()),
                        )
                        .child(
                            div()
                                .text_size(theme.font_caption)
                                .text_color(theme.text_tertiary)
                                .child("上传或下载后显示在这里".to_string()),
                        ),
                )
            })
            .children(history_rows),
    )
    .w_full();

    // 快捷按钮：紧凑按钮行（大图标卡降权）。
    let quick = div()
        .flex()
        .flex_row()
        .gap_2()
        .w_full()
        .child(button::button(
            "ov-logs".to_string(),
            "日志",
            ButtonVariant::Secondary,
            true,
            theme,
            Some(Box::new({
                let this = this.clone();
                move |cx| {
                    this.update(cx, |view, cx| view.go_to(Page::Logs, cx));
                }
            })),
        ))
        .child(button::button(
            "ov-reboot".to_string(),
            "重启",
            ButtonVariant::Secondary,
            true,
            theme,
            Some(Box::new({
                let this = this.clone();
                move |cx| {
                    this.update(cx, |view, cx| view.set_reboot_confirm(true, cx));
                }
            })),
        ));

    let confirm_panel = state.reboot_confirm.then(|| {
        cards::card(
            theme,
            false,
            true,
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_size(theme.font_body)
                        .text_color(theme.text_primary)
                        .child("重启设备会中断当前连接与进行中的传输。确认重启？"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(button::button(
                            "reboot-confirm".to_string(),
                            "确认重启",
                            ButtonVariant::Danger,
                            true,
                            theme,
                            Some(Box::new({
                                let this = this.clone();
                                move |cx| {
                                    this.update(cx, |view, cx| view.do_reboot(cx));
                                }
                            })),
                        ))
                        .child(button::button(
                            "reboot-cancel".to_string(),
                            "取消",
                            ButtonVariant::Secondary,
                            true,
                            theme,
                            Some(Box::new({
                                let this = this.clone();
                                move |cx| {
                                    this.update(cx, |view, cx| view.set_reboot_confirm(false, cx));
                                }
                            })),
                        )),
                ),
        )
        .w_full()
    });

    div()
        .flex()
        .flex_row()
        .items_stretch()
        .gap_4()
        .w_full()
        .h_full()
        // 左栏：手机壳视觉锚点 + 壳下截图结果行（耗时/保存/复制/错误）。
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .w(px(300.0))
                .child(phone_shell(theme, state.shot.as_ref()))
                .child(crate::ui::screenshot::result_row(
                    state,
                    this.clone(),
                    theme,
                )),
        )
        // 右栏：身份 header + 指标 tile + 传输历史 + 快捷按钮。
        .child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .flex_1()
                .w_full()
                .child(header)
                .child(tiles)
                .child(div().flex_1().w_full().child(history.h_full()))
                .child(quick),
        )
        .when_some(confirm_panel, |el, panel| el.child(panel))
}
