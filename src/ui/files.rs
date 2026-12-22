//! 文件页（M3-4）：文件管理器式布局——面包屑 + 可排序表头 + 三列行 + 状态栏 + 预览卡。
//! 鸿蒙 MTP 只映射媒体目录，条目少属设计如此（AGENTS 坑 #5），不写「读取失败」。

use gpui::{Context, Entity, div, prelude::*, px, uniform_list};

use crate::format::human_bytes;
use crate::mtp::list::{SortDir, SortKey};
use crate::state::AppState;
use crate::theme::Theme;
use crate::ui::RootView;
use crate::ui::components::ClickCb;
use crate::ui::components::button::{ButtonVariant, button, icon_button};
use crate::ui::icons;
use crate::ui::icons::Icon;

pub fn page(
    state: &AppState,
    this: Entity<RootView>,
    theme: &Theme,
    cw: f32,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    // 返回/刷新/面包屑都在顶栏（用户指定）；内容区只剩表头/列表/状态栏。
    // 确定性宽度：gpui flex 不缩到 min-content 以下，名字列用减法算，避免长文件名挤掉右栏。
    const PAD: f32 = 48.0; // 内容区 p_6 两侧
    const SIDEBAR: f32 = 248.0; // sidebar::WIDTH
    let panel_w = if state.preview.is_some() { 396.0 } else { 0.0 }; // 380 + gap 16
    let fm_avail = (cw - PAD - SIDEBAR - panel_w).max(400.0);
    let name_w = (fm_avail - 358.0).max(240.0);
    // 左栏＝文件管理器本体（flex_grow）；右栏＝预览面板（仅打开时出现）。
    // 不点预览时内容区整个留给文件管理器。
    let this_panel = this.clone();
    // M3-9：新建文件夹内联输入插在表头与列表之间。
    let mut kids: Vec<gpui::AnyElement> =
        vec![header(state, this.clone(), theme, name_w).into_any_element()];
    if state.new_folder_input.is_some() {
        kids.push(
            new_folder_row(state.new_folder_input.clone().unwrap(), theme).into_any_element(),
        );
    }
    if state.caps_hint {
        kids.push(caps_hint_card(theme, this.clone()).into_any_element());
    }
    kids.push(list(state, this.clone(), theme, name_w, cx).into_any_element());
    kids.push(crate::ui::transfers::panel(state, theme, this.clone()).into_any_element());
    kids.push(status_bar(state, theme).into_any_element());
    let fm = div()
        .w(px(fm_avail))
        .flex()
        .flex_col()
        .gap_2()
        .flex_grow(1.0)
        // M3-7 拖拽上传 + 目录镜像：文件直接入队；目录在设备侧建同名文件夹并镜像树。
        .on_drop::<gpui::ExternalPaths>({
            let this_drop = this.clone();
            move |paths: &gpui::ExternalPaths, _window, cx| {
                for p in paths.paths() {
                    let p = p.clone();
                    if p.is_file() {
                        this_drop.update(cx, |view, cx| view.start_upload(p, cx));
                    } else if p.is_dir() {
                        this_drop.update(cx, |view, cx| view.start_upload_dir(p, cx));
                    }
                }
            }
        })
        .children(kids);
    let row = div().w_full().h_full().flex().flex_row().gap_4().child(fm);
    if let Some(preview) = &state.preview {
        row.child(preview_panel(preview, theme, this_panel))
    } else {
        row
    }
    .into_any_element()
}

