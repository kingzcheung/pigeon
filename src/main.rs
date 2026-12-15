//! 斑鸠助手（Pigeon）入口：窗口参数、退出策略、启动流程（AGENTS 目录约定）。

mod appnames;
mod format;
mod hdc;
mod mtp;
mod state;
mod theme;
mod ui;

use crate::ui::components::text_input::{
    Backspace, Cancel, Confirm, Delete, End, Home, Left, Right,
};
use gpui::{
    App, AppContext, Bounds, KeyBinding, QuitMode, TaskExt, TitlebarOptions, WindowBounds,
    WindowOptions, px, size,
};

fn main() {
    // --probe 诊断模式：只探测设备并打印信息，不开窗口（M0-3 验收与日后排障用）
    if std::env::args().any(|arg| arg == "--probe") {
        match hdc::probe() {
            Ok(out) => {
                println!("hdc 路径: {}", out.hdc_path.display());
                println!("序列号: {}", out.device.serial);
                println!("名称: {}", out.device.name);
                println!("型号: {}", out.device.model);
                println!("API 级别: {}", out.device.api_level);
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }

    gpui_platform::application()
        // macOS 默认是 Explicit（⌘Q 才退出）；我们要关窗即退，符合桌面工具习惯
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            // M3-9：内联输入框的确认/取消键（enter/escape）；无输入框聚焦时 action 空转。
            // 编辑键同理：actions! 只声明 action，不绑键就永远不派发（退格失效的根因）。
            cx.bind_keys([
                KeyBinding::new("enter", Confirm, None),
                KeyBinding::new("escape", Cancel, None),
                KeyBinding::new("backspace", Backspace, None),
                KeyBinding::new("delete", Delete, None),
                KeyBinding::new("left", Left, None),
                KeyBinding::new("right", Right, None),
                KeyBinding::new("home", Home, None),
                KeyBinding::new("end", End, None),
            ]);
            // 窗口 1180×780、最小 960×640（开发计划 5.1）
            let bounds = Bounds::centered(None, size(px(1180.0), px(780.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(960.0), px(640.0))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("斑鸠助手".into()),
                        // 透明标题栏：顶栏自绘，红绿灯左侧留 12px 避让（M1-4 实现）
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    cx.new(|cx| {
                        // M1-2：系统外观变化时 gpui 不自动重绘，订阅后通知根视图重解析主题
                        cx.observe_window_appearance(window, |_view, _window, cx| {
                            cx.notify();
                        })
                        .detach();
                        ui::RootView::new(cx)
                    })
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
