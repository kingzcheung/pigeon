//! 应用状态、页面路由、传输队列（AGENTS 目录约定）。
//! M1-2：主题模式与持久化；M2 补设备状态机；M3 补传输队列。

use std::path::{Path, PathBuf};

use crate::theme::ThemeMode;

/// 配置文件路径：`~/Library/Application Support/Pigeon/settings.toml`。
/// 手写单键格式，不引入 serde（依赖清单受控，D-016）。
pub(crate) fn settings_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join("Library/Application Support/Pigeon/settings.toml")
}

/// 文件页面包屑层级（M3-4）；handle 为 None 表示根目录。
#[derive(Clone, Debug, PartialEq)]
pub struct Crumb {
    pub name: String,
    pub handle: Option<mtp_rs::ObjectHandle>,
}

/// 文件页导航状态（M3-4）：面包屑 + 当前目录条目 + 加载/错误态。
#[derive(Default)]
pub struct FileNav {
    /// 当前存储 id；0 = 未选定（MTP 未接通）。
    pub storage_id: u64,
    /// 面包屑栈；首项恒为根。
    pub crumbs: Vec<Crumb>,
    /// 当前目录条目（已排序）。
    pub entries: Vec<crate::mtp::list::Entry>,
    /// 排序列与方向（文件管理器式表头）。
    pub sort_key: crate::mtp::list::SortKey,
    pub sort_dir: crate::mtp::list::SortDir,
    /// 读目录进行中。
    pub loading: bool,
    /// 读目录失败的三句式文案。
    pub error: Option<String>,
}

/// 文件预览（点击文件行弹出）：图片类后台下载字节渲染；其余给元数据 + 不支持说明。
#[derive(Default)]
pub struct Preview {
    pub name: String,
    pub size: u64,
    pub modified: Option<(u16, u8, u8, u8, u8, u8)>,
    /// 图片字节下载中。
    pub loading: bool,
    /// 解码好的图片（仅支持格式）。
    pub image: Option<gpui::Image>,
    /// 不支持预览的三句式说明；None = 图片正常或加载中。
    pub unsupported: Option<String>,
}

pub struct AppState {
    pub theme_mode: ThemeMode,
    /// 当前页面（M1-3 最小路由；M1-6 容器化）。
    pub page: Page,
    /// 连接状态（M1-3 占位；M2 接真探针与状态机）。
    pub conn: ConnState,
    /// 配置写盘错误（设置页三句式提示；M1-6 从 RootView 收编）。
    pub save_error: Option<String>,
    /// 探针返回的设备信息（M2-2）；None = 未检测到设备。
    pub device: Option<crate::hdc::DeviceInfo>,
    /// 最近一次探针错误（空状态引导用）；探测成功清空。
    pub probe_error: Option<crate::hdc::HdcError>,
    /// 重启二次确认面板展开态（M2-4）。
    pub reboot_confirm: bool,
    /// MTP 存储枚举（M3-2）：概览容量回填数据源；空 = MTP 未连接。
    pub storages: Vec<crate::mtp::session::StorageView>,
    /// MTP 会话（M3-2/M3-4）：在线期间持有；文件页用克隆句柄读目录。
    pub mtp: Option<crate::mtp::session::MtpSession>,
    /// 文件页导航状态（M3-4）。
    pub nav: FileNav,
    /// 文件预览弹层（M3-4）；None = 未打开。
    pub preview: Option<Preview>,
    /// 下载目标目录（M3-6）；None = 首次下载弹系统选夹对话框。
    pub download_dir: Option<String>,
    /// 传输队列（M3-6）；UI 直接读 shared 原子值刷新进度，M3-8 扩明细。
    pub transfers: Vec<TransferItem>,
    /// M3-9 重命名目标（handle）；Some = 该行切内联输入框。
    pub rename_handle: Option<mtp_rs::ObjectHandle>,
    /// M3-9 内联输入实体（重命名）；确认/取消后清空。
    pub rename_input: Option<gpui::Entity<crate::ui::components::text_input::TextInput>>,
    /// M3-9 新建文件夹内联输入；None = 未在编辑。
    pub new_folder_input: Option<gpui::Entity<crate::ui::components::text_input::TextInput>>,
    /// M3-9 删除二次确认（handle）；Some = 该行显示确认/取消。
    pub delete_confirm: Option<mtp_rs::ObjectHandle>,
    /// M3-9 操作错误（三句式），状态栏展示；成功或新操作清空。
    pub op_error: Option<String>,
    /// M3-10 能力边界卡展开态（媒体目录说明）；默认收起。
    pub caps_hint: bool,
    /// M4-1 截图页状态；None = 未抓过。
    pub shot: Option<ShotView>,
    /// M4-2 应用列表状态。
    pub apps: AppListState,
    /// M4-3：安装/卸载结果。
    pub install: InstallState,
    /// M4-4：日志页状态。
    pub logs: LogState,
    /// M4-5：hdc 路径覆盖（None = 自动探测）；与 `hdc::paths` 全局槽同步。
    pub hdc_override: Option<std::path::PathBuf>,
    /// M4-3：待确认卸载的 bundle 名。
    pub uninstall_confirm: Option<String>,
}