/// 表头：名称/大小/修改时间三列可点排序；当前列显示方向箭头。
fn header(
    state: &AppState,
    this: Entity<RootView>,
    theme: &Theme,
    name_w: f32,
) -> impl IntoElement {
    let column =
        |label: &str, key: SortKey, width: Option<f32>, right: bool, this: &Entity<RootView>| {
            let active = state.nav.sort_key == key;
            let arrow = if active {
                match state.nav.sort_dir {
                    SortDir::Asc => "↑",
                    SortDir::Desc => "↓",
                }
            } else {
                ""
            };
            let mut cell = div()
                .id(format!("sort-{:?}", key))
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .cursor_pointer()
                .text_size(theme.font_caption)
                .text_color(if active {
                    theme.text_secondary
                } else {
                    theme.text_tertiary
                })
                .child(label.to_string())
                .child(arrow.to_string());
            if right {
                cell = cell.justify_end();
            }
            if let Some(width) = width {
                cell = cell.w(px(width));
            } else {
                cell = cell.flex_grow(1.0);
            }
            let this = this.clone();
            cell.on_click(move |_, _, cx| {
                this.update(cx, |view, cx| view.set_sort(key, cx));
            })
        };

    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .child(column("名称", SortKey::Name, Some(name_w), false, &this))
        .child(column("大小", SortKey::Size, Some(96.0), true, &this))
        .child(column(
            "修改时间",
            SortKey::Modified,
            Some(150.0),
            false,
            &this,
        ))
        // M3-10：能力边界说明开关（媒体目录映射/写操作限制/厂商能力边界）。
        .child(div().flex_shrink_0().child({
            let this_caps = this.clone();
            icon_button(
                "caps-hint".to_string(),
                Icon::Info,
                16.0,
                true,
                theme,
                Some(Box::new(move |cx: &mut gpui::App| {
                    this_caps.update(cx, |view, cx| view.toggle_caps_hint(cx));
                })),
            )
        }))
        // M3-9：新建文件夹入口放表头尾（顶栏动作区保持用户指定的上传/返回/刷新）。
        .child(div().flex_shrink_0().child({
            let this_nf = this.clone();
            let theme_val = *theme;
            icon_button(
                "new-folder".to_string(),
                Icon::FolderPlus,
                16.0,
                true,
                theme,
                Some(Box::new(move |cx: &mut gpui::App| {
                    this_nf.update(cx, |view, cx| view.begin_new_folder(theme_val, cx));
                })),
            )
        }))
}

