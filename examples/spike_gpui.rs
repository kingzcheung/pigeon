//! M0-6 GPUI 能力 spike：单窗口验证业务开发依赖的 6 项能力。
//! 运行：`cargo run --example spike_gpui`，结论表落 `docs/spike-gpui.md`。
//!
//! 覆盖项：① uniform_list 行点击/选中 ② 右键菜单 ③ 外部文件拖入
//! ④ 中文输入法 ⑤ 主题即时切换 ⑥ 系统外观变化监听。
//!
//! example 没有 lib target，引用不到 crate::theme，颜色直接内联——
//! spike 是诊断工具而非产品视图，不违反「视图禁硬编码」规则。

use std::ops::Range;

use gpui::{
    App, AppContext, Bounds, Context, Element, Entity, EntityInputHandler, ExternalPaths,
    FocusHandle, GlobalElementId, InspectorElementId, LayoutId, MouseButton, Pixels, Point, Render,
    SharedString, Style, UTF16Selection, Window, WindowAppearance, WindowBounds, WindowOptions,
    div, prelude::*, px, relative, rgb, size, uniform_list, white,
};
use gpui_platform::application;

const ROW_COUNT: usize = 200;

// spike 专用颜色直接内联在 SpikeTheme 构造器里（gpui::rgb 不是 const fn，
// 且 example 引不到 crate::theme）；取值与 theme.rs 的 token 一致。

#[derive(Clone, Copy, PartialEq, Eq)]
enum ThemeOverride {
    System,
    Light,
    Dark,
}

impl ThemeOverride {
    fn label(&self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }
}

/// spike 主题：只取验证需要的几个面。
#[derive(Clone, Copy)]
struct SpikeTheme {
    bg: gpui::Rgba,
    bg_panel: gpui::Rgba,
    bg_selected: gpui::Rgba,
    text: gpui::Rgba,
    border: gpui::Rgba,
}

impl SpikeTheme {
    fn light() -> Self {
        Self {
            bg: rgb(0xFFFFFF),
            bg_panel: rgb(0xF4F4F6),
            bg_selected: rgb(0xE8F1FF),
            text: rgb(0x1D1D1F),
            border: rgb(0xE6E6EB),
        }
    }
    fn dark() -> Self {
        Self {
            bg: rgb(0x161617),
            bg_panel: rgb(0x1C1C1E),
            bg_selected: rgb(0x143A5E),
            text: rgb(0xF5F5F7),
            border: rgb(0x2E2E31),
        }
    }
}

struct SpikeApp {
    input: Entity<SpikeInput>,
    selected: Option<usize>,
    menu: Option<MenuState>,
    dropped: Vec<String>,
    theme_override: ThemeOverride,
    status: SharedString,
}

#[derive(Clone, Copy)]
struct MenuState {
    position: Point<Pixels>,
    row: usize,
}

impl SpikeApp {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            input: cx.new(SpikeInput::new),
            selected: None,
            menu: None,
            dropped: Vec::new(),
            theme_override: ThemeOverride::System,
            status: "等待操作…".into(),
        }
    }

    fn resolve_theme(&self, window: &Window) -> SpikeTheme {
        match self.theme_override {
            ThemeOverride::Light => SpikeTheme::light(),
            ThemeOverride::Dark => SpikeTheme::dark(),
            ThemeOverride::System => {
                if matches!(
                    window.appearance(),
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                ) {
                    SpikeTheme::dark()
                } else {
                    SpikeTheme::light()
                }
            }
        }
    }
}

