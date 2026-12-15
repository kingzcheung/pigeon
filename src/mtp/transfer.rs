//! M3-6 传输引擎：分块下载 + 共享进度 + 取消。
//!
//! 为什么进度走原子值而不是回调：下载跑在 background executor，UI 线程只能
//! 轮询共享快照（200ms 节流在 UI 侧做），回调跨线程碰 Context 会炸。
//! 上传（M3-7）复用同一套 TransferShared / TransferState。

use std::io::{Read, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mtp_rs::ByteRange;
use mtp_rs::NewObjectInfo;
use mtp_rs::ObjectHandle;
use mtp_rs::mtp::MtpDevice;

use super::session::MtpError;

/// 传输终态；Running 期间 UI 读共享原子值刷新进度。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TransferState {
    /// M3-8 串行队列：已入队未轮到。
    Queued,
    Running,
    Done,
    Cancelled,
    Failed,
}

/// 下载任务与 UI 之间的共享通道：只放原子值，锁只用于终态与失败原因。
pub struct TransferShared {
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub cancel: AtomicBool,
    pub state: Mutex<TransferState>,
    /// 失败/取消的三句式文案；Running/Done 为 None。
    pub detail: Mutex<Option<String>>,
}

impl TransferShared {
    pub fn new(total_hint: u64) -> Arc<Self> {
        Arc::new(Self {
            total: AtomicU64::new(total_hint),
            done: AtomicU64::new(0),
            cancel: AtomicBool::new(false),
            state: Mutex::new(TransferState::Queued),
            detail: Mutex::new(None),
        })
    }

    /// 终态判定：Queued/Running 都算未完（M3-8 轮询不停等排队项）。
    /// UI 只读快照当前状态；锁中毒回退 Queued，不 panic（AGENTS：UI 路径禁 expect）。
    pub fn current_state(&self) -> TransferState {
        self.state
            .lock()
            .map(|g| *g)
            .unwrap_or(TransferState::Queued)
    }

    pub fn finished(&self) -> bool {
        matches!(
            *self.state.lock().expect("共享锁不应中毒"),
            TransferState::Done | TransferState::Cancelled | TransferState::Failed
        )
    }

    pub fn mark_running(&self) {
        *self.state.lock().expect("共享锁不应中毒") = TransferState::Running;
    }
}

/// 冲突策略：目标已存在时追加序号 `name (1).ext`、`name (2).ext`……（纯逻辑，有单测）。
pub fn resolve_dest(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut i = 1;
    loop {
        let cand = dir.join(format!("{stem} ({i}){ext}"));
        if !cand.exists() {
            return cand;
        }
        i += 1;
    }
}

/// 下载主循环：打开流 → 逐块写盘 → 每块检查取消标志。
/// 取消 ≤3s 的保证：块粒度检查 + `dl.cancel(1s)` 优雅终止。
pub async fn run_download(
    device: MtpDevice,
    storage_id: u64,
    handle: ObjectHandle,
    dest: PathBuf,
    shared: Arc<TransferShared>,
) {
    shared.mark_running();
    let fail = |shared: &TransferShared, detail: String| {
        *shared.state.lock().expect("共享锁不应中毒") = TransferState::Failed;
        *shared.detail.lock().expect("共享锁不应中毒") = Some(detail);
        std::fs::remove_file(&dest).ok();
    };

    let storages = match device.storages().await {
        Ok(s) => s,
        Err(e) => {
            fail(&shared, MtpError::from_mtp(e).to_string());
            return;
        }
    };
    let Some(storage) = storages.iter().find(|s| s.info().id.0 == storage_id) else {
        fail(
            &shared,
            "发生了什么：目标存储不存在。为什么：设备存储列表变了。现在做什么：回概览重连设备。"
                .into(),
        );
        return;
    };
    let mut dl = match storage.download(handle, ByteRange::Full).await {
        Ok(d) => d,
        Err(e) => {
            fail(&shared, MtpError::from_mtp(e).to_string());
            return;
        }
    };
    shared.total.store(dl.size(), Ordering::Relaxed);

    let mut file = match std::fs::File::create(&dest) {
        Ok(f) => f,
        Err(e) => {
            fail(
                &shared,
                format!(
                    "发生了什么：无法创建本地文件 {dest:?}。为什么：{e}。现在做什么：换目标目录重试。"
                ),
            );
            return;
        }
    };

    loop {
        if shared.cancel.load(Ordering::Relaxed) {
            let _ = dl.cancel(Duration::from_secs(1)).await;
            drop(file);
            std::fs::remove_file(&dest).ok();
            *shared.state.lock().expect("共享锁不应中毒") = TransferState::Cancelled;
            *shared.detail.lock().expect("共享锁不应中毒") =
                Some("已取消：半成品文件已删除。".into());
            return;
        }
        match dl.next_chunk().await {
            None => break,
            Some(Err(e)) => {
                fail(&shared, MtpError::from_mtp(e).to_string());
                return;
            }
            Some(Ok(bytes)) => {
                if let Err(e) = file.write_all(&bytes) {
                    fail(
                        &shared,
                        format!(
                            "发生了什么：本地写入失败。为什么：{e}。现在做什么：检查磁盘空间后重试。"
                        ),
                    );
                    return;
                }
                shared.done.fetch_add(bytes.len() as u64, Ordering::Relaxed);
            }
        }
    }
    drop(file);
    *shared.state.lock().expect("共享锁不应中毒") = TransferState::Done;
}