/// 状态栏：条目数 + 排序口径。
fn status_bar(state: &AppState, theme: &Theme) -> impl IntoElement {
    let sort_label = match (state.nav.sort_key, state.nav.sort_dir) {
        (SortKey::Name, SortDir::Asc) => "名称 ↑",
        (SortKey::Name, SortDir::Desc) => "名称 ↓",
        (SortKey::Size, SortDir::Asc) => "大小 ↑",
        (SortKey::Size, SortDir::Desc) => "大小 ↓",
        (SortKey::Modified, SortDir::Asc) => "修改时间 ↑",
        (SortKey::Modified, SortDir::Desc) => "修改时间 ↓",
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .text_size(theme.font_caption)
        .text_color(theme.text_tertiary)
        .child(format!("{} 项", state.nav.entries.len()))
        .child("·".to_string())
        .child("目录优先")
        .child("·".to_string())
        .child(format!("按 {sort_label} 排序"))
        // M3-9：增删改失败三句式进状态栏（danger 色突出）。
        .when_some(state.op_error.clone(), |el, err| {
            el.child(div().w(px(2.0))).child(
                div()
                    .text_size(theme.font_caption)
                    .text_color(theme.danger)
                    .child(err),
            )
        })
}

/// 列表主体：错误三句式 / 加载态 / 空目录 / 三列行四分支。
fn list(
    state: &AppState,
    this: Entity<RootView>,
    theme: &Theme,
    name_w: f32,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    if let Some(err) = &state.nav.error {
        return div()
            .text_size(theme.font_body)
            .text_color(theme.text_secondary)
            .child(err.clone())
            .into_any_element();
    }
    if state.nav.loading {
        return div()
            .text_size(theme.font_body)
            .text_color(theme.text_tertiary)
            .child("读取目录中…")
            .into_any_element();
    }
    if state.nav.entries.is_empty() {
        return div()
            .text_size(theme.font_body)
            .text_color(theme.text_tertiary)
            .child("空目录（鸿蒙 MTP 只映射媒体目录，条目少属正常）")
            .into_any_element();
    }

    // M3-5 虚拟列表：只渲染可见区间，万级条目不卡死。
    let count = state.nav.entries.len();
    let this_row = this.clone();
    let theme_val = *theme; // Theme 是 Copy，按值进 'static 闭包
    uniform_list(
        "file-list",
        count,
        cx.processor(move |this, range, _window, _cx| {
            let mut rows = Vec::new();
            for ix in range {
                if let Some(entry) = this.state.nav.entries.get(ix).cloned() {
                    let entry: crate::mtp::list::Entry = entry;
                    let handle: mtp_rs::ObjectHandle = entry.handle;
                    rows.push(row(
                        entry,
                        ix,
                        this_row.clone(),
                        theme_val,
                        name_w,
                        row_flags(
                            this.state.rename_handle == Some(handle),
                            this.state.rename_input.clone(),
                            this.state.delete_confirm == Some(handle),
                        ),
                    ));
                }
            }
            rows
        }),
    )
    .flex_grow(1.0)
    .w_full()
    .into_any_element()
}

/// 单行：图标 + 名称（flex）+ 大小（右对齐定宽）+ 修改时间（定宽）；
/// 目录点击下钻，文件点击预览。
/// M3-9 行内编辑态打包（clippy 参数上限）。
struct RowFlags {
    renaming: bool,
    rename_input: Option<Entity<crate::ui::components::text_input::TextInput>>,
    confirming: bool,
}

fn row_flags(
    renaming: bool,
    rename_input: Option<Entity<crate::ui::components::text_input::TextInput>>,
    confirming: bool,
) -> RowFlags {
    RowFlags {
        renaming,
        rename_input,
        confirming,
    }
}

fn row(
    entry: crate::mtp::list::Entry,
    idx: usize,
    this: Entity<RootView>,
    theme: Theme,
    name_w: f32,
    flags: RowFlags,
) -> impl IntoElement {
    let RowFlags {
        renaming,
        rename_input,
        confirming,
    } = flags;
    let icon = if entry.is_dir {
        Icon::Folder
    } else {
        Icon::File
    };
    let name = entry.name.clone();
    let size_text = human_bytes(entry.size);
    let modified_text = match entry.modified {
        Some(ref m) => crate::mtp::list::format_modified(m),
        None => "—".to_string(),
    };
    let is_dir = entry.is_dir;
    let handle = entry.handle;
    // M3-9：编辑/确认态下整行点击不下钻不预览，避免误触。
    let click_blocked = renaming || confirming;
    let entry_dl = entry.clone();
    let this_click = this.clone();
    let cb: ClickCb = Box::new(move |cx: &mut gpui::App| {
        if click_blocked {
            return;
        }
        if is_dir {
            this_click.update(cx, |view, cx| view.open_entry(&entry, cx));
        } else {
            this_click.update(cx, |view, cx| view.open_preview(&entry, cx));
        }
    });
    let this_dl = this.clone();
    let dl_cb: ClickCb = Box::new(move |cx: &mut gpui::App| {
        this_dl.update(cx, |view, cx| view.start_download(&entry_dl, cx));
    });
    let this_rn = this.clone();
    let rn_cb: ClickCb = Box::new(move |cx: &mut gpui::App| {
        this_rn.update(cx, |view, cx| view.begin_rename(handle, theme, cx));
    });
    let this_del = this.clone();
    let del_cb: ClickCb = Box::new(move |cx: &mut gpui::App| {
        this_del.update(cx, |view, cx| view.begin_delete(handle, cx));
    });
    let this_confirm = this.clone();
    let confirm_cb: ClickCb = Box::new(move |cx: &mut gpui::App| {
        this_confirm.update(cx, |view, cx| view.confirm_delete(handle, cx));
    });
    let this_cancel = this.clone();
    let cancel_cb: ClickCb = Box::new(move |cx: &mut gpui::App| {
        this_cancel.update(cx, |view, cx| view.cancel_edit(cx));
    });

    // M3-9：名称列在重命名态切内联输入框。
    let name_cell = if renaming {
        if let Some(input) = rename_input {
            div().w(px(name_w)).child(input)
        } else {
            div().w(px(name_w))
        }
    } else {
        div()
            .w(px(name_w))
            .text_ellipsis()
            .text_size(theme.font_body)
            .text_color(theme.text_primary)
            .child(name)
    };

    div()
        .id(format!("file-row-{idx}"))
        .w_full()
        .h(px(44.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .rounded(theme.radius_control)
        .hover(|s| s.bg(theme.bg_hover))
        .cursor_pointer()
        .on_click(move |_, _, cx| cb(cx))
        .child(icons::icon(icon, theme.text_tertiary, 16.0))
        .child(name_cell)
        .child(
            div()
                .w(px(96.0))
                .flex()
                .justify_end()
                .text_size(theme.font_caption)
                .text_color(theme.text_tertiary)
                .child(size_text),
        )
        .child(
            div()
                .w(px(150.0))
                .text_size(theme.font_caption)
                .text_color(theme.text_tertiary)
                .child(modified_text),
        )
        // M3-9：删除二次确认态换确认/取消小按钮；否则下载/重命名/删除三图标。
        .when(confirming, |el| {
            el.child(div().flex_shrink_0().child(button(
                format!("del-confirm-{idx}"),
                "确认删除",
                ButtonVariant::Danger,
                true,
                &theme,
                Some(confirm_cb),
            )))
            .child(div().flex_shrink_0().child(button(
                format!("del-cancel-{idx}"),
                "取消",
                ButtonVariant::Secondary,
                true,
                &theme,
                Some(cancel_cb),
            )))
        })
        .when(!confirming, |el| {
            el.child(div().flex_shrink_0().child(icon_button(
                format!("dl-{idx}"),
                Icon::Download,
                16.0,
                true,
                &theme,
                Some(dl_cb),
            )))
            .child(div().flex_shrink_0().child(icon_button(
                format!("rn-{idx}"),
                Icon::Pencil,
                16.0,
                true,
                &theme,
                Some(rn_cb),
            )))
            .child(div().flex_shrink_0().child(icon_button(
                format!("del-{idx}"),
                Icon::Trash,
                16.0,
                true,
                &theme,
                Some(del_cb),
            )))
        })
}

/// M3-10 能力边界卡：媒体目录映射说明；无「读取失败」类误导文案（AGENTS 坑 #5）。
fn caps_hint_card(theme: &Theme, this: Entity<RootView>) -> impl IntoElement {
    let this_close = this.clone();
    let close = button(
        "caps-close".to_string(),
        "知道了",
        ButtonVariant::Secondary,
        true,
        theme,
        Some(Box::new(move |cx: &mut gpui::App| {
            this_close.update(cx, |view, cx| view.toggle_caps_hint(cx));
        })),
    );
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .px_4()
        .py_3()
        .rounded(theme.radius_card)
        .border_1()
        .border_color(theme.border_default)
        .bg(theme.bg_card)
        .child(
            div()
                .text_size(theme.font_body)
                .text_color(theme.text_primary)
                .child("能力边界（鸿蒙 MTP 媒体视图）"),
        )
        .child(
            div()
                .text_size(theme.font_caption)
                .text_color(theme.text_secondary)
                .child("· 只映射媒体目录（相机/截图/微信等），看不到设备全盘——设计如此，不是读取失败。"),
        )
        .child(
            div()
                .text_size(theme.font_caption)
                .text_color(theme.text_secondary)
                .child("· 上传/重命名/删除在媒体视图可能被拒收：手机通知栏把 USB 模式切到「传输文件」后再试。"),
        )
        .child(
            div()
                .text_size(theme.font_caption)
                .text_color(theme.text_secondary)
                .child("· 备份、短信、联系人依赖厂商私有协议，本客户端不提供。"),
        )
        .child(div().flex().justify_end().child(close))
}

/// M3-9：新建文件夹内联输入行：输入框 + 操作提示。
fn new_folder_row(
    input: Entity<crate::ui::components::text_input::TextInput>,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .child(div().w(px(320.0)).child(input))
        .child(
            div()
                .text_size(theme.font_caption)
                .text_color(theme.text_tertiary)
                .child("Enter 确认 · Esc 取消"),
        )
}

/// 右栏预览面板：定宽竖卡；图片渲染 / 加载态 / 不支持说明 + 元数据。
fn preview_panel(
    preview: &crate::state::Preview,
    theme: &Theme,
    this: Entity<RootView>,
) -> impl IntoElement {
    let this_close = this.clone();
    let close = button(
        "preview-close".to_string(),
        "关闭",
        ButtonVariant::Secondary,
        true,
        theme,
        Some(Box::new(move |cx: &mut gpui::App| {
            this_close.update(cx, |view, cx| view.close_preview(cx));
        })),
    );

    let meta = format!(
        "{} · 修改 {}",
        human_bytes(preview.size),
        match preview.modified {
            Some(ref m) => crate::mtp::list::format_modified(m),
            None => "—".to_string(),
        }
    );

    let body = if preview.loading {
        div()
            .text_size(theme.font_body)
            .text_color(theme.text_tertiary)
            .child("下载预览中…")
            .into_any_element()
    } else if let Some(image) = &preview.image {
        div()
            .child(
                gpui::img(std::sync::Arc::new(image.clone()))
                    .max_w(px(340.0))
                    .max_h(px(520.0))
                    .rounded(theme.radius_control),
            )
            .into_any_element()
    } else if let Some(reason) = &preview.unsupported {
        div()
            .text_size(theme.font_body)
            .text_color(theme.text_secondary)
            .child(reason.clone())
            .into_any_element()
    } else {
        div().into_any_element()
    };

    div()
        .w(px(380.0))
        .h_full()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded(theme.radius_card)
        .border_1()
        .border_color(theme.border_default)
        .bg(theme.bg_card)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_grow(1.0)
                        .text_ellipsis()
                        .text_size(theme.font_body)
                        .text_color(theme.text_primary)
                        .child(preview.name.clone()),
                )
                // 关闭按钮不被长文件名挤压（gpui flex 不缩到 min-content 以下的镜像问题）。
                .child(div().flex_shrink_0().child(close)),
        )
        .child(
            div()
                .text_size(theme.font_caption)
                .text_color(theme.text_tertiary)
                .child(meta),
        )
        .child(body)
}
