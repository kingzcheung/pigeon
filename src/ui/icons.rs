//! lucide 图标子集嵌入与主题着色。
//! 许可证 ISC（见 `assets/icons/LICENSE`）；新增图标：下载到 `assets/icons/` 并在 `Icon` 注册。
//! gpui 的 `Svg` 元素没有独立 tint 参数：paint 只在 `style.text.color` 有值时渲染，
//! 并把该颜色交给 resvg 解析 `currentColor`（未设文字色则静默不画）；
//! 布局尺寸取 gpui style 而非 SVG 固有尺寸，需用 `.w()/.h()` 显式给尺寸。
//! 数据交给 `Svg::data`（gpui 按数据哈希缓存渲染结果）。

use gpui::{Rgba, Styled, Svg, px, svg};

use crate::state::Page;

/// 图标名（lucide 子集；只注册当前已接入的，按需扩充）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Dashboard,
    Folder,
    File,
    Apps,
    Camera,
    Logs,
    Settings,
    Refresh,
    Download,
    ChevronRight,
    ChevronDown,
    Close,
    Info,
    Check,
    Pencil,
    Trash,
    FolderPlus,
}

impl Icon {
    const fn source(self) -> &'static str {
        match self {
            Icon::Dashboard => include_str!("../../assets/icons/layout-dashboard.svg"),
            Icon::Folder => include_str!("../../assets/icons/folder.svg"),
            Icon::File => include_str!("../../assets/icons/file.svg"),
            Icon::Apps => include_str!("../../assets/icons/layout-grid.svg"),
            Icon::Camera => include_str!("../../assets/icons/camera.svg"),
            Icon::Logs => include_str!("../../assets/icons/scroll-text.svg"),
            Icon::Settings => include_str!("../../assets/icons/settings.svg"),
            Icon::Refresh => include_str!("../../assets/icons/refresh-cw.svg"),
            Icon::Download => include_str!("../../assets/icons/download.svg"),
            Icon::ChevronRight => include_str!("../../assets/icons/chevron-right.svg"),
            Icon::ChevronDown => include_str!("../../assets/icons/chevron-down.svg"),
            Icon::Close => include_str!("../../assets/icons/x.svg"),
            Icon::Info => include_str!("../../assets/icons/info.svg"),
            Icon::Check => include_str!("../../assets/icons/check.svg"),
            Icon::Pencil => include_str!("../../assets/icons/pencil.svg"),
            Icon::Trash => include_str!("../../assets/icons/trash-2.svg"),
            Icon::FolderPlus => include_str!("../../assets/icons/folder-plus.svg"),
        }
    }
}

/// 生成着色后的 SVG 元素；`color` 同时作为 lucide `currentColor` 的解析色。
pub fn icon(name: Icon, color: Rgba, size: f32) -> Svg {
    svg()
        .data(name.source().as_bytes())
        .text_color(color)
        .w(px(size))
        .h(px(size))
}

/// 页面 → 导航图标。
pub fn for_page(page: Page) -> Icon {
    match page {
        Page::Overview => Icon::Dashboard,
        Page::Files => Icon::Folder,
        Page::Apps => Icon::Apps,
        Page::Logs => Icon::Logs,
        Page::Settings => Icon::Settings,
    }
}

/// 顶栏操作标签 → 图标（与 `Page::topbar_actions` 保持同步）。
pub fn for_action(page: Page, label: &str) -> Option<Icon> {
    match (page, label) {
        (Page::Overview | Page::Files | Page::Logs, "刷新") => Some(Icon::Refresh),
        (Page::Apps, "安装应用") => Some(Icon::Download),
        _ => None,
    }
}