/// 上传分块大小（计划 M3-7：256KB 流式，内存峰值与文件大小解耦）。
pub const UPLOAD_CHUNK: usize = 256 * 1024;

/// 设备侧冲突策略：目标目录已有同名则追加序号（纯逻辑，有单测）。
pub fn device_name(existing: &[String], name: &str) -> String {
    if !existing.iter().any(|e| e == name) {
        return name.to_string();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut i = 1;
    loop {
        let cand = format!("{stem} ({i}){ext}");
        if !existing.iter().any(|e| e == &cand) {
            return cand;
        }
        i += 1;
    }
}

/// 上传主循环：流式 256KB 分块 + 取消经 progress 回调 Break + 失败/取消清理半成品。
pub async fn run_upload(
    device: MtpDevice,
    storage_id: u64,
    parent: Option<ObjectHandle>,
    src: PathBuf,
    shared: Arc<TransferShared>,
) -> Result<ObjectHandle, ()> {
    shared.mark_running();
    let fail = |shared: &TransferShared, detail: String| {
        *shared.state.lock().expect("共享锁不应中毒") = TransferState::Failed;
        *shared.detail.lock().expect("共享锁不应中毒") = Some(detail);
    };
    let size = match std::fs::metadata(&src) {
        Ok(m) => m.len(),
        Err(e) => {
            fail(
                &shared,
                format!(
                    "发生了什么：读不到源文件 {src:?}。为什么：{e}。现在做什么：检查文件是否还存在。"
                ),
            );
            return Err(());
        }
    };
    let file = match std::fs::File::open(&src) {
        Ok(f) => f,
        Err(e) => {
            fail(
                &shared,
                format!("发生了什么：打开源文件失败。为什么：{e}。现在做什么：检查权限后重试。"),
            );
            return Err(());
        }
    };
    let storages = match device.storages().await {
        Ok(s) => s,
        Err(e) => {
            fail(&shared, MtpError::from_mtp(e).to_string());
            return Err(());
        }
    };
    let Some(storage) = storages.iter().find(|s| s.info().id.0 == storage_id) else {
        fail(
            &shared,
            "发生了什么：目标存储不存在。为什么：设备存储列表变了。现在做什么：回概览重连设备。"
                .into(),
        );
        return Err(());
    };
    let listing = match storage.list_objects(parent).await {
        Ok(l) => l,
        Err(e) => {
            fail(&shared, MtpError::from_mtp(e).to_string());
            return Err(());
        }
    };
    let existing: Vec<String> = listing.iter().map(|o| o.filename.clone()).collect();
    let name = device_name(
        &existing,
        src.file_name().and_then(|n| n.to_str()).unwrap_or("upload"),
    );
    shared.total.store(size, Ordering::Relaxed);

    // 流式分块：unfold 每次读 ≤256KB，整文件从不进内存（峰值 <300MB 的结构性保证）。
    let stream = futures_lite::stream::unfold(file, |mut f| async move {
        let mut buf = vec![0u8; UPLOAD_CHUNK];
        match f.read(&mut buf) {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok(bytes::Bytes::from(buf)), f))
            }
            Err(e) => Some((Err(e), f)),
        }
    });

    let cb_shared = shared.clone();
    let res = storage
        .upload_with_progress(
            parent,
            NewObjectInfo::file(name.clone(), size),
            Box::pin(stream),
            move |p| {
                if let Some(t) = p.total_bytes.filter(|t| *t > 0) {
                    cb_shared.total.store(t, Ordering::Relaxed);
                }
                cb_shared.done.store(p.bytes_transferred, Ordering::Relaxed);
                if cb_shared.cancel.load(Ordering::Relaxed) {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            },
        )
        .await;

    match res {
        Ok(handle) => {
            *shared.state.lock().expect("共享锁不应中毒") = TransferState::Done;
            Ok(handle)
        }
        Err(e) => {
            // 失败清理：设备可能残留半成品对象，拿到 handle 就删。
            if let Some(partial) = e.partial {
                let _ = storage.delete(partial).await;
            }
            if shared.cancel.load(Ordering::Relaxed) {
                *shared.state.lock().expect("共享锁不应中毒") = TransferState::Cancelled;
                *shared.detail.lock().expect("共享锁不应中毒") =
                    Some("已取消：设备半成品对象已删除。".into());
            } else if matches!(e.source, mtp_rs::Error::StaleHandle) {
                // 实测 Mate 80：媒体视图目录拒收 SendObject（InvalidParentObject → StaleHandle）。
                fail(
                    &shared,
                    "发生了什么：设备不接受往当前目录上传。为什么：手机 MTP 媒体视图是只读映射（句柄被拒）。现在做什么：手机通知栏把 USB 模式切到「传输文件」后再试。".to_string(),
                );
            } else {
                fail(
                    &shared,
                    format!(
                        "发生了什么：上传失败。为什么：{}。现在做什么：检查设备连接后重试。",
                        MtpError::from_mtp(e.source)
                    ),
                );
            }
            Err(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真机取消验收（cancel ≤3s）：后台线程 150ms 后置取消标志；
    /// 断言终态 Cancelled + 半成品删除 + 耗时 <3s。手动：`cargo test -- --ignored`。
    #[test]
    #[ignore = "真机：需手机在线且无其他 MTP 客户端"]
    fn cancel_stops_download_within_3s() {
        let session = crate::mtp::session::MtpSession::open().expect("手机应在线");
        let device = session.device_clone();
        let storages = futures_lite::future::block_on(device.storages()).expect("枚举存储");
        let storage = storages.first().expect("至少一个存储");
        let storage_id = storage.info().id.0;
        let objects = futures_lite::future::block_on(storage.list_objects(None)).expect("列根目录");
        // 媒体视图根目录只有文件夹：全扫一层取最大文件，保证取消时还在传。
        let mut best: Option<(u64, ObjectHandle)> = None;
        for o in objects.iter() {
            if !o.is_folder() {
                continue;
            }
            let children = futures_lite::future::block_on(storage.list_objects(Some(o.handle)))
                .expect("列子目录");
            for c in children.iter() {
                if c.is_folder() {
                    continue;
                }
                if best.map(|(s, _)| c.size > s).unwrap_or(true) {
                    best = Some((c.size, c.handle));
                }
            }
        }
        let handle = best.expect("设备应有文件").1;
        let dest = std::env::temp_dir().join("pigeon-cancel-test.bin");
        let shared = TransferShared::new(0);
        let cancel_shared = shared.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            cancel_shared.cancel.store(true, Ordering::Relaxed);
        });
        let started = std::time::Instant::now();
        futures_lite::future::block_on(run_download(
            device,
            storage_id,
            handle,
            dest.clone(),
            shared.clone(),
        ));
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "取消耗时 {:?} 超 3s",
            started.elapsed()
        );
        assert_eq!(
            *shared.state.lock().expect("锁不应中毒"),
            TransferState::Cancelled
        );
        assert!(!dest.exists(), "取消后半成品应删除");
    }

    /// 冲突策略纯逻辑（AGENTS）：不冲突原样、冲突加序号、无扩展名也覆盖。
    #[test]
    fn resolve_dest_avoids_conflicts() {
        let dir = std::env::temp_dir().join("pigeon-transfer-test");
        std::fs::create_dir_all(&dir).unwrap();
        let clean = std::fs::remove_dir_all(&dir);
        let _ = clean;
        std::fs::create_dir_all(&dir).unwrap();

        assert_eq!(resolve_dest(&dir, "a.txt"), dir.join("a.txt"));
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        assert_eq!(resolve_dest(&dir, "a.txt"), dir.join("a (1).txt"));
        std::fs::write(dir.join("a (1).txt"), b"x").unwrap();
        assert_eq!(resolve_dest(&dir, "a.txt"), dir.join("a (2).txt"));
        // 无扩展名：不拼出 `a (1).` 这种尾点。
        std::fs::write(dir.join("LICENSE"), b"x").unwrap();
        assert_eq!(resolve_dest(&dir, "LICENSE"), dir.join("LICENSE (1)"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// 设备侧冲突纯逻辑（AGENTS）：不冲突原样、冲突加序号、无扩展名不拼尾点。
    #[test]
    fn device_name_avoids_conflicts() {
        let existing = vec!["a.txt".to_string(), "a (1).txt".to_string()];
        assert_eq!(device_name(&existing, "b.txt"), "b.txt");
        assert_eq!(device_name(&existing, "a.txt"), "a (2).txt");
        let extless = vec!["LICENSE".to_string()];
        assert_eq!(device_name(&extless, "LICENSE"), "LICENSE (1)");
        assert_eq!(device_name(&[], "x.bin"), "x.bin");
    }

    /// 真机上传探针（M3-7）：媒体视图可能只读（实测 Mate 80 拒收 SendObject）。
    /// 双结果：Ok → 复核 + 清理；Err → 断言无残留。哪种发生都算「拒收/中断有明确结果」。
    #[test]
    #[ignore = "真机：需手机在线且无其他 MTP 客户端"]
    fn upload_roundtrip_then_cleanup() {
        let session = crate::mtp::session::MtpSession::open().expect("手机应在线");
        let device = session.device_clone();
        let storages = futures_lite::future::block_on(device.storages()).expect("枚举存储");
        let storage = storages.first().expect("至少一个存储");
        let storage_id = storage.info().id.0;
        assert!(device.supports_upload(), "设备应支持上传");
        let src = std::env::temp_dir().join("pigeon-upload-test.bin");
        std::fs::write(&src, vec![7u8; 512 * 1024]).expect("写临时源文件");
        // 媒体视图根不收直接上传：挑真实文件夹当目标（同 mtp-rs 集成测试模式）。
        let root = futures_lite::future::block_on(storage.list_objects(None)).expect("列根目录");
        let folder = root
            .iter()
            .find(|o| o.is_folder())
            .expect("根目录应有文件夹");
        let shared = TransferShared::new(0);
        let handle = futures_lite::future::block_on(run_upload(
            device.clone(),
            storage_id,
            Some(folder.handle),
            src.clone(),
            shared.clone(),
        ));
        let listing = futures_lite::future::block_on(storage.list_objects(Some(folder.handle)))
            .expect("列文件夹");
        match handle {
            // 设备接受上传：复核 + 清理。
            Ok(h) => {
                assert_eq!(
                    *shared.state.lock().expect("锁不应中毒"),
                    TransferState::Done
                );
                assert!(
                    listing
                        .iter()
                        .any(|o| o.filename == "pigeon-upload-test.bin"),
                    "文件夹应复核到上传文件"
                );
                futures_lite::future::block_on(storage.delete(h)).expect("清理上传物");
            }
            // 设备拒收（媒体视图只读）：不能有残留。
            Err(()) => {
                eprintln!(
                    "[quirk] 媒体视图拒收上传: {:?}",
                    shared.detail.lock().unwrap()
                );
                assert!(
                    !listing
                        .iter()
                        .any(|o| o.filename == "pigeon-upload-test.bin"),
                    "拒收后不应有残留"
                );
            }
        }
        std::fs::remove_file(&src).ok();
    }

    /// 真机中断探针（M3-7）：5MB + 50ms 取消 → Cancelled 或拒收，两种都断言无残留。
    #[test]
    #[ignore = "真机：需手机在线且无其他 MTP 客户端"]
    fn upload_cancel_cleans_partial() {
        let session = crate::mtp::session::MtpSession::open().expect("手机应在线");
        let device = session.device_clone();
        let storages = futures_lite::future::block_on(device.storages()).expect("枚举存储");
        let storage = storages.first().expect("至少一个存储");
        let storage_id = storage.info().id.0;
        let src = std::env::temp_dir().join("pigeon-upload-cancel.bin");
        let mut buf = Vec::with_capacity(5 * 1024 * 1024);
        buf.extend_from_slice(&[3u8; 1024 * 1024]);
        buf.extend_from_slice(&[4u8; 1024 * 1024]);
        buf.extend_from_slice(&[5u8; 1024 * 1024]);
        buf.extend_from_slice(&[6u8; 2 * 1024 * 1024]);
        std::fs::write(&src, &buf).expect("写临时源文件");
        let root = futures_lite::future::block_on(storage.list_objects(None)).expect("列根目录");
        let folder = root
            .iter()
            .find(|o| o.is_folder())
            .expect("根目录应有文件夹");
        let shared = TransferShared::new(0);
        let cancel_shared = shared.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            cancel_shared.cancel.store(true, Ordering::Relaxed);
        });
        let res = futures_lite::future::block_on(run_upload(
            device.clone(),
            storage_id,
            Some(folder.handle),
            src.clone(),
            shared.clone(),
        ));
        assert!(res.is_err(), "取消或拒收都应返回 Err");
        let st = *shared.state.lock().expect("锁不应中毒");
        assert!(
            st == TransferState::Cancelled || st == TransferState::Failed,
            "终态应明确：{st:?}"
        );
        eprintln!(
            "[quirk] 取消探针终态: {st:?} {:?}",
            shared.detail.lock().unwrap()
        );
        // 中断有明确结果：文件夹里不应残留半成品。
        let listing = futures_lite::future::block_on(storage.list_objects(Some(folder.handle)))
            .expect("列文件夹");
        assert!(
            !listing
                .iter()
                .any(|o| o.filename.starts_with("pigeon-upload-cancel")),
            "取消后设备不应残留半成品"
        );
        std::fs::remove_file(&src).ok();
    }
}
