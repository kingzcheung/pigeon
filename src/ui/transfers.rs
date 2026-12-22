//! M3-8 传输队列面板：摘要（排队/传输/完成/失败计数）+ 明细（进度/速度/重试/清空完成项）。
//! 进度读 `shared` 原子值，速度由轮询线程按 200ms 差分写入 `item.speed`。

use std::sync::atomic::Ordering;

use gpui::{Entity, div, prelude::*, px};

use crate::format::human_bytes;
use crate::mtp::transfer::TransferState;
use crate::state::{AppState, RetrySpec, TransferKind};
use crate::theme::Theme;
use crate::ui::RootView;
use crate::ui::components::ClickCb;
use crate::ui::components::button::{ButtonVariant, button, icon_button};
use crate::ui::components::feedback::{ProgressBarState, progress_bar};
use crate::ui::icons::Icon;

/// 队列面板：无任务时返回空 div（不占高度）。
pub fn panel(state: &AppState, theme: &Theme, this: Entity<RootView>) -> impl gpui::IntoElement {
    if state.transfers.is_empty() {
        return div().into_any_element();
    }

    let mut queued = 0;
    let mut running = 0;
    let mut finished = 0;
    for t in &state.transfers {
        match *t.shared.state.lock().expect("共享锁不应中毒") {
            TransferState::Queued => queued += 1,
            TransferState::Running => running += 1,
            _ => finished += 1,
        }
    }

    let summary = format!("队列：排队 {queued} · 传输 {running} · 完成 {finished}",);
    let this_clear = this.clone();
    let clear_cb: ClickCb = Box::new(move |cx: &mut gpui::App| {
        this_clear.update(cx, |view, cx| view.clear_finished_transfers(cx));
    });

    let mut col = div().flex().flex_col().gap_2().w_full().pt_2();
    col = col.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_grow(1.0)
                    .text_size(theme.font_caption)
                    .text_color(theme.text_secondary)
                    .child(summary),
            )
            .when(finished > 0, |el| {
                el.child(button(
                    "tf-clear".to_string(),
                    "清空完成项",
                    ButtonVariant::Secondary,
                    true,
                    theme,
                    Some(clear_cb),
                ))
            }),
    );

    for t in &state.transfers {
        col = col.child(item_row(t, theme, this.clone()));
    }
    col.into_any_element()
}

fn item_row(
    t: &crate::state::TransferItem,
    theme: &Theme,
    this: Entity<RootView>,
) -> impl gpui::IntoElement {
    let st = *t.shared.state.lock().expect("共享锁不应中毒");
    let total = t.shared.total.load(Ordering::Relaxed);
    let done = t.shared.done.load(Ordering::Relaxed);
    let frac = if total > 0 {
        (done as f32 / total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = format!("{:.0}%", frac * 100.0);
    let phase = match st {
        TransferState::Queued => "排队",
        TransferState::Running => "传输中",
        TransferState::Done => "已完成",
        TransferState::Cancelled => "已取消",
        TransferState::Failed => "失败",
    };
    let speed = if st == TransferState::Running {
        format!("{} /s", human_bytes(t.speed as u64))
    } else {
        String::new()
    };
    // 目录上传靠重试规格区分（TransferItem 本身不存 is_dir）。
    let kind_label = match t.kind {
        TransferKind::Upload if matches!(t.retry, Some(RetrySpec::UploadDir { .. })) => "上传·目录",
        TransferKind::Upload => "上传",
        TransferKind::Download => "下载",
    };
    let bar_state = if st == TransferState::Failed {
        ProgressBarState::Failed
    } else {
        ProgressBarState::Normal
    };

    let shared = t.shared.clone();
    let cancel_cb: ClickCb = Box::new(move |_| {
        shared.cancel.store(true, Ordering::Relaxed);
    });
    let this_retry = this.clone();
    let id = t.id;
    let retry_cb: ClickCb = Box::new(move |cx: &mut gpui::App| {
        this_retry.update(cx, |view, cx| view.retry_transfer(id, cx));
    });
    let detail = t.shared.detail.lock().expect("共享锁不应中毒").clone();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .py_1()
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
                        .child(kind_label),
                )
                .child(
                    div()
                        .flex_grow(1.0)
                        .text_ellipsis()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_primary)
                        .child(t.name.clone()),
                )
                .child(
                    div()
                        .w(px(48.0))
                        .flex()
                        .justify_end()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_secondary)
                        .child(pct),
                )
                .child(
                    div()
                        .w(px(88.0))
                        .flex()
                        .justify_end()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_secondary)
                        .child(speed),
                )
                .child(
                    div()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_secondary)
                        .child(phase),
                )
                .when(st == TransferState::Running, |el| {
                    el.child(icon_button(
                        format!("tf-cancel-{}", t.id),
                        Icon::Close,
                        14.0,
                        true,
                        theme,
                        Some(cancel_cb),
                    ))
                })
                .when(
                    st == TransferState::Failed || st == TransferState::Cancelled,
                    |el| {
                        el.child(icon_button(
                            format!("tf-retry-{}", t.id),
                            Icon::Refresh,
                            14.0,
                            true,
                            theme,
                            Some(retry_cb),
                        ))
                    },
                ),
        )
        .child(progress_bar(theme, bar_state, frac, false))
        .child(
            div()
                .text_size(theme.font_caption)
                .text_color(theme.text_tertiary)
                .text_ellipsis()
                .child(t.dest.clone()),
        )
        .when_some(detail, |el, d| {
            el.child(
                div()
                    .text_size(theme.font_caption)
                    .text_color(theme.text_secondary)
                    .child(d),
            )
        })
        .into_any_element()
}
