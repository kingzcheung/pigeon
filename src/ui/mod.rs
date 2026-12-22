//! UI 视图：只做渲染与事件转发（AGENTS 分层约定）。
//! M1-3：根视图 = 侧栏 + 内容区；占位页壳与临时调试控件将在 M1-4/6 被顶栏、路由容器替换。

use gpui::{Context, Focusable, Render, TaskExt, Window, div, prelude::*};
use std::time::Duration;

use crate::hdc::{HdcError, ProbeOutput};

pub mod apps;
pub mod components;
pub mod empty_states;
pub mod files;
pub mod icons;
pub mod logs;
pub mod overview;
pub mod pages;
pub mod screenshot;
pub mod sidebar;
pub mod topbar;
pub mod transfers;

use crate::state::{AppState, ConnState, Page};
use crate::theme::{self, Theme, ThemeMode};

/// M3-9：MTP 离线时增删改的统一三句式提示。
const MTP_OFFLINE_MSG: &str = "发生了什么：设备当前未连接。为什么：MTP 会话已释放（拔线或切回仅充电）。现在做什么：重插 USB 并在手机通知栏选「传输文件」后重试。";

pub struct RootView {
    pub state: AppState,
    /// 顶栏操作触发记录（M1-4 页壳行为；M2-M4 接真实逻辑后改为 Toast）。
    last_action: Option<String>,
    /// 探针轮询任务句柄（M2-2）；持有以防任务被提前回收。
    // 句柄只持有不读；主动取消在 M2-6 回归需要时再接。
    #[allow(dead_code)]
    probe_task: gpui::Task<()>,
    /// 目录读取任务句柄（M3-4）；持有防提前回收，新一轮覆盖旧轮。
    #[allow(dead_code)]
    load_task: Option<gpui::Task<()>>,
    /// 预览下载任务句柄；持有防提前回收。
    #[allow(dead_code)]
    preview_task: Option<gpui::Task<()>>,
    /// 下载任务句柄列表（M3-6）；持有防提前回收，终态后不主动清理（量小）。
    #[allow(dead_code)]
    download_tasks: Vec<gpui::Task<()>>,
    /// M3-8 串行 worker：消费队列，保证同时只跑一个传输。
    transfer_worker: Option<gpui::Task<()>>,
    /// M3-8 进度/速度轮询（200ms）；全终态自停，新入队再启。
    transfer_poller: Option<gpui::Task<()>>,
    /// M3-9 新建输入框后置焦点标记（render 里有 window 才能 focus）。
    pending_focus: bool,
    /// M3-9 增删改后台任务句柄（持有防提前回收）。
    op_tasks: Vec<gpui::Task<()>>,
    /// M4-2 应用页搜索框实体：住视图字段而非 AppState，避免 render 里经 entity map 递归更新。
    apps_search: Option<gpui::Entity<crate::ui::components::text_input::TextInput>>,
    /// 搜索框 observer 订阅必须活过 render：局部变量会被 drop、观察立即失效。
    input_subs: Vec<gpui::Subscription>,
    /// M4-4：日志页搜索框（render 里懒建，同 apps_search 模式）。
    logs_search: Option<gpui::Entity<crate::ui::components::text_input::TextInput>>,
}

