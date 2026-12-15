//! MTP 会话管理（M3-1）：打开/复用/释放、独占识别、退避重连。
//! D-018：Mate 80 的 MTP 会话跨宿主进程保持，统一 `reuse_existing_session(1)`。
//! 对外同步 API（函数内 block_on），调用方必须在后台线程跑，UI 线程禁止调用。
// 接线随 M3-2（概览容量回填）落地，先豁免 dead_code。
#![allow(dead_code)]

use std::time::Duration;

use futures_lite::future::block_on;
use mtp_rs::Error as MtpRsError;
use mtp_rs::mtp::MtpDevice;

/// 退避重连间隔（秒）：首试失败后等 1s、2s、4s 再试，共重试 3 次。
pub const BACKOFF_SECS: [u64; 3] = [1, 2, 4];

/// 重试次数（不含首试）。
pub const RETRY_TIMES: usize = BACKOFF_SECS.len();

/// MTP 层错误；用户可见文案三句式。
#[derive(Debug, thiserror::Error)]
pub enum MtpError {
    /// 设备被其他程序独占（照片.app / OpenMTP / ptpcamerad，AGENTS 坑 #2）
    #[error(
        "设备被其他程序独占。照片.app、OpenMTP 会抢占 MTP。\n现在做什么：退出这些程序，或终端执行 `pkill -9 ptpcamerad` 后重试。"
    )]
    Exclusive,
    /// 未枚举到 MTP 设备
    #[error(
        "未检测到 MTP 设备。数据线可能只支持充电，或手机未解锁。\n现在做什么：重新插拔 USB 线、解锁手机，然后点「重新检测」。"
    )]
    NoDevice,
    /// 媒体视图拒收写操作（StaleHandle/AccessDenied）；M3-10 能力边界。
    #[error(
        "发生了什么：设备不接受往当前目录写入。\n为什么：手机 MTP 媒体视图是只读映射（句柄被拒或访问被拒）。\n现在做什么：手机通知栏把 USB 模式切到「传输文件」后再试。"
    )]
    WriteDenied,
    /// 设备暂时忙（M3-10）：重试可能成功。
    #[error(
        "发生了什么：设备暂时忙。\n为什么：手机侧正占用 MTP 接口（如刚解锁屏或照片同步中）。\n现在做什么：等几秒重试；持续忙就重插 USB 线。"
    )]
    Busy,
    /// 设备不支持该操作（M3-10）：能力边界，不写「失败」。
    #[error(
        "发生了什么：设备不支持这个操作。\n为什么：手机 MTP 侧没有提供该能力。\n现在做什么：用手机文件 App 完成这项操作。"
    )]
    UnsupportedOp,
    /// 目标已不存在（M3-10）：刷新目录再试。
    #[error(
        "发生了什么：目标在设备上已不存在。\n为什么：可能已被手机侧删除或媒体库重建。\n现在做什么：点顶栏「刷新」更新目录后再试。"
    )]
    Gone,
    /// 其余 mtp-rs 错误：保留原文便于对照 4.6 错误矩阵
    #[error(
        "MTP 操作失败：{detail}。\n现在做什么：重连设备后重试；持续失败请按上面的返回对照错误矩阵排查。"
    )]
    Other { detail: String },
}

impl MtpError {
    /// mtp-rs 错误映射：独占访问优先识别（重试无意义），其余带原文进 Other。
    pub fn from_mtp(err: MtpRsError) -> Self {
        if err.is_exclusive_access() {
            return MtpError::Exclusive;
        }
        match &err {
            MtpRsError::StaleHandle | MtpRsError::AccessDenied => MtpError::WriteDenied,
            MtpRsError::Busy => MtpError::Busy,
            MtpRsError::Unsupported => MtpError::UnsupportedOp,
            MtpRsError::NotFound => MtpError::Gone,
            _ => MtpError::Other {
                detail: err.to_string(),
            },
        }
    }
}

/// 会话句柄：持有 MtpDevice；用完必须 close（AGENTS 坑 #8：同时只能一个客户端）。
pub struct MtpSession {
    device: MtpDevice,
}

