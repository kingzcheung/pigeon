//! 最小复现：div().on_click 能否解析（定位 spike 的 E0599）。
use gpui::{
    App, Bounds, Context, InteractiveElement, Render, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, size,
};
use gpui_platform::application;

struct Minimal;

impl Render for Minimal {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .id("minimal")
            .on_click(|_, _, _| {})
            .child("click me")
    }
}

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(300.0), px(200.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_window, cx| cx.new(|_| Minimal),
        )
        .detach();
    });
}