impl RootView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // 启动时读配置；缺失或损坏回退跟随系统（AppState::load 内部兜底）
        let mut state = AppState::load();
        // 启动即未连接：默认页概览不可用，归位到设置（4.3：仅设置可用）
        if !state.page.available_for(state.conn) {
            state.page = Page::Settings;
        }
        let probe_task = Self::start_probe_loop(cx);
        Self {
            state,
            last_action: None,
            probe_task,
            load_task: None,
            preview_task: None,
            download_tasks: Vec::new(),
            transfer_worker: None,
            transfer_poller: None,
            pending_focus: false,
            op_tasks: Vec::new(),
            apps_search: None,
            input_subs: Vec::new(),
            logs_search: None,
        }
    }

    /// M2-2：2s 顺序轮询探针（上轮结束才下轮，不堆积）；
    /// 任务随视图销毁回收；探针在后台线程跑，UI 线程只做差量回写。
    fn start_probe_loop(cx: &mut Context<Self>) -> gpui::Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                let result = cx
                    .background_executor()
                    .spawn(async move { crate::hdc::probe() })
                    .await;
                let device_online = result.is_ok();
                this.update(cx, |view, cx| view.apply_probe(result, cx))
                    .ok();
                // M3-2：在线挂 MTP 会话、断开即释放；会话住 AppState，文件页用克隆句柄读目录。
                if device_online {
                    let already = this
                        .update(cx, |view, _| view.state.mtp.is_some())
                        .unwrap_or(true);
                    if !already {
                        let opened = cx
                            .background_executor()
                            .spawn(async move {
                                let s = crate::mtp::session::MtpSession::open()?;
                                let st = s.storages()?;
                                Ok::<_, crate::mtp::session::MtpError>((s, st))
                            })
                            .await;
                        match opened {
                            Ok((s, st)) => {
                                this.update(cx, |view, cx| view.attach_mtp(s, st, cx)).ok();
                            }
                            // MTP 打开失败：独占=被占用；其余维持受限模式（hdc 仍通）。
                            Err(err) => {
                                this.update(cx, |view, cx| {
                                    use crate::mtp::session::MtpError;
                                    view.state.conn = match err {
                                        MtpError::Exclusive => ConnState::MtpBlocked,
                                        _ => ConnState::HdcOnly,
                                    };
                                    if !view.state.page.available_for(view.state.conn) {
                                        view.state.page = crate::state::Page::Settings;
                                    }
                                    cx.notify();
                                })
                                .ok();
                            }
                        }
                    }
                } else {
                    this.update(cx, |view, cx| view.detach_mtp(cx)).ok();
                }
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
        })
    }

    /// M3-2/M3-4：挂 MTP 会话并回写存储；文件页初始化面包屑并读根目录。
    pub(crate) fn attach_mtp(
        &mut self,
        session: crate::mtp::session::MtpSession,
        storages: Vec<crate::mtp::session::StorageView>,
        cx: &mut Context<Self>,
    ) {
        if self.state.mtp.is_some() {
            return;
        }
        let storage_id = storages
            .iter()
            .max_by_key(|s| s.total)
            .map(|s| s.id)
            .unwrap_or(0);
        self.state.mtp = Some(session);
        self.state.storages = storages;
        // MTP 接通即升级「已连接」；受限模式只留给 MTP 没通的情形。
        self.state.conn = ConnState::Ready;
        self.state.nav = crate::state::FileNav {
            storage_id,
            crumbs: vec![crate::state::Crumb {
                name: "内部存储".to_string(),
                handle: None,
            }],
            entries: Vec::new(),
            sort_key: Default::default(),
            sort_dir: Default::default(),
            loading: true,
            error: None,
        };
        cx.notify();
        self.load_dir(cx);
    }

    /// M3-2：断开释放会话（消费式 close，防残留）；导航与存储清空。
    pub(crate) fn detach_mtp(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.state.mtp.take() else {
            return;
        };
        std::mem::drop(cx.background_executor().spawn(async move {
            session.close().ok();
        }));
        self.state.storages = Vec::new();
        self.state.nav = Default::default();
        cx.notify();
    }

    /// M3-4：后台读当前目录并差量回写；UI 线程不碰 MTP。
    pub(crate) fn load_dir(&mut self, cx: &mut Context<Self>) {
        let Some(device) = self.state.mtp.as_ref().map(|s| s.device_clone()) else {
            return;
        };
        let storage_id = self.state.nav.storage_id;
        let parent = self.state.nav.crumbs.last().and_then(|c| c.handle);
        self.state.nav.loading = true;
        self.state.nav.error = None;
        cx.notify();
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::mtp::list::list_dir(&device, storage_id, parent) })
                .await;
            this.update(cx, |view, cx| {
                view.state.nav.loading = false;
                match result {
                    Ok(mut entries) => {
                        crate::mtp::list::sort_entries(
                            &mut entries,
                            view.state.nav.sort_key,
                            view.state.nav.sort_dir,
                        );
                        view.state.nav.entries = entries;
                        view.state.nav.error = None;
                    }
                    Err(e) => {
                        view.state.nav.entries = Vec::new();
                        view.state.nav.error = Some(format!("{e}"));
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// M3-4：面包屑跳转到第 idx 层。
    pub(crate) fn nav_to(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx + 1 < self.state.nav.crumbs.len() {
            self.state.nav.crumbs.truncate(idx + 1);
            self.load_dir(cx);
        }
    }

    /// M3-4：返回上一级（根目录不再退）。
    pub(crate) fn nav_up(&mut self, cx: &mut Context<Self>) {
        if self.state.nav.crumbs.len() > 1 {
            self.state.nav.crumbs.pop();
            self.load_dir(cx);
        }
    }

    /// M3-4：打开子目录（文件行点击）。
    pub(crate) fn open_entry(&mut self, entry: &crate::mtp::list::Entry, cx: &mut Context<Self>) {
        if entry.is_dir {
            self.state.nav.crumbs.push(crate::state::Crumb {
                name: entry.name.clone(),
                handle: Some(entry.handle),
            });
            self.load_dir(cx);
        }
    }

    /// M3-4：表头点击排序；同列再点反转方向（目录优先不变）。
    pub(crate) fn set_sort(&mut self, key: crate::mtp::list::SortKey, cx: &mut Context<Self>) {
        use crate::mtp::list::SortDir;
        if self.state.nav.sort_key == key {
            self.state.nav.sort_dir = match self.state.nav.sort_dir {
                SortDir::Asc => SortDir::Desc,
                SortDir::Desc => SortDir::Asc,
            };
        } else {
            self.state.nav.sort_key = key;
            self.state.nav.sort_dir = SortDir::Asc;
        }
        crate::mtp::list::sort_entries(
            &mut self.state.nav.entries,
            self.state.nav.sort_key,
            self.state.nav.sort_dir,
        );
        cx.notify();
    }

    /// M3-7：顶栏「上传」：rfd 选文件（可多选）后逐个入队。
    pub(crate) fn start_upload_pick(&mut self, cx: &mut Context<Self>) {
        // 对话框放任务里跑（同下载：避免 update_entity 内模态 abort）。
        self.download_tasks.push(cx.spawn(async move |this, cx| {
            let Some(paths) = rfd::FileDialog::new()
                .set_title("选择要上传的文件")
                .pick_files()
            else {
                return;
            };
            for p in paths {
                let _ = this.update(cx, |v, cx| v.start_upload(p, cx));
            }
        }));
    }

    /// M3-7：上传本地文件到当前目录：流式 256KB 分块 + 取消/失败清理。
    pub(crate) fn start_upload(&mut self, src: std::path::PathBuf, cx: &mut Context<Self>) {
        if !src.is_file() {
            return;
        }
        if self.state.mtp.is_none() {
            return;
        }
        let parent = self.state.nav.crumbs.last().and_then(|c| c.handle);
        let dir_name = self
            .state
            .nav
            .crumbs
            .last()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "内部存储".to_string());
        let shared = crate::mtp::transfer::TransferShared::new(0);
        let id = self.state.transfers.last().map(|t| t.id + 1).unwrap_or(1);
        let name = src
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "upload".to_string());
        self.state.transfers.push(crate::state::TransferItem {
            id,
            kind: crate::state::TransferKind::Upload,
            name,
            dest: format!("上传到：{dir_name}"),
            shared: shared.clone(),
            speed: 0.0,
            last_done: 0,
            started: None,
            ended: None,
            retry: Some(crate::state::RetrySpec::Upload {
                src: src.clone(),
                parent,
            }),
        });
        cx.notify();
        self.pump_transfers(cx);
    }

    /// 目录上传（拖文件夹进文件页）：设备侧建同名文件夹、镜像树、逐文件流式；
    /// 一个队列项（进度按总字节累计），避免面板被逐文件条目炸满。
    pub(crate) fn start_upload_dir(&mut self, src: std::path::PathBuf, cx: &mut Context<Self>) {
        if !src.is_dir() {
            return;
        }
        if self.state.mtp.is_none() {
            return;
        }
        let parent = self.state.nav.crumbs.last().and_then(|c| c.handle);
        let dir_name = self
            .state
            .nav
            .crumbs
            .last()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "内部存储".to_string());
        let shared = crate::mtp::transfer::TransferShared::new(0);
        let id = self.state.transfers.last().map(|t| t.id + 1).unwrap_or(1);
        let name = src
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "upload".to_string());
        self.state.transfers.push(crate::state::TransferItem {
            id,
            kind: crate::state::TransferKind::Upload,
            name,
            dest: format!("上传到：{dir_name}"),
            shared: shared.clone(),
            speed: 0.0,
            last_done: 0,
            started: None,
            ended: None,
            retry: Some(crate::state::RetrySpec::UploadDir {
                src: src.clone(),
                parent,
            }),
        });
        cx.notify();
        self.pump_transfers(cx);
    }

    /// M3-6：下载到目标目录；首次弹系统选夹对话框并记住（配置持久化）。
    pub(crate) fn start_download(
        &mut self,
        entry: &crate::mtp::list::Entry,
        cx: &mut Context<Self>,
    ) {
        if entry.is_dir {
            return;
        }
        match self.state.download_dir.as_deref() {
            Some(d) if std::path::Path::new(d).is_dir() => {
                self.run_download_with_dir(std::path::PathBuf::from(d), entry, cx);
            }
            // rfd 模态不能在 update_entity 回调里跑：AppCell 可变借用未释放时
            // 模态循环排主队列，探针任务的 entity update 撞 borrow_mut 直接 abort。
            // 放任务里跑，等当前 update 结束再弹。
            _ => {
                let entry = entry.clone();
                self.download_tasks.push(cx.spawn(async move |this, cx| {
                    let Some(dir) = rfd::FileDialog::new()
                        .set_title("选择下载目标目录")
                        .pick_folder()
                    else {
                        return;
                    };
                    let _ = this.update(cx, |v, cx| v.run_download_with_dir(dir, &entry, cx));
                }));
            }
        }
    }

    /// 下载落地方：目录已定（配置或对话框结果），入队 + 后台任务。
    pub(crate) fn run_download_with_dir(
        &mut self,
        dir: std::path::PathBuf,
        entry: &crate::mtp::list::Entry,
        cx: &mut Context<Self>,
    ) {
        if self.state.download_dir.as_deref() != Some(dir.to_string_lossy().as_ref()) {
            self.state.set_download_dir(&dir);
        }
        if self.state.mtp.is_none() {
            return;
        }
        let dest = crate::mtp::transfer::resolve_dest(&dir, &entry.name);
        let shared = crate::mtp::transfer::TransferShared::new(entry.size);
        let id = self.state.transfers.last().map(|t| t.id + 1).unwrap_or(1);
        self.state.transfers.push(crate::state::TransferItem {
            id,
            kind: crate::state::TransferKind::Download,
            name: entry.name.clone(),
            dest: dest.display().to_string(),
            shared: shared.clone(),
            speed: 0.0,
            last_done: 0,
            started: None,
            ended: None,
            retry: Some(crate::state::RetrySpec::Download {
                entry: entry.clone(),
            }),
        });
        cx.notify();
        self.pump_transfers(cx);
    }

    /// M3-8：确保串行 worker 与进度轮询在跑；入队后调。
    fn pump_transfers(&mut self, cx: &mut Context<Self>) {
        use std::sync::atomic::Ordering;
        if self.transfer_worker.is_none() {
            self.transfer_worker = Some(cx.spawn(async move |this, cx| {
                loop {
                    let Ok(Some(job)) = this.update(cx, |v, _| v.claim_next()) else {
                        break;
                    };
                    job.run().await;
                }
                let _ = this.update(cx, |v, cx| {
                    v.transfer_worker = None;
                    cx.notify();
                });
            }));
        }
        if self.transfer_poller.is_none() {
            self.transfer_poller = Some(cx.spawn(async move |this, cx| {
                let exec = cx.background_executor().clone();
                loop {
                    exec.timer(Duration::from_millis(200)).await;
                    let alive = this
                        .update(cx, |v, cx| {
                            let mut any = false;
                            // 当前浏览目录在循环前读：循环里再读 v.state.nav 会撞 &mut 借用。
                            let cur_dir = v.state.nav.crumbs.last().and_then(|c| c.handle);
                            let mut refresh_dir = false;
                            for item in &mut v.state.transfers {
                                let done = item.shared.done.load(Ordering::Relaxed);
                                item.speed = done.saturating_sub(item.last_done) as f64 / 0.2;
                                item.last_done = done;
                                let fin = item.shared.finished();
                                if fin {
                                    if item.ended.is_none() {
                                        item.ended = Some(std::time::Instant::now());
                                        // 落在当前浏览目录的上传刚终态 → 重载列表，
                                        // 不靠手动刷新才看得到新文件/新目录。
                                        if let Some(spec) = &item.retry
                                            && crate::state::upload_hits_current(
                                                item.kind, spec, cur_dir,
                                            )
                                        {
                                            refresh_dir = true;
                                        }
                                    }
                                } else {
                                    any = true;
                                    if item.started.is_none() {
                                        // 锁只读不 unwrap（UI 线程禁 panic）。
                                        let running = item
                                            .shared
                                            .state
                                            .lock()
                                            .map(|g| {
                                                matches!(
                                                    *g,
                                                    crate::mtp::transfer::TransferState::Running
                                                )
                                            })
                                            .unwrap_or(false);
                                        if running {
                                            item.started = Some(std::time::Instant::now());
                                        }
                                    }
                                }
                            }
                            if refresh_dir {
                                v.load_dir(cx);
                            }
                            if any {
                                cx.notify();
                            }
                            any
                        })
                        .unwrap_or(false);
                    if !alive {
                        break;
                    }
                }
                let _ = this.update(cx, |v, cx| {
                    v.transfer_poller = None;
                    cx.notify();
                });
            }));
        }
    }

    /// M3-8：领下一个排队项；排队中取消的直接终态不占 worker。
    fn claim_next(&mut self) -> Option<TransferJob> {
        use crate::mtp::transfer::TransferState;
        use crate::state::{RetrySpec, TransferKind};
        use std::sync::atomic::Ordering;
        let device = self.state.mtp.as_ref().map(|s| s.device_clone())?;
        let storage_id = self.state.nav.storage_id;
        for item in &self.state.transfers {
            let st = *item.shared.state.lock().expect("共享锁不应中毒");
            if st != TransferState::Queued {
                continue;
            }
            if item.shared.cancel.load(Ordering::Relaxed) {
                *item.shared.state.lock().expect("共享锁不应中毒") = TransferState::Cancelled;
                *item.shared.detail.lock().expect("共享锁不应中毒") =
                    Some("已取消：未进入传输。".into());
                continue;
            }
            let spec = item.retry.clone();
            let job = match (item.kind, spec) {
                (TransferKind::Download, Some(RetrySpec::Download { entry, .. })) => {
                    TransferJob::Download {
                        device: device.clone(),
                        storage_id,
                        handle: entry.handle,
                        dest: std::path::PathBuf::from(&item.dest),
                        shared: item.shared.clone(),
                    }
                }
                (TransferKind::Upload, Some(RetrySpec::Upload { src, parent })) => {
                    TransferJob::Upload {
                        device: device.clone(),
                        storage_id,
                        parent,
                        src,
                        shared: item.shared.clone(),
                    }
                }
                (TransferKind::Upload, Some(RetrySpec::UploadDir { src, parent })) => {
                    TransferJob::UploadDir {
                        device: device.clone(),
                        storage_id,
                        parent,
                        src,
                        shared: item.shared.clone(),
                    }
                }
                _ => continue,
            };
            return Some(job);
        }
        None
    }

    /// M3-8：重试终态项：换全新 shared（清取消标志/进度），重新入队。
    pub(crate) fn retry_transfer(&mut self, id: u64, cx: &mut Context<Self>) {
        use crate::mtp::transfer::TransferState;
        let ok = self.state.transfers.iter_mut().any(|t| {
            if t.id != id {
                return false;
            }
            let st = *t.shared.state.lock().expect("共享锁不应中毒");
            if st != TransferState::Failed && st != TransferState::Cancelled {
                return false;
            }
            let total_hint = match &t.retry {
                Some(crate::state::RetrySpec::Download { entry, .. }) => entry.size,
                _ => 0,
            };
            t.shared = crate::mtp::transfer::TransferShared::new(total_hint);
            t.last_done = 0;
            t.speed = 0.0;
            true
        });
        if ok {
            self.pump_transfers(cx);
        }
    }

    /// M3-8：清空终态项（完成/取消/失败）。
    pub(crate) fn clear_finished_transfers(&mut self, cx: &mut Context<Self>) {
        self.state.transfers.retain(|t| !t.shared.finished());
        cx.notify();
    }

    /// M4-1：抓截图：HDC 同步链路放后台执行器；解码回 UI 线程。
    pub(crate) fn take_screenshot(&mut self, cx: &mut Context<Self>) {
        let Some(bin) = crate::hdc::paths::find_hdc() else {
            self.state.shot = Some(crate::state::ShotView {
                loading: false,
                image: None,
                bytes: None,
                error: Some(
                    "发生了什么：找不到 hdc。为什么：没装 DevEco Studio 或路径不在探测列表。现在做什么：设置页填 hdc 路径或安装 DevEco Studio。".to_string(),
                ),
                elapsed: None,
                saved: None,
            });
            cx.notify();
            return;
        };
        let serial = self.state.device.as_ref().map(|d| d.serial.clone());
        self.state.shot = Some(crate::state::ShotView {
            loading: true,
            image: None,
            bytes: None,
            error: None,
            elapsed: None,
            saved: None,
        });
        cx.notify();
        let dest = std::env::temp_dir().join(format!("pigeon-shot-{}.jpeg", std::process::id()));
        self.download_tasks.push(cx.spawn(async move |this, cx| {
            let bin = bin.clone();
            let dest_inner = dest.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    crate::hdc::screenshot::capture(&bin, serial.as_deref(), &dest_inner)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let Some(shot) = view.state.shot.as_mut() else {
                    return;
                };
                shot.loading = false;
                match result {
                    Ok(captured) => {
                        shot.bytes = Some(captured.bytes);
                        shot.image = Some(gpui::Image::from_bytes(
                            gpui::ImageFormat::Jpeg,
                            shot.bytes.clone().unwrap_or_default(),
                        ));
                        shot.elapsed = Some(captured.elapsed.as_millis());
                        shot.error = None;
                        let _ = std::fs::remove_file(&dest);
                    }
                    Err(e) => {
                        shot.error = Some(crate::hdc::screenshot::failure_message(&e));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// M4-1：保存截图：rfd 模态放任务里跑（update_entity 里跑会 abort，M3-7 崩溃教训）。
    pub(crate) fn save_screenshot(&mut self, cx: &mut Context<Self>) {
        let Some(shot) = self.state.shot.as_ref() else {
            return;
        };
        let Some(image) = shot.image.clone() else {
            return;
        };
        let bytes = shot.bytes.clone().unwrap_or_default();
        let _ = image;
        self.download_tasks.push(cx.spawn(async move |this, cx| {
            let Some(path) = rfd::FileDialog::new()
                .set_title("保存截图")
                .add_filter("JPEG", &["jpg"])
                .save_file()
            else {
                return;
            };
            let _ = std::fs::write(&path, &bytes);
            let _ = this.update(cx, |view, cx| {
                if let Some(shot) = view.state.shot.as_mut() {
                    shot.saved = Some(path.display().to_string());
                }
                cx.notify();
            });
        }));
    }

    /// M4-1：复制截图到剪贴板（gpui 原生图片剪贴板条目）。
    pub(crate) fn copy_screenshot(&mut self, cx: &mut Context<Self>) {
        let Some(shot) = self.state.shot.as_ref() else {
            return;
        };
        let Some(image) = shot.image.clone() else {
            return;
        };
        cx.write_to_clipboard(gpui::ClipboardItem::new_image(&image));
    }

    /// M3-10：能力边界卡开关。
    pub(crate) fn toggle_caps_hint(&mut self, cx: &mut Context<Self>) {
        self.state.caps_hint = !self.state.caps_hint;
        cx.notify();
    }

    /// M3-9：内联编辑开关统一清理（重命名/新建/删除确认/错误提示）。
    pub(crate) fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        self.state.rename_handle = None;
        self.state.rename_input = None;
        self.state.new_folder_input = None;
        self.state.delete_confirm = None;
        cx.notify();
    }

    /// M3-9：行内重命名：该行切输入框并后置焦点。
    pub(crate) fn begin_rename(
        &mut self,
        handle: mtp_rs::ObjectHandle,
        theme: Theme,
        cx: &mut Context<Self>,
    ) {
        let this = cx.entity();
        let this_confirm = this.clone();
        let this_cancel = this.clone();
        let input = cx.new(|cx| {
            crate::ui::components::text_input::TextInput::new(
                cx,
                theme,
                "新名称",
                Box::new(move |app: &mut gpui::App| {
                    this_confirm.update(app, |v, cx| v.commit_rename(cx));
                }),
                Box::new(move |app: &mut gpui::App| {
                    this_cancel.update(app, |v, cx| v.cancel_edit(cx));
                }),
            )
        });
        self.state.rename_handle = Some(handle);
        self.state.rename_input = Some(input);
        self.state.delete_confirm = None;
        self.pending_focus = true;
        cx.notify();
    }

    /// M3-9：新建文件夹：列表上方内联输入。
    pub(crate) fn begin_new_folder(&mut self, theme: Theme, cx: &mut Context<Self>) {
        let this = cx.entity();
        let this_confirm = this.clone();
        let this_cancel = this.clone();
        let input = cx.new(|cx| {
            crate::ui::components::text_input::TextInput::new(
                cx,
                theme,
                "文件夹名称",
                Box::new(move |app: &mut gpui::App| {
                    this_confirm.update(app, |v, cx| v.commit_new_folder(cx));
                }),
                Box::new(move |app: &mut gpui::App| {
                    this_cancel.update(app, |v, cx| v.cancel_edit(cx));
                }),
            )
        });
        self.state.rename_handle = None;
        self.state.rename_input = None;
        self.state.new_folder_input = Some(input);
        self.pending_focus = true;
        cx.notify();
    }

    fn sibling_names(&self) -> Vec<String> {
        self.state
            .nav
            .entries
            .iter()
            .map(|e| e.name.clone())
            .collect()
    }

    /// M3-9：提交重命名：本地校验 + 设备改名；失败走状态栏三句式。
    pub(crate) fn commit_rename(&mut self, cx: &mut Context<Self>) {
        let Some(input) = self.state.rename_input.take() else {
            return;
        };
        let Some(handle) = self.state.rename_handle.take() else {
            return;
        };
        let name = input.read(cx).text();
        match crate::mtp::ops::validate_name(&name, &self.sibling_names()) {
            Err(msg) => {
                self.state.op_error = Some(msg);
                cx.notify();
            }
            Ok(name) => {
                let Some(device) = self.state.mtp.as_ref().map(|s| s.device_clone()) else {
                    self.state.op_error = Some(MTP_OFFLINE_MSG.into());
                    cx.notify();
                    return;
                };
                let storage_id = self.state.nav.storage_id;
                let owned = name.clone();
                self.op_task(cx, async move {
                    crate::mtp::ops::rename(device, storage_id, handle, &owned).await
                });
            }
        }
    }

    /// M3-9：提交新建文件夹。
    pub(crate) fn commit_new_folder(&mut self, cx: &mut Context<Self>) {
        let Some(input) = self.state.new_folder_input.take() else {
            return;
        };
        let name = input.read(cx).text();
        match crate::mtp::ops::validate_name(&name, &self.sibling_names()) {
            Err(msg) => {
                self.state.op_error = Some(msg);
                cx.notify();
            }
            Ok(name) => {
                let Some(device) = self.state.mtp.as_ref().map(|s| s.device_clone()) else {
                    self.state.op_error = Some(MTP_OFFLINE_MSG.into());
                    cx.notify();
                    return;
                };
                let storage_id = self.state.nav.storage_id;
                let parent = self.state.nav.crumbs.last().and_then(|c| c.handle);
                let owned = name.clone();
                self.op_task(cx, async move {
                    crate::mtp::ops::create_folder(device, storage_id, parent, &owned).await
                });
            }
        }
    }

    /// M3-9：删除二次确认进入/退出。
    pub(crate) fn begin_delete(&mut self, handle: mtp_rs::ObjectHandle, cx: &mut Context<Self>) {
        self.state.delete_confirm = Some(handle);
        self.state.rename_handle = None;
        self.state.rename_input = None;
        self.state.new_folder_input = None;
        cx.notify();
    }

    pub(crate) fn confirm_delete(&mut self, handle: mtp_rs::ObjectHandle, cx: &mut Context<Self>) {
        let Some(device) = self.state.mtp.as_ref().map(|s| s.device_clone()) else {
            self.state.op_error = Some(MTP_OFFLINE_MSG.into());
            cx.notify();
            return;
        };
        let storage_id = self.state.nav.storage_id;
        self.op_task(cx, crate::mtp::ops::delete(device, storage_id, handle));
    }

    /// M3-9：增删改后台任务：失败写状态栏，成功刷目录并清确认态。
    fn op_task(
        &mut self,
        cx: &mut Context<Self>,
        fut: impl std::future::Future<Output = Result<(), String>> + Send + 'static,
    ) {
        self.op_tasks.push(cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(fut).await;
            let _ = this.update(cx, |v, cx| {
                v.state.delete_confirm = None;
                match result {
                    Err(msg) => v.state.op_error = Some(msg),
                    Ok(()) => {
                        v.state.op_error = None;
                        v.load_dir(cx);
                        return;
                    }
                }
                cx.notify();
            });
        }));
    }

    /// M3-4：点文件行预览；图片后台下载字节解码，其余给元数据 + 不支持说明。
    pub(crate) fn open_preview(&mut self, entry: &crate::mtp::list::Entry, cx: &mut Context<Self>) {
        let is_image = image_format(&entry.name).is_some();
        self.state.preview = Some(crate::state::Preview {
            name: entry.name.clone(),
            size: entry.size,
            modified: entry.modified,
            loading: is_image,
            image: None,
            unsupported: if is_image {
                None
            } else {
                Some(
                    "这类文件不支持应用内预览。\n为什么：MTP 预览目前只覆盖常见图片格式。\n现在做什么：用手机文件 App 查看，或复制进电脑打开。"
                        .to_string(),
                )
            },
        });
        cx.notify();
        if !is_image {
            return;
        }
        let Some(device) = self.state.mtp.as_ref().map(|s| s.device_clone()) else {
            return;
        };
        let handle = entry.handle;
        let storage_id = self.state.nav.storage_id;
        let name = entry.name.clone();
        self.preview_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let storages = device
                        .storages()
                        .await
                        .map_err(crate::mtp::session::MtpError::from_mtp)?;
                    let storage = storages
                        .iter()
                        .find(|s| s.info().id.0 == storage_id)
                        .ok_or_else(|| crate::mtp::session::MtpError::Other {
                            detail: "存储不存在".to_string(),
                        })?;
                    storage
                        .download_to_vec(handle)
                        .await
                        .map_err(crate::mtp::session::MtpError::from_mtp)
                })
                .await;
            this.update(cx, |view, cx| {
                let Some(preview) = view.state.preview.as_mut() else {
                    return;
                };
                if preview.name != name {
                    return; // 用户已切到别的预览
                }
                preview.loading = false;
                match result {
                    Ok(bytes) => {
                        preview.image = Some(gpui::Image::from_bytes(
                            image_format(&name).unwrap_or(gpui::ImageFormat::Png),
                            bytes,
                        ));
                    }
                    Err(e) => preview.unsupported = Some(format!("{e}")),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// M3-4：关闭预览。
    pub(crate) fn close_preview(&mut self, cx: &mut Context<Self>) {
        self.state.preview = None;
        cx.notify();
    }

    /// 重启二次确认面板展开态（M2-4）；状态在 AppState，概览页读取。
    pub(crate) fn set_reboot_confirm(&mut self, on: bool, cx: &mut Context<Self>) {
        self.state.reboot_confirm = on;
        cx.notify();
    }

    /// M2-4：发送重启命令（后台线程跑 hdc，UI 线程只回写结果）。
    pub(crate) fn do_reboot(&mut self, cx: &mut Context<Self>) {
        self.state.reboot_confirm = false;
        cx.notify();
        cx.spawn(async move |this, cx| -> Result<(), HdcError> {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let Some(hdc) = crate::hdc::paths::find_hdc() else {
                        return Err(crate::hdc::HdcError::BinaryNotFound);
                    };
                    crate::hdc::client::run(&hdc, &["target", "boot"], crate::hdc::CMD_TIMEOUT)
                        .map(|_| ())
                })
                .await;
            let msg = match &result {
                Ok(()) => "重启命令已发送，设备即将重启".to_string(),
                Err(e) => format!("{e}"),
            };
            this.update(cx, |view, cx| {
                view.last_action = Some(msg);
                cx.notify();
            })
            .ok();
            result
        })
        .detach_and_log_err(cx);
    }

    /// M2-5：立即重探一次（不等 2s 轮询）。
    pub(crate) fn reprobe(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| -> Result<(), HdcError> {
            let result = cx
                .background_executor()
                .spawn(async move { crate::hdc::probe() })
                .await;
            this.update(cx, |view, cx| view.apply_probe(result, cx))
                .ok();
            // 错误已由 apply_probe 写进状态供空状态页展示，这里不再外泄
            Ok(())
        })
        .detach_and_log_err(cx);
    }

    /// M2-2 探针回写：差量更新——设备/连接态/错误类别有变才 notify，
    /// 避免 2s 一次全量重绘；连接态降级时把不可用页回退到设置。
    fn apply_probe(&mut self, result: Result<ProbeOutput, HdcError>, cx: &mut Context<Self>) {
        let device = result.as_ref().ok().map(|out| out.device.clone());
        let conn = crate::state::probe_conn(self.state.conn, result.is_ok());
        let err_kind = result.as_ref().err().map(|e| e.kind());
        let changed = self.state.device != device
            || self.state.conn != conn
            || self.state.probe_error.as_ref().map(|e| e.kind()) != err_kind;
        self.state.device = device;
        self.state.conn = conn;
        self.state.probe_error = result.err();
        if !changed {
            return;
        }
        if !self.state.page.available_for(self.state.conn) {
            self.state.page = Page::Settings;
        }
        cx.notify();
    }

    fn set_mode(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.state.set_theme_mode(mode);
        cx.notify();
    }

    /// M4-3：安装 hap：rfd 选文件放任务里跑（M3-7 崩溃教训），hdc install 走后台执行器。
    pub(crate) fn install_hap(&mut self, cx: &mut Context<Self>) {
        if self.state.install.loading {
            return;
        }
        self.state.install.loading = true;
        self.state.install.message = None;
        cx.notify();
        let serial = self.state.device.as_ref().map(|d| d.serial.clone());
        cx.spawn(async move |this, cx| {
            let exec = cx.background_executor().clone();
            let picked = exec
                .spawn(async move {
                    rfd::FileDialog::new()
                        .add_filter("hap", &["hap", "hsp"])
                        .pick_file()
                })
                .await;
            let Some(path) = picked else {
                this.update(cx, |v, cx| {
                    v.state.install.loading = false;
                    cx.notify();
                })
                .ok();
                return Ok::<(), crate::hdc::HdcError>(());
            };
            let result = exec
                .spawn(async move {
                    let Some(bin) = crate::hdc::paths::find_hdc() else {
                        return Err(crate::hdc::HdcError::BinaryNotFound);
                    };
                    crate::hdc::apps::install_hap(&bin, serial.as_deref(), &path, true)
                })
                .await;
            let (message, ok) = match result {
                Ok(msg) if msg.is_empty() => ("安装命令已执行成功".to_string(), true),
                Ok(msg) => (msg, true),
                Err(crate::hdc::HdcError::CommandFailed { stderr, .. }) => {
                    (crate::hdc::apps::translate_install_error(&stderr), false)
                }
                Err(other) => (other.to_string(), false),
            };
            this.update(cx, |v, cx| {
                v.state.install.loading = false;
                v.state.install.message = Some(message);
                v.state.install.ok = ok;
                cx.notify();
            })
            .ok();
            Ok(())
        })
        .detach_and_log_err(cx);
    }

    /// M4-3：确认卸载：bm uninstall -n 走后台执行器；结果进共用结果槽。
    pub(crate) fn confirm_uninstall(&mut self, cx: &mut Context<Self>) {
        let Some(bundle) = self.state.uninstall_confirm.take() else {
            return;
        };
        self.state.install.loading = true;
        self.state.install.message = None;
        cx.notify();
        let serial = self.state.device.as_ref().map(|d| d.serial.clone());
        let bundle_for_task = bundle.clone();
        cx.spawn(async move |this, cx| {
            let exec = cx.background_executor().clone();
            let result = exec
                .spawn(async move {
                    let Some(bin) = crate::hdc::paths::find_hdc() else {
                        return Err(crate::hdc::HdcError::BinaryNotFound);
                    };
                    crate::hdc::apps::uninstall_bundle(&bin, serial.as_deref(), &bundle_for_task)
                })
                .await;
            let (message, ok) = match result {
                Ok(msg) if msg.is_empty() => (format!("已卸载 {bundle}"), true),
                Ok(msg) => (format!("已卸载 {bundle}：{msg}"), true),
                Err(crate::hdc::HdcError::CommandFailed { stderr, .. }) => {
                    (crate::hdc::apps::translate_uninstall_error(&stderr), false)
                }
                Err(other) => (other.to_string(), false),
            };
            this.update(cx, |v, cx| {
                v.state.install.loading = false;
                v.state.install.message = Some(message);
                v.state.install.ok = ok;
                cx.notify();
            })
            .ok();
            // 卸载后刷新列表，避免残留已卸载项。
            this.update(cx, |v, cx| v.load_apps(cx)).ok();
            Ok::<(), crate::hdc::HdcError>(())
        })
        .detach_and_log_err(cx);
    }

    /// M4-4：抓设备日志：后台执行器跑 `hilog -x` + 客户端取 tail。
    pub(crate) fn load_logs(&mut self, cx: &mut Context<Self>) {
        if self.state.logs.loading {
            return;
        }
        self.state.logs.loading = true;
        self.state.logs.error = None;
        cx.notify();
        let serial = self.state.device.as_ref().map(|d| d.serial.clone());
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let Some(bin) = crate::hdc::paths::find_hdc() else {
                        return Err(crate::hdc::HdcError::BinaryNotFound);
                    };
                    crate::hdc::logs::fetch_logs(
                        &bin,
                        serial.as_deref(),
                        crate::hdc::logs::TAIL_DEFAULT,
                    )
                })
                .await;
            this.update(cx, |v, cx| {
                v.state.logs.loading = false;
                match result {
                    Ok(fetch) => {
                        v.state.logs.lines = fetch.lines;
                        v.state.logs.raw = fetch.raw;
                        v.state.logs.elapsed_ms = Some(fetch.elapsed_ms);
                        v.state.logs.loaded = true;
                    }
                    Err(e) => {
                        v.state.logs.error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
            Ok::<(), crate::hdc::HdcError>(())
        })
        .detach_and_log_err(cx);
    }

    /// M4-4：导出日志：rfd 存盘放任务里跑（崩溃教训），写原始 tail 文本。
    pub(crate) fn export_logs(&mut self, cx: &mut Context<Self>) {
        if self.state.logs.raw.is_empty() {
            return;
        }
        let raw = self.state.logs.raw.clone();
        cx.spawn(async move |this, cx| {
            let exec = cx.background_executor().clone();
            let picked = exec
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("导出日志")
                        .add_filter("log", &["log", "txt"])
                        .set_file_name("pigeon-hilog.log")
                        .save_file()
                })
                .await;
            let Some(path) = picked else {
                return Ok::<(), std::io::Error>(());
            };
            let write = std::fs::write(&path, raw);
            let ok = write.is_ok();
            let msg = match write {
                Ok(()) => format!("已导出到 {}", path.display()),
                Err(e) => {
                    format!("发生了什么：导出失败。\n为什么：{e}。\n现在做什么：换个目录再试。")
                }
            };
            this.update(cx, |v, cx| {
                v.state.install.message = Some(msg);
                v.state.install.ok = ok;
                cx.notify();
            })
            .ok();
            Ok(())
        })
        .detach_and_log_err(cx);
    }

    /// M4-5：选 hdc 覆盖路径：rfd 放任务里跑；覆盖最优先于自动探测。
    pub(crate) fn pick_hdc(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("选择 hdc 可执行文件")
                        .pick_file()
                })
                .await;
            let Some(path) = picked else {
                return Ok::<(), std::io::Error>(());
            };
            this.update(cx, |v, cx| {
                v.state.set_hdc_override(Some(path));
                cx.notify();
            })
            .ok();
            Ok(())
        })
        .detach_and_log_err(cx);
    }

    /// M4-5：恢复 hdc 自动探测（清覆盖 + 写盘）。
    pub(crate) fn reset_hdc(&mut self, cx: &mut Context<Self>) {
        self.state.set_hdc_override(None);
        cx.notify();
    }

    /// M4-5：改下载目录：rfd 选夹放任务里跑。
    pub(crate) fn pick_download_dir(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    rfd::FileDialog::new()
                        .set_title("选择下载目录")
                        .pick_folder()
                })
                .await;
            let Some(dir) = picked else {
                return Ok::<(), std::io::Error>(());
            };
            this.update(cx, |v, cx| {
                v.state.set_download_dir(&dir);
                cx.notify();
            })
            .ok();
            Ok(())
        })
        .detach_and_log_err(cx);
    }

    /// 导航点击切页（M1-3 验收：点击切页）。
    pub(crate) fn go_to(&mut self, page: Page, cx: &mut Context<Self>) {
        if page.available_for(self.state.conn) {
            self.state.page = page;
            cx.notify();
            // M4-2：应用页首次进入懒加载（错误后靠刷新按钮重试，不反复抓）。
            if page == Page::Apps && !self.state.apps.loaded && !self.state.apps.loading {
                eprintln!("[m4-2] go_to 触发 load_apps");
                self.load_apps(cx);
            }
            // M4-4：日志页首次进入懒加载。
            if page == Page::Logs && !self.state.logs.loaded && !self.state.logs.loading {
                self.load_logs(cx);
            }
        }
    }

    /// M4-2：抓 bundle 名列表：HDC 同步链路放后台执行器。
    pub(crate) fn load_apps(&mut self, cx: &mut Context<Self>) {
        let Some(bin) = crate::hdc::paths::find_hdc() else {
            eprintln!("[m4-2] find_hdc None");
            self.state.apps.error = Some(
                "发生了什么：找不到 hdc。为什么：没装 DevEco Studio 或路径不在探测列表。现在做什么：设置页填 hdc 路径或安装 DevEco Studio。".to_string(),
            );
            cx.notify();
            return;
        };
        eprintln!("[m4-2] load_apps 开始 {bin:?}");
        let serial = self.state.device.as_ref().map(|d| d.serial.clone());
        self.state.apps.loading = true;
        self.state.apps.error = None;
        cx.notify();
        self.op_tasks.push(cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::hdc::apps::list_bundle_names(&bin, serial.as_deref()) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.state.apps.loading = false;
                view.state.apps.loaded = true;
                match result {
                    Ok(names) => {
                        eprintln!("[m4-2] 加载成功 {} 个", names.len());
                        view.state.apps.entries = names
                    }
                    Err(e) => {
                        eprintln!("[m4-2] 加载失败 {e}");
                        view.state.apps.error = Some(format!("发生了什么：读取应用列表失败。为什么：{e}。现在做什么：确认手机已解锁后点「刷新」重试。"))
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 顶栏操作页壳行为：记录并展示；真实逻辑在对应里程碑接入。
    fn trigger_action(&mut self, label: String, cx: &mut Context<Self>) {
        self.last_action = Some(label);
        cx.notify();
    }
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme::resolve(self.state.theme_mode, window.appearance());

        // M4-2：应用页搜索框懒建：render 里直接字段赋值；observer 同步过滤词。
        // 不能经 this.update：render 期间 RootView 正在更新，entity map 会递归 panic。
        if self.state.page == Page::Apps && self.apps_search.is_none() {
            let input = cx.new(|cx| {
                crate::ui::components::text_input::TextInput::new(
                    cx,
                    theme,
                    "搜索应用（中文名 / bundle 名）",
                    Box::new(|_| {}),
                    Box::new(|_| {}),
                )
            });
            self.input_subs
                .push(cx.observe(&input, move |view, input_entity, cx| {
                    view.state.apps.filter = input_entity.read(cx).text();
                    cx.notify();
                }));
            self.apps_search = Some(input);
        }

        // M4-4：日志页搜索框懒建（同 apps_search：render 直接赋值，不经 this.update）。
        if self.state.page == Page::Logs && self.logs_search.is_none() {
            let input = cx.new(|cx| {
                crate::ui::components::text_input::TextInput::new(
                    cx,
                    theme,
                    "搜索日志（tag 或消息）",
                    Box::new(|_| {}),
                    Box::new(|_| {}),
                )
            });
            self.input_subs
                .push(cx.observe(&input, move |view, input_entity, cx| {
                    view.state.logs.filter = input_entity.read(cx).text();
                    cx.notify();
                }));
            self.logs_search = Some(input);
        }

        // M3-9：新建/重命名输入框后置焦点（只有 render 里有 window）。
        if self.pending_focus {
            self.pending_focus = false;
            let handle = self
                .state
                .rename_input
                .as_ref()
                .or(self.state.new_folder_input.as_ref())
                .map(|input| input.focus_handle(cx));
            if let Some(handle) = handle {
                window.focus(&handle, cx);
            }
        }

        div()
            .size_full()
            .bg(theme.bg_content)
            .flex()
            .flex_row()
            .child(sidebar::sidebar(cx.entity(), &theme, &self.state))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(topbar::topbar(cx.entity(), &theme, &self.state))
                    .child(self.content(&theme, f32::from(window.bounds().size.width), cx)),
            )
    }
}

impl RootView {
    /// 内容区容器（M1-6）：统一内边距/滚动容器 + 调试行；切页仅替换页内子树，容器不重排。
    fn content(&mut self, theme: &Theme, cw: f32, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("content-scroll")
            .flex_1()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .items_start()
            .gap_4()
            .child(pages::page_body(
                &self.state,
                cx.entity(),
                theme,
                cw,
                cx,
                &self.apps_search,
                &self.logs_search,
            ))
            .when_some(self.last_action.clone(), |el, label| {
                el.child(
                    div()
                        .text_size(theme.font_caption)
                        .text_color(theme.text_tertiary)
                        .child(format!("操作记录「{label}」")),
                )
            })
    }
}

/// 图片扩展名 → gpui 图片格式；其余 None（不走图片预览分支）。
fn image_format(name: &str) -> Option<gpui::ImageFormat> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase())?;
    match ext.as_str() {
        "png" => Some(gpui::ImageFormat::Png),
        "jpg" | "jpeg" => Some(gpui::ImageFormat::Jpeg),
        "webp" => Some(gpui::ImageFormat::Webp),
        "gif" => Some(gpui::ImageFormat::Gif),
        _ => None,
    }
}