impl MtpSession {
    /// 退避打开：首试 + 至多 3 次重试（1s/2s/4s）。
    /// 独占/忙也重试：Mate 80 在 close 后会有一段接口忙窗口（实测间歇出现），
    /// 真被外部程序占用时重试耗尽后仍会报 Exclusive 引导。
    pub fn open() -> Result<Self, MtpError> {
        let enumerated = MtpDevice::list_devices().map_err(MtpError::from_mtp)?;
        if enumerated.is_empty() {
            return Err(MtpError::NoDevice);
        }

        let mut last = None;
        for attempt in 0..=RETRY_TIMES {
            if attempt > 0 {
                std::thread::sleep(Duration::from_secs(BACKOFF_SECS[attempt - 1]));
            }
            match block_on(MtpDevice::builder().reuse_existing_session(1).open_first()) {
                Ok(device) => return Ok(Self { device }),
                Err(err) => last = Some(MtpError::from_mtp(err)),
            }
        }
        Err(last.unwrap_or(MtpError::NoDevice))
    }

    pub fn device(&self) -> &MtpDevice {
        &self.device
    }

    /// 克隆句柄（Arc 后端）：后台读目录/传输用，不借会话本体。
    pub fn device_clone(&self) -> MtpDevice {
        self.device.clone()
    }

    /// 单次尝试打开（不重试）；诊断与上层退避复用。
    pub fn open_no_retry() -> Result<Self, MtpError> {
        block_on(MtpDevice::builder().reuse_existing_session(1).open_first())
            .map(|device| Self { device })
            .map_err(MtpError::from_mtp)
    }

    /// 主动释放连接；消费 self，杜绝忘记释放。
    pub fn close(self) -> Result<(), MtpError> {
        block_on(self.device.close()).map_err(MtpError::from_mtp)
    }

    /// 存储枚举（M3-2 数据源）：概览容量与文件页根目录都从这里来。
    pub fn storages(&self) -> Result<Vec<StorageView>, MtpError> {
        let storages = block_on(self.device.storages()).map_err(MtpError::from_mtp)?;
        Ok(storages
            .iter()
            .map(|s| {
                let i = s.info();
                StorageView {
                    id: i.id.0,
                    description: i.description.clone(),
                    total: i.total_capacity,
                    free: i.free_space,
                    writable: i.is_writable,
                }
            })
            .collect())
    }
}

/// 存储视图：只留 UI 需要的字段，避免把 mtp-rs 句柄泄到视图层。
#[derive(Clone, Debug, PartialEq)]
pub struct StorageView {
    pub id: u64,
    pub description: String,
    pub total: u64,
    pub free: u64,
    pub writable: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 纯逻辑必须有单测（AGENTS）：退避序列固定为 1s/2s/4s、重试 3 次。
    #[test]
    fn backoff_schedule_is_fixed() {
        assert_eq!(BACKOFF_SECS, [1, 2, 4]);
        assert_eq!(RETRY_TIMES, 3);
    }

    /// M3-10 错误矩阵：可识别的 mtp-rs 错误落到专用三句式变体。
    #[test]
    fn maps_known_mtp_errors_to_variants() {
        assert!(matches!(
            MtpError::from_mtp(MtpRsError::StaleHandle),
            MtpError::WriteDenied
        ));
        assert!(matches!(
            MtpError::from_mtp(MtpRsError::AccessDenied),
            MtpError::WriteDenied
        ));
        assert!(matches!(
            MtpError::from_mtp(MtpRsError::Busy),
            MtpError::Busy
        ));
        assert!(matches!(
            MtpError::from_mtp(MtpRsError::Unsupported),
            MtpError::UnsupportedOp
        ));
        assert!(matches!(
            MtpError::from_mtp(MtpRsError::NotFound),
            MtpError::Gone
        ));
    }

    /// 未知 mtp-rs 错误进 Other 并保留原文。
    #[test]
    fn maps_unknown_to_other_with_detail() {
        let mapped = MtpError::from_mtp(MtpRsError::InvalidData {
            message: "x".into(),
        });
        match mapped {
            MtpError::Other { detail } => assert!(detail.contains("x")),
            other => panic!("期望 Other，实际 {other:?}"),
        }
    }

    /// 真机验收（M3-1）：连续开关 10 次无残留。`cargo test -- --ignored`。
    #[test]
    #[ignore]
    fn open_close_cycle_10_times() {
        for i in 1..=10 {
            let session = MtpSession::open().unwrap_or_else(|e| panic!("第 {i} 次打开失败: {e}"));
            let storages = block_on(session.device().storages())
                .unwrap_or_else(|e| panic!("第 {i} 次列存储失败: {e}"));
            assert!(!storages.is_empty(), "第 {i} 次应至少一个存储");
            session
                .close()
                .unwrap_or_else(|e| panic!("第 {i} 次释放失败: {e}"));
            eprintln!("第 {i} 轮 ok");
        }
    }
}
