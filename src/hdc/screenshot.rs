//! M4-1 截图链路（控制面 HDC）：抓取 → 回传 → 远端清理。
//! 同步 std::process（D-003）；调用方负责放后台执行器，UI 线程不碰。
//! 远端临时文件固定路径，recv 后必删（失败不阻断，下次覆盖）。

use std::path::Path;
use std::time::{Duration, Instant};

use super::client::run;
use super::error::HdcError;

/// 远端临时截图路径：/data/local/tmp 是 shell 身份可写区（不假设 root）。
pub const REMOTE: &str = "/data/local/tmp/pigeon_shot.jpeg";
/// 单步超时：真机截图含编码回传，10s 上限（验收 5s 内出图另计端到端）。
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// 一次截图结果：字节 + 端到端耗时（验收「5s 内出图」用）。
pub struct Shot {
    pub bytes: Vec<u8>,
    pub elapsed: Duration,
}

/// 抓取 → 回传 → 清理；任一步失败带原文进 `HdcError`。
pub fn capture(bin: &Path, serial: Option<&str>, local: &Path) -> Result<Shot, HdcError> {
    let start = Instant::now();

    // -t 是 hdc 全局参数，必须放在 shell 之前（放后面会 [Fail] 且退出码 0）。
    let mut snap: Vec<&str> = Vec::new();
    if let Some(s) = serial {
        snap.push("-t");
        snap.push(s);
    }
    snap.extend(["shell", "snapshot_display", "-f", REMOTE]);
    run(bin, &snap, TIMEOUT)?;

    let local_str = local.to_string_lossy().to_string();
    let mut recv: Vec<&str> = Vec::new();
    if let Some(s) = serial {
        recv.push("-t");
        recv.push(s);
    }
    recv.extend(["file", "recv", REMOTE, local_str.as_str()]);
    run(bin, &recv, TIMEOUT)?;

    // 清理远端临时文件：失败不阻断本次截图（下次 snapshot 会覆盖）。
    let mut clean: Vec<&str> = Vec::new();
    if let Some(s) = serial {
        clean.push("-t");
        clean.push(s);
    }
    clean.extend(["shell", "rm", "-f", REMOTE]);
    let _ = run(bin, &clean, TIMEOUT);

    let bytes = std::fs::read(local).map_err(|e| HdcError::CommandFailed {
        cmd: format!("read {}", local.display()),
        code: None,
        stderr: e.to_string(),
    })?;
    Ok(Shot {
        bytes,
        elapsed: start.elapsed(),
    })
}

/// 截图失败的三句式：锁屏/休眠是最常见原因，引导先解锁（验收「锁屏提示正确」）。
pub fn failure_message(err: &HdcError) -> String {
    let detail = match err {
        HdcError::Unauthorized => "设备未授权，手机弹窗点「允许」后重试。".to_string(),
        HdcError::NoDevice => "未检测到设备。".to_string(),
        other => format!("HDC 通道报错：{other}。"),
    };
    format!(
        "发生了什么：截图失败。为什么：{detail}手机锁屏或休眠时抓不到画面。\n现在做什么：唤醒并解锁手机后重试；持续失败检查 hdc 连接（概览页可重新检测）。"
    )
}