/// M3-8：worker 领取的单个传输作业：全 owned，避免跨 await 借用 RootView。
enum TransferJob {
    Download {
        device: mtp_rs::mtp::MtpDevice,
        storage_id: u64,
        handle: mtp_rs::ObjectHandle,
        dest: std::path::PathBuf,
        shared: std::sync::Arc<crate::mtp::transfer::TransferShared>,
    },
    Upload {
        device: mtp_rs::mtp::MtpDevice,
        storage_id: u64,
        parent: Option<mtp_rs::ObjectHandle>,
        src: std::path::PathBuf,
        shared: std::sync::Arc<crate::mtp::transfer::TransferShared>,
    },
    /// 目录上传：引擎递归镜像整棵树（见 `run_upload_dir`）。
    UploadDir {
        device: mtp_rs::mtp::MtpDevice,
        storage_id: u64,
        parent: Option<mtp_rs::ObjectHandle>,
        src: std::path::PathBuf,
        shared: std::sync::Arc<crate::mtp::transfer::TransferShared>,
    },
}

impl TransferJob {
    async fn run(self) {
        match self {
            TransferJob::Download {
                device,
                storage_id,
                handle,
                dest,
                shared,
            } => {
                crate::mtp::transfer::run_download(device, storage_id, handle, dest, shared).await;
            }
            TransferJob::Upload {
                device,
                storage_id,
                parent,
                src,
                shared,
            } => {
                let _ =
                    crate::mtp::transfer::run_upload(device, storage_id, parent, src, shared).await;
            }
            TransferJob::UploadDir {
                device,
                storage_id,
                parent,
                src,
                shared,
            } => {
                let _ =
                    crate::mtp::transfer::run_upload_dir(device, storage_id, parent, src, shared)
                        .await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// 纯逻辑单测（AGENTS）：扩展名大小写不敏感、未知格式不进图片分支。
    #[test]
    fn image_format_maps_known_extensions() {
        use super::image_format;
        assert_eq!(image_format("a.PNG"), Some(gpui::ImageFormat::Png));
        assert_eq!(image_format("a.jpeg"), Some(gpui::ImageFormat::Jpeg));
        assert_eq!(image_format("a.webp"), Some(gpui::ImageFormat::Webp));
        assert_eq!(image_format("a.gif"), Some(gpui::ImageFormat::Gif));
        assert_eq!(image_format("a.mp4"), None);
        assert_eq!(image_format("noext"), None);
    }
}
