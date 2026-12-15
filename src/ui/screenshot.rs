//! M4-1 截图面板：嵌入概览手机壳区域（用户指定不单独成页）。
//! 抓取 → 回传 → 清理 → 解码 → 预览 → 保存/复制；耗时上屏；失败三句式。

use gpui::{Entity, div, prelude::*};

use crate::state::AppState;
use crate::theme::Theme;
use crate::ui::RootView;
use crate::ui::components::button::{ButtonVariant, button};

/// 壳下结果行：耗时/错误三句式 + 保存/复制（有图才出现按钮）。
pub fn result_row(
    state: &AppState,
    this: Entity<RootView>,
    theme: &Theme,
) -> impl gpui::IntoElement {
    let shot = state.shot.as_ref();
    let caption = match shot {
        None => None,
        Some(s) if s.loading => Some("抓取中…".to_string()),
        Some(s) if s.error.is_some() => s.error.clone(),
        Some(s) => {
            let mut text = String::new();
            if let Some(ms) = s.elapsed {
                text.push_str(&format!("耗时 {:.1}s", ms as f64 / 1000.0));
            }
            // 图是抓取那一刻的实时画面（手机状态会变），文案明示防误读。
            text.push_str(" · 图为抓取时刻的实时画面");
            if let Some(saved) = &s.saved {
                if !text.is_empty() {
                    text.push('·');
                }
                text.push_str(&format!(" 已保存 {saved}"));
            }
            (!text.is_empty()).then_some(text)
        }
    };

    let mut col = div().flex().flex_col().gap_2().w_full();
    if let Some(text) = caption {
        let is_error = shot.map(|s| s.error.is_some()).unwrap_or(false);
        col = col.child(
            div()
                .text_size(theme.font_caption)
                .text_color(if is_error {
                    theme.danger
                } else {
                    theme.text_tertiary
                })
                .child(text),
        );
    }
    if shot.map(|s| s.image.is_some()).unwrap_or(false) {
        let this_save = this.clone();
        let this_copy = this.clone();
        col = col.child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(button(
                    "shot-save".to_string(),
                    "保存…",
                    ButtonVariant::Secondary,
                    true,
                    theme,
                    Some(Box::new(move |cx: &mut gpui::App| {
                        this_save.update(cx, |view, cx| view.save_screenshot(cx));
                    })),
                ))
                .child(button(
                    "shot-copy".to_string(),
                    "复制",
                    ButtonVariant::Secondary,
                    true,
                    theme,
                    Some(Box::new(move |cx: &mut gpui::App| {
                        this_copy.update(cx, |view, cx| view.copy_screenshot(cx));
                    })),
                )),
        );
    }
    col.into_any_element()
}