/// M4-2 应用列表状态：bundle 名 + 搜索过滤（UI 侧实时）+ 加载/错误态。
/// M4-4 日志页状态：tail 行 + 级别/关键词过滤 + 耗时 + 原始文本（导出用）。
#[derive(Debug, Clone, Default)]
pub struct LogState {
    pub loading: bool,
    pub error: Option<String>,
    pub lines: Vec<crate::hdc::logs::LogLine>,
    pub raw: String,
    /// 级别过滤下限；None = 全部。
    pub min_level: Option<char>,
    pub filter: String,
    pub elapsed_ms: Option<u64>,
    pub loaded: bool,
}

/// M4-3：hap 安装/卸载共用结果槽（loading/消息/成败）。
#[derive(Debug, Clone, Default)]
pub struct InstallState {
    pub loading: bool,
    pub message: Option<String>,
    pub ok: bool,
}

#[derive(Default)]
pub struct AppListState {
    pub loading: bool,
    pub error: Option<String>,
    pub entries: Vec<String>,
    pub filter: String,
    /// 已加载过：避免每次切页重复抓（错误后重试走刷新按钮）。
    pub loaded: bool,
}

/// M4-1 截图视图状态：加载/字节解码结果/三句式错误/耗时/已保存路径。
pub struct ShotView {
    pub loading: bool,
    pub image: Option<gpui::Image>,
    /// 原始 JPEG 字节：保存/复制用，避免从 Image 反查。
    pub bytes: Option<Vec<u8>>,
    pub error: Option<String>,
    pub elapsed: Option<u128>,
    pub saved: Option<String>,
}

/// 传输方向（M3-7）：面板标签与清理路径不同。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TransferKind {
    Download,
    Upload,
}

/// 重试规格（M3-8）：Failed/Cancelled 项重跑需要源信息。
#[derive(Clone)]
pub enum RetrySpec {
    Download {
        entry: crate::mtp::list::Entry,
    },
    Upload {
        src: std::path::PathBuf,
        parent: Option<mtp_rs::ObjectHandle>,
    },
    /// 目录上传（拖文件夹）：引擎递归镜像整棵树；源/父目录与单文件同构。
    UploadDir {
        src: std::path::PathBuf,
        parent: Option<mtp_rs::ObjectHandle>,
    },
}

/// 传输队列里的一项（M3-6）：进度/终态都读 `shared` 原子值，不另存镜像。
pub struct TransferItem {
    pub id: u64,
    pub kind: TransferKind,
    pub name: String,
    pub dest: String,
    pub shared: std::sync::Arc<crate::mtp::transfer::TransferShared>,
    /// M3-8：瞬时速度 B/s（轮询线程按 200ms 差分算）。
    pub speed: f64,
    /// M3-8：上次轮询的 done 值，算速度用。
    pub last_done: u64,
    /// M3-8：重试规格；终态非空才可重试。
    pub retry: Option<RetrySpec>,
    /// 概览平均速度用：开始/结束时刻（poller 在 UI 线程写，不碰引擎）。
    pub started: Option<std::time::Instant>,
    pub ended: Option<std::time::Instant>,
}

/// 纯逻辑：上传终态后是否需要重载当前浏览目录？
/// （上传目标句柄 == 当前浏览目录句柄；根目录两边都是 None。
/// 取消/失败也算——可能已有部分文件落盘，列表同样要重拉。）
pub fn upload_hits_current(
    kind: TransferKind,
    retry: &RetrySpec,
    current: Option<mtp_rs::ObjectHandle>,
) -> bool {
    if kind != TransferKind::Upload {
        return false;
    }
    match retry {
        RetrySpec::Upload { parent, .. } | RetrySpec::UploadDir { parent, .. } => {
            *parent == current
        }
        RetrySpec::Download { .. } => false,
    }
}