impl Render for SpikeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.resolve_theme(window);
        let this: Entity<Self> = cx.entity().clone();

        // 输入框显示内容（含 IME 组选区标记）先取成 owned 值，避免 Ref 跨可变借用
        let (marked_range, input_text) = {
            let input_ref = self.input.read(cx);
            // Range 不是 Copy，必须 clone
            (
                input_ref.marked_range.clone(),
                input_ref.content.to_string(),
            )
        };
        let input_focus = self.input.read(cx).focus_handle.clone();
        let input_display = match marked_range {
            None => input_text,
            Some(range) => format!(
                "{}【{}】{}",
                &input_text[..range.start],
                &input_text[range.start..range.end],
                &input_text[range.end..]
            ),
        };

        // ① uniform_list：行点击选中（闭包 cx 是 &mut App，行内回调用预 clone 的 Entity）
        let list = uniform_list("spike-list", ROW_COUNT, {
            let this = this.clone();
            move |range: Range<usize>, _window: &mut Window, cx: &mut App| {
                let selected_row = this.read(cx).selected;
                range
                    .map(|ix| {
                        let is_selected = selected_row == Some(ix);
                        // on_click 与 on_mouse_down 各需一份 owned Entity（移入闭包）
                        let row_entity = this.clone();
                        let row_entity_menu = row_entity.clone();
                        div()
                            .h(px(44.))
                            .flex()
                            .items_center()
                            .px_3()
                            .bg(if is_selected {
                                theme.bg_selected
                            } else {
                                gpui::Rgba::default()
                            })
                            .text_color(theme.text)
                            // .id() 把 Div 包成 Stateful 后才能用 on_click（0.3.0 的 API 陷阱）
                            .id(format!("spike-row-{ix}"))
                            .on_click(move |_, _, cx| {
                                row_entity.update(cx, |app, cx| {
                                    app.selected = Some(ix);
                                    app.menu = None;
                                    app.status = format!("单击选中第 {ix} 行").into();
                                    cx.notify();
                                });
                            })
                            // ② 右键菜单：gpui 无内置 context menu，用自绘浮层；
                            // on_mouse_down 需要 (button, listener) 两参
                            .on_mouse_down(MouseButton::Right, move |event, _, cx| {
                                row_entity_menu.update(cx, |app, cx| {
                                    app.menu = Some(MenuState {
                                        position: event.position,
                                        row: ix,
                                    });
                                    app.status = format!("右键第 {ix} 行").into();
                                    cx.notify();
                                });
                            })
                            .child(format!("文件 {:03} · 第 {} 行", ix + 1, ix))
                    })
                    .collect::<Vec<_>>()
            }
        });

        let this_for_menu = this.clone();
        let menu_overlay = self.menu.map(move |menu| {
            let item = |label: &'static str, this: Entity<Self>, row: usize| {
                div()
                    .px_4()
                    .py_2()
                    .text_color(theme.text)
                    .cursor_pointer()
                    // 菜单项用按下触发：子元素先于根容器处理，
                    // 项先动作+关菜单，根容器的关闭逻辑再触发时已是空操作
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        this.update(cx, |app, cx| {
                            app.menu = None;
                            app.status = format!("菜单动作「{label}」→ 第 {row} 行").into();
                            cx.notify();
                        });
                    })
                    .child(label)
            };
            div()
                .absolute()
                .top(menu.position.y)
                .left(menu.position.x)
                .flex()
                .flex_col()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.bg)
                .shadow_md()
                .on_mouse_down(MouseButton::Left, {
                    // 先 clone 再移入闭包，避免 this_for_menu 被先移动后借用
                    let menu_entity = this_for_menu.clone();
                    move |_, _, cx| {
                        // 点菜单空白处只关菜单
                        menu_entity.update(cx, |app, cx| {
                            app.menu = None;
                            cx.notify();
                        });
                    }
                })
                .child(item("下载", this_for_menu.clone(), menu.row))
                .child(item("重命名", this_for_menu.clone(), menu.row))
                .child(item("删除", this_for_menu.clone(), menu.row))
        });

        // 点页面空白处关闭菜单（行/菜单项的点击会先于它处理）
        let close_menu = {
            let this = this.clone();
            move |_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
                this.update(cx, |app, cx| {
                    if app.menu.is_some() {
                        app.menu = None;
                        cx.notify();
                    }
                });
            }
        };

        div()
            .size_full()
            .bg(theme.bg)
            .text_color(theme.text)
            .flex()
            .flex_row()
            .on_mouse_down(MouseButton::Left, close_menu)
            // 左列：列表
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .p_4()
                    .gap_3()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui::FontWeight(600.0))
                            .child("M0-6 GPUI 能力 Spike"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .child("① 单击行选中 ② 右键行弹菜单 ③ 拖文件到右侧区域 ④ 输入框用中文输入法打字 ⑤⑥ 见右侧主题区"),
                    )
                    .child(div().flex_1().child(list))
                    .child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .bg(theme.bg_panel)
                            .text_sm()
                            .child(self.status.clone()),
                    ),
            )
            // 右列：主题 / 拖拽 / 输入法
            .child(
                div()
                    .w(px(360.))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_4()
                    .bg(theme.bg_panel)
                    .border_l_1()
                    .border_color(theme.border)
                    // ⑤ 主题即时切换 + ⑥ 系统外观监听展示
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().font_weight(gpui::FontWeight(500.0)).child("主题"))
                            .child(
                                div()
                                    .px_3()
                                    .py_2()
                                    .rounded_md()
                                    .bg(rgb(0x0A84FF))
                                    .text_color(white())
                                    .cursor_pointer()
                                    .id("theme-toggle")
                                    .on_click({
                                        let this = this.clone();
                                        move |_, _, cx| {
                                            this.update(cx, |app, cx| {
                                                app.theme_override =
                                                    match app.theme_override {
                                                        ThemeOverride::System => {
                                                            ThemeOverride::Light
                                                        }
                                                        ThemeOverride::Light => {
                                                            ThemeOverride::Dark
                                                        }
                                                        ThemeOverride::Dark => {
                                                            ThemeOverride::System
                                                        }
                                                    };
                                                app.status = format!(
                                "主题模式 → {}",
                                app.theme_override.label()
                            )
                            .into();
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .child(format!(
                                        "切换主题（当前：{}）",
                                        self.theme_override.label()
                                    )),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .child(format!(
                                        "窗口外观: {:?}（系统切换外观后观察此处与配色是否自动变化）",
                                        window.appearance()
                                    )),
                            ),
                    )
                    // ③ 外部文件拖入：gpui 把系统文件拖入转成内部 drag（payload=ExternalPaths）
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().font_weight(gpui::FontWeight(500.0)).child("外部文件拖入"))
                            .child(
                                div()
                                    .h(px(120.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_md()
                                    .border_2()
                                    .border_dashed()
                                    .border_color(theme.border)
                                    .text_sm()
                                    .child(if self.dropped.is_empty() {
                                        "把文件拖到这里再松手".to_owned()
                                    } else {
                                        format!("已接收 {} 个文件", self.dropped.len())
                                    })
                                    // 官方 drop 消费 API：on_drop 按 payload 类型接收外部文件路径
                                    .on_drop::<ExternalPaths>({
                                        let this = this.clone();
                                        move |paths: &ExternalPaths, _, cx: &mut App| {
                                            this.update(cx, |app, cx| {
                                                app.dropped = paths
                                                    .0
                                                    .iter()
                                                    .map(|p| p.display().to_string())
                                                    .collect();
                                                app.status = format!(
                                                    "拖入 {} 个文件：{}",
                                                    app.dropped.len(),
                                                    app.dropped.join("、")
                                                )
                                                .into();
                                                cx.notify();
                                            });
                                        }
                                    })
                                    .on_file_drop_exit({
                                        let this = this.clone();
                                        move |_, _, cx| {
                                            this.update(cx, |app, cx| {
                                                app.status = "文件拖拽已离开窗口".into();
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .child(self.dropped.iter().take(3).cloned().collect::<Vec<_>>().join("、")),

                            ),
                    )
                    // ④ 中文输入法：EntityInputHandler 最简实现 + 输入捕获元素
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().font_weight(gpui::FontWeight(500.0)).child("输入法"))
                            .child(
                                div()
                                    .px_3()
                                    .py_2()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(theme.border)
                                    .id("input-box")
                                    .track_focus(&input_focus)
                                    .on_click({
                                        move |_, window, cx| {
                                            input_focus.focus(window, cx);
                                        }
                                    })
                                    .child(if input_display.is_empty() {
                                        "点击这里，用中文输入法打字（【】内是组选区）".to_owned()
                                    } else {
                                        input_display.clone()
                                    })
                                    .child(InputCatcher {
                                        input: self.input.clone(),
                                    }),
                            ),
                    ),
            )
            // 右键菜单浮层
            .when_some(menu_overlay, |el, overlay| el.child(overlay))
    }
}

/// 最小输入捕获元素：只把焦点与输入交给 `SpikeInput`，文本显示由旁边的 div 负责。
/// 不画光标与选区（spike 只验证 IME 组选与上屏）。
struct InputCatcher {
    input: Entity<SpikeInput>,
}

impl Element for InputCatcher {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = px(24.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            gpui::ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
    }
}

/// 最简单行输入：实现 `EntityInputHandler`，验证 IME 组选（marked text）与上屏。
struct SpikeInput {
    focus_handle: FocusHandle,
    content: SharedString,
    selected_range: Range<usize>,
    marked_range: Option<Range<usize>>,
}

impl SpikeInput {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: "".into(),
            selected_range: 0..0,
            marked_range: None,
        }
    }

    fn utf16_to_byte(&self, target: usize) -> usize {
        let mut count = 0;
        for (idx, ch) in self.content.char_indices() {
            if count >= target {
                return idx;
            }
            count += ch.len_utf16();
        }
        self.content.len()
    }

    fn byte_to_utf16(&self, byte: usize) -> usize {
        self.content[..byte.min(self.content.len())]
            .encode_utf16()
            .count()
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.utf16_to_byte(range.start)..self.utf16_to_byte(range.end)
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.byte_to_utf16(range.start)..self.byte_to_utf16(range.end)
    }
}

impl EntityInputHandler for SpikeInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: false,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or(self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone());
        let next_content = format!(
            "{}{}{}",
            &self.content[..range.start],
            new_text,
            &self.content[range.end..]
        );
        let cursor = range.start + new_text.chars().count();
        self.content = next_content.into();
        self.selected_range = cursor..cursor;
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // IME 组选：替换目标范围并标记为候选，提交时 unmark
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .unwrap_or_else(|| self.selected_range.clone());
        let marked_start = range.start;
        let next_content = format!(
            "{}{}{}",
            &self.content[..marked_start],
            new_text,
            &self.content[range.end..]
        );
        self.content = next_content.into();
        self.marked_range = Some(marked_start..marked_start + new_text.chars().count());
        self.selected_range = self.marked_range.clone().unwrap_or_default();
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        // spike 不渲染光标，返回 None 不影响输入验证
        None
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1080.0), px(720.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx| {
                    // ⑥ 系统外观监听：公开 API 是 cx.observe_window_appearance；
                    // 外观变化时 gpui 不自动重绘，需手动 refresh
                    cx.observe_window_appearance(window, |_, window, _| {
                        window.refresh();
                    })
                    .detach();
                    SpikeApp::new(cx)
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
