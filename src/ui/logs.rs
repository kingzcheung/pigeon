//! M4-4 日志页：级别过滤（选中级别及以上）+ 关键词搜索 + 导出 + 耗时上屏。
//! 行渲染走 uniform_list；级别着色只用语义 token（D 三级灰/I 二级/W 警告/E、F 危险）。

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
    let filter = state.logs.filter.to_lowercase();
    let entries: Vec<crate::hdc::logs::LogLine> = state
        .logs
        .lines
        .iter()
        .filter(|l| crate::hdc::logs::keep_level(l.level, state.logs.min_level))
        .filter(|l| {
            filter.is_empty()
                || l.tag.to_lowercase().contains(&filter)
                || l.message.to_lowercase().contains(&filter)
        })
        .cloned()
        .collect();

    let this_refresh = this.clone();
    let refresh = icon_button(
        "logs-refresh".to_string(),
        Icon::Refresh,
        16.0,
        !state.logs.loading,
        theme,
        Some(Box::new(move |cx: &mut gpui::App| {
            this_refresh.update(cx, |view, cx| view.load_logs(cx));
        })),
    );
    let this_export = this.clone();
    let export = icon_button(
        "logs-export".to_string(),
        Icon::Download,
        16.0,
        !state.logs.raw.is_empty(),
        theme,
        Some(Box::new(move |cx: &mut gpui::App| {
            this_export.update(cx, |view, cx| view.export_logs(cx));
        })),
    );

    let stat = if state.logs.loading {
        "读取中…".to_string()
    } else if let Some(err) = &state.logs.error {
        err.clone()
    } else {
        let mut text = format!("{} 行", entries.len());
        if let Some(ms) = state.logs.elapsed_ms {
            text.push_str(&format!(" · 抓取 {:.2}s", ms as f64 / 1000.0));
        }
        text
    };

    // 级别 pills：选中级别及以上（All/D/I/W/E/F）。
    let levels: [Option<char>; 6] = [None, Some('D'), Some('I'), Some('W'), Some('E'), Some('F')];
    let mut level_row = div().flex().flex_row().gap_2();
    for lvl in levels {
        let active = state.logs.min_level == lvl;
        let label = match lvl {
            None => "全部".to_string(),
            Some(c) => c.to_string(),
        };
        let this_lvl = this.clone();
        level_row = level_row.child(button(
            format!("logs-level-{:?}", lvl),
            &label,
            if active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            !state.logs.loading,
            theme,
            Some(Box::new(move |cx: &mut gpui::App| {
                this_lvl.update(cx, |view, cx| {
                    view.state.logs.min_level = lvl;
                    cx.notify();
                });
            })),
        ));
    }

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
            .child(level_row)
            .child(
                div()
                    .flex_grow(1.0)
                    .text_size(theme.font_caption)
                    .text_color(if state.logs.error.is_some() {
                        theme.danger
                    } else {
                        theme.text_tertiary
                    })
                    .child(stat),
            )
            .child(div().flex_shrink_0().child(export))
            .child(div().flex_shrink_0().child(refresh)),
    );

    if state.logs.loading {
        col = col.child(
            div()
                .text_size(theme.font_body)
                .text_color(theme.text_tertiary)
                .child("读取设备日志中…"),
        );
    } else if state.logs.error.is_none() && entries.is_empty() {
        col = col.child(
            div()
                .text_size(theme.font_body)
                .text_color(theme.text_tertiary)
                .child(if state.logs.lines.is_empty() {
                    "没有日志数据：先连接设备，或点「刷新」重新读取。"
                } else {
                    "没有匹配的日志：换个级别或关键词试试。"
                }),
        );
    } else if state.logs.error.is_none() {
        let count = entries.len();
        col = col.child(
            gpui::uniform_list("log-list", count, {
                let rows_src = entries.clone();
                let theme_val = *theme;
                cx.processor(move |_this, range, _window, _cx| {
                    let mut rows: Vec<gpui::AnyElement> = Vec::new();
                    for ix in range {
                        if let Some(line) = rows_src.get(ix) {
                            rows.push(log_row(line, ix, theme_val).into_any_element());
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

fn log_row(line: &crate::hdc::logs::LogLine, idx: usize, theme: Theme) -> impl gpui::IntoElement {
    let level_color = match line.level {
        'D' => theme.text_tertiary,
        'I' => theme.text_secondary,
        'W' => theme.warning,
        _ => theme.danger,
    };
    div()
        .id(format!("log-row-{idx}"))
        .w_full()
        .h(px(28.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .rounded(theme.radius_control)
        .hover(|s| s.bg(theme.bg_hover))
        .child(
            div()
                .text_size(theme.font_caption)
                .text_color(theme.text_tertiary)
                .child(line.time.clone()),
        )
        .child(
            div()
                .w(px(14.0))
                .text_size(theme.font_caption)
                .text_color(level_color)
                .child(line.level.to_string()),
        )
        .child(
            div()
                .w(px(180.0))
                .text_ellipsis()
                .text_size(theme.font_caption)
                .text_color(theme.text_secondary)
                .child(line.tag.clone()),
        )
        .child(
            div()
                .flex_grow(1.0)
                .text_ellipsis()
                .text_size(theme.font_body)
                .text_color(theme.text_primary)
                .child(line.message.clone()),
        )
        .into_any_element()
}