/// 纯逻辑：会话平均速度 B/s；总时长非正返回 None（单测覆盖）。
pub fn avg_speed(total_bytes: u64, total_secs: f64) -> Option<f64> {
    if total_secs > 0.0 {
        Some(total_bytes as f64 / total_secs)
    } else {
        None
    }
}

impl AppState {
    /// 启动时读取；缺失或解析失败回退跟随系统，不报错。
    pub fn load() -> Self {
        Self::load_from(&settings_path())
    }

    pub fn load_from(path: &Path) -> Self {
        let parsed = std::fs::read_to_string(path)
            .ok()
            .map(|t| parse_settings(&t));
        let (theme_mode, download_dir, hdc_override) =
            parsed.unwrap_or((ThemeMode::System, None, None));
        let hdc_override = hdc_override
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_file());
        if let Some(p) = &hdc_override {
            crate::hdc::paths::set_hdc_override(Some(p.clone()));
        }
        Self {
            theme_mode,
            page: Page::default(),
            conn: ConnState::default(),
            save_error: None,
            device: None,
            probe_error: None,
            reboot_confirm: false,
            storages: Vec::new(),
            mtp: None,
            nav: FileNav::default(),
            preview: None,
            download_dir,
            transfers: Vec::new(),
            rename_handle: None,
            rename_input: None,
            new_folder_input: None,
            delete_confirm: None,
            op_error: None,
            caps_hint: false,
            shot: None,
            apps: AppListState::default(),
            install: InstallState::default(),
            uninstall_confirm: None,
            logs: LogState::default(),
            hdc_override,
        }
    }

    /// 切换时写盘；失败原因返回给 UI 做三句式提示。
    /// 切主题并写盘；失败记入 save_error（设置页展示三句式提示）。
    pub fn set_theme_mode(&mut self, mode: ThemeMode) {
        self.theme_mode = mode;
        self.save_error = self.save_to(&settings_path()).err();
    }

    /// M4-5：设置 hdc 覆盖（None = 恢复自动探测）；内存槽 + 写盘同步。
    pub fn set_hdc_override(&mut self, path: Option<std::path::PathBuf>) {
        self.hdc_override = path.clone();
        crate::hdc::paths::set_hdc_override(path);
        self.save_error = self.save_to(&settings_path()).err();
    }

    /// 记住下载目录（M3-6）；写盘失败不阻塞下载，只记 save_error。
    pub fn set_download_dir(&mut self, dir: &std::path::Path) {
        self.download_dir = Some(dir.display().to_string());
        self.save_error = self.save_to(&settings_path()).err();
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("配置目录创建失败：{e}"))?;
        }
        std::fs::write(
            path,
            format!(
                "theme = \"{}\"\n{}{}",
                self.theme_mode.as_str(),
                self.download_dir
                    .as_ref()
                    .map(|d| format!("download_dir = \"{d}\"\n"))
                    .unwrap_or_default(),
                self.hdc_override
                    .as_ref()
                    .map(|d| format!("hdc_path = \"{}\"\n", d.display()))
                    .unwrap_or_default()
            ),
        )
        .map_err(|e| format!("配置文件写入失败：{e}"))
    }
}

/// 解析单键 TOML 子集：只认 `theme = "xxx"` 与 `download_dir = "xxx"` 行，其余忽略。
fn parse_settings(text: &str) -> (ThemeMode, Option<String>, Option<String>) {
    let mut theme = ThemeMode::System;
    let mut dir = None;
    let mut hdc = None;
    for line in text.lines() {
        let rest = line.trim();
        if let Some(rest) = rest.strip_prefix("theme") {
            let rest = rest.trim_start().strip_prefix('=').unwrap_or("").trim();
            if let Some(mode) = rest
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .and_then(ThemeMode::parse)
            {
                theme = mode;
            }
        } else if let Some(rest) = rest.strip_prefix("hdc_path") {
            let rest = rest.trim_start().strip_prefix('=').unwrap_or("").trim();
            if let Some(value) = rest
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .filter(|v| !v.is_empty())
            {
                hdc = Some(value.to_string());
            }
        } else if let Some(rest) = rest.strip_prefix("download_dir") {
            let rest = rest.trim_start().strip_prefix('=').unwrap_or("").trim();
            if let Some(value) = rest
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .filter(|v| !v.is_empty())
            {
                dir = Some(value.to_string());
            }
        }
    }
    (theme, dir, hdc)
}

/// 页面路由（M1-3 最小路由；M1-6 容器化、切换无抖动）。
/// 计划 M1-3/M1-6 说「7 页」，但 5.4 只规格了 6 页（「关于」是设置页小节），
/// 先按 6 项导航落地，差异记在 PROGRESS。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Overview,
    Files,
    Apps,
    Logs,
    Settings,
}

impl Page {
    pub const ALL: [Page; 5] = [
        Page::Overview,
        Page::Files,
        Page::Apps,
        Page::Logs,
        Page::Settings,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Page::Overview => "概览",
            Page::Files => "文件",
            Page::Apps => "应用",
            Page::Logs => "日志",
            Page::Settings => "设置",
        }
    }

    /// 顶栏操作区（M1-4 页壳；真实行为在 M2/M3/M4 接入，见计划对应任务）。
    pub const fn topbar_actions(self) -> &'static [&'static str] {
        match self {
            Page::Overview | Page::Files | Page::Logs => &["刷新"],
            Page::Apps => &["安装应用"],
            Page::Settings => &[],
        }
    }

    /// 按连接状态的可用页面（计划 4.3 状态机表）。
    /// 解读：设置页承载 hdc 路径/下载目录等全局功能（M4-5），任何状态可用；
    /// 文件页在 HdcOnly 可点（页内显示引导，M2-5）；MtpBlocked 仅概览。
    pub const fn available_for(self, conn: ConnState) -> bool {
        // 概览是设备仪表盘与错误引导页（承载 M2-5 空状态），任何状态可用；
        // 设置承载全局功能，任何状态可用。
        if matches!(self, Page::Settings | Page::Overview) {
            return true;
        }
        match conn {
            ConnState::Ready => true,
            ConnState::HdcOnly => {
                matches!(self, Page::Overview | Page::Files | Page::Apps | Page::Logs)
            }
            ConnState::MtpBlocked => matches!(self, Page::Overview),
            ConnState::Disconnected => false,
        }
    }
}

/// 连接状态（计划 4.3 状态机）。M1-3 仅占位与 UI 映射；M2 接真探针。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
// Ready/MtpBlocked 由 M3（MTP 引擎）构造；M2 探针只产出 Disconnected/HdcOnly。
#[allow(dead_code)]
pub enum ConnState {
    #[default]
    Disconnected,
    HdcOnly,
    Ready,
    MtpBlocked,
}

/// 探针回写连接态：成功时只从「未连接」升到「受限」，
/// 不降级已建立的 MTP 态（Ready/MtpBlocked 由 MTP 引擎维护，用户反馈：
/// 能传文件却显示受限模式即此处的降级 bug）。
pub fn probe_conn(current: ConnState, probe_ok: bool) -> ConnState {
    if !probe_ok {
        return ConnState::Disconnected;
    }
    match current {
        ConnState::Ready | ConnState::MtpBlocked => current,
        _ => ConnState::HdcOnly,
    }
}

impl ConnState {
    /// 侧栏胶囊与临时调试控件的展示文案。
    pub const fn label(self) -> &'static str {
        match self {
            ConnState::Disconnected => "未连接",
            ConnState::HdcOnly => "受限模式",
            ConnState::Ready => "已连接",
            ConnState::MtpBlocked => "设备被占用",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 上传终态刷新判定：目标==当前目录才刷；异目录/下载不刷；根目录 None==None 也算。
    #[test]
    fn upload_hit_detection_for_dir_refresh() {
        let cur = Some(mtp_rs::ObjectHandle(42));
        let src = std::path::PathBuf::from("/tmp/x");
        let up = RetrySpec::Upload {
            src: src.clone(),
            parent: cur,
        };
        let updir = RetrySpec::UploadDir { src, parent: cur };
        let dl = RetrySpec::Download {
            entry: crate::mtp::list::Entry {
                handle: mtp_rs::ObjectHandle(1),
                name: "a".into(),
                is_dir: false,
                size: 0,
                modified: None,
            },
        };
        assert!(upload_hits_current(TransferKind::Upload, &up, cur));
        assert!(upload_hits_current(TransferKind::Upload, &updir, cur));
        assert!(!upload_hits_current(
            TransferKind::Upload,
            &updir,
            Some(mtp_rs::ObjectHandle(43))
        ));
        assert!(!upload_hits_current(TransferKind::Download, &dl, cur));
        // 根目录：两边 None 命中；目标非 None 当前 None 不命中。
        let up_root = RetrySpec::UploadDir {
            src: std::path::PathBuf::from("/tmp/x"),
            parent: None,
        };
        assert!(upload_hits_current(TransferKind::Upload, &up_root, None));
        assert!(!upload_hits_current(TransferKind::Upload, &up, None));
    }

    /// 纯逻辑必须有单测（AGENTS）：存读往返。
    #[test]
    fn save_load_roundtrip() {
        let dir = std::env::temp_dir().join("pigeon-theme-test");
        let path = dir.join("settings.toml");
        let state = AppState {
            theme_mode: ThemeMode::Dark,
            page: Page::default(),
            conn: ConnState::default(),
            save_error: None,
            device: None,
            probe_error: None,
            reboot_confirm: false,
            storages: Vec::new(),
            mtp: None,
            nav: FileNav::default(),
            preview: None,
            download_dir: Some("/tmp/pigeon-dl".to_string()),
            transfers: Vec::new(),
            rename_handle: None,
            rename_input: None,
            new_folder_input: None,
            delete_confirm: None,
            op_error: None,
            caps_hint: false,
            shot: None,
            apps: AppListState::default(),
            install: InstallState::default(),
            uninstall_confirm: None,
            logs: LogState::default(),
            hdc_override: None,
        };
        state.save_to(&path).expect("临时目录写入应成功");
        assert_eq!(AppState::load_from(&path).theme_mode, ThemeMode::Dark);
        assert_eq!(
            AppState::load_from(&path).download_dir.as_deref(),
            Some("/tmp/pigeon-dl")
        );
        std::fs::remove_file(&path).ok();
        std::fs::remove_dir(&dir).ok();
    }

    /// 损坏/非法值回退跟随系统，不让启动失败。
    #[test]
    fn corrupt_settings_fall_back_to_system() {
        let path = std::env::temp_dir().join("pigeon-theme-broken.toml");
        std::fs::write(&path, "theme = \"purple\"\nrandom = 1\n").unwrap();
        assert_eq!(AppState::load_from(&path).theme_mode, ThemeMode::System);
        std::fs::remove_file(&path).ok();
    }

    /// 顶栏操作区映射（M1-4）；纯逻辑必须有单测。
    #[test]
    fn topbar_actions_per_page() {
        assert_eq!(Page::Overview.topbar_actions(), ["刷新"]);
        assert_eq!(Page::Files.topbar_actions(), ["刷新"]);
        assert_eq!(Page::Apps.topbar_actions(), ["安装应用"]);
        assert_eq!(Page::Logs.topbar_actions(), ["刷新"]);
        assert_eq!(Page::Settings.topbar_actions(), [] as [&str; 0]);
    }

    /// 可用页面矩阵（计划 4.3 状态机表）；纯逻辑必须有单测。
    #[test]
    fn available_pages_per_conn_state() {
        // 未连接：设置 + 概览（错误引导页）可用
        for page in Page::ALL {
            assert_eq!(
                page.available_for(ConnState::Disconnected),
                matches!(page, Page::Settings | Page::Overview)
            );
        }
        // 受限模式：概览/文件/应用/日志可用
        // 探针不降级 MTP 态（用户反馈的受限模式 bug 回归）。
        assert_eq!(
            probe_conn(ConnState::Disconnected, true),
            ConnState::HdcOnly
        );
        assert_eq!(probe_conn(ConnState::HdcOnly, true), ConnState::HdcOnly);
        assert_eq!(probe_conn(ConnState::Ready, true), ConnState::Ready);
        assert_eq!(
            probe_conn(ConnState::MtpBlocked, true),
            ConnState::MtpBlocked
        );
        assert_eq!(probe_conn(ConnState::Ready, false), ConnState::Disconnected);

        assert_eq!(avg_speed(100, 2.0), Some(50.0));
        assert!(avg_speed(100, 0.0).is_none());
        assert!(avg_speed(0, -1.0).is_none());

        assert!(Page::Overview.available_for(ConnState::HdcOnly));
        assert!(Page::Files.available_for(ConnState::HdcOnly));
        assert!(Page::Apps.available_for(ConnState::HdcOnly));
        assert!(Page::Logs.available_for(ConnState::HdcOnly));
        // 被占用：仅概览（+设置）
        assert!(Page::Overview.available_for(ConnState::MtpBlocked));
        assert!(!Page::Files.available_for(ConnState::MtpBlocked));
        // 已连接：全开
        for page in Page::ALL {
            assert!(page.available_for(ConnState::Ready));
        }
        // 设置页任何状态可用（全局功能入口）
        for conn in [
            ConnState::Disconnected,
            ConnState::HdcOnly,
            ConnState::Ready,
            ConnState::MtpBlocked,
        ] {
            assert!(Page::Settings.available_for(conn));
        }
    }
}
