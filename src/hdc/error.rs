//! hdc 错误类型。
//! 用户可见文案统一三句式：发生了什么 → 为什么 → 现在做什么。

use std::fmt;

#[derive(Debug, Clone)]
pub enum HdcError {
    /// 探测路径全失败，没找到可执行的 hdc
    BinaryNotFound,
    /// `list targets` 为空：没检测到设备
    NoDevice,
    /// 设备处于未授权态，需要在手机上点「允许」
    Unauthorized,
    /// 命令超过时限被杀掉
    Timeout { cmd: String, secs: u64 },
    /// 命令非 0 退出
    CommandFailed {
        cmd: String,
        code: Option<i32>,
        stderr: String,
    },
    /// hdc 客户端与 server 版本不匹配（计划 4.2 已知坑 #6）
    VersionMismatch { detail: String },
}

impl fmt::Display for HdcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BinaryNotFound => write!(
                f,
                "未找到 hdc。DevEco Studio 未安装或 hdc 路径未配置。\n\
                 现在做什么：打开设置手动指定 hdc 路径，或安装 DevEco Studio 后重试。"
            ),
            Self::NoDevice => write!(
                f,
                "未检测到设备。数据线可能只支持充电，或设备未进入连接状态。\n\
                 现在做什么：重新插拔 USB 线，确认手机已解锁，然后点「重新检测」。"
            ),
            Self::Unauthorized => write!(
                f,
                "手机未信任这台 Mac。首次连接需要授权。\n\
                 现在做什么：解锁手机，在弹出的「是否允许 USB 调试」对话框点「允许」，然后重新检测。"
            ),
            Self::Timeout { cmd, secs } => write!(
                f,
                "hdc 命令超时（{cmd}，{secs}s）。设备或 hdc server 可能无响应。\n\
                 现在做什么：重新插拔设备；仍失败可在终端执行 `hdc kill` 后重启 hdc server。"
            ),
            Self::CommandFailed { cmd, code, stderr } => {
                let code_text = code.map(|c| c.to_string()).unwrap_or_else(|| "未知".into());
                write!(
                    f,
                    "hdc 命令执行失败（{cmd}，退出码 {code_text}）。\n\
                     设备返回：{stderr}\n\
                     现在做什么：按上面的设备返回排查；若是版本问题，执行 `hdc checkserver` 确认客户端与服务端版本一致。"
                )
            }
            Self::VersionMismatch { detail } => write!(
                f,
                "hdc 客户端与 server 版本不匹配，命令被拒绝。\n\
                 返回：{detail}\n\
                 现在做什么：终端执行 `hdc kill` 后重插设备，让 client 与 server 重新握手；仍失败则重启 DevEco Studio 对齐版本。"
            ),
        }
    }
}

impl HdcError {
    /// 错误类别标识：用于轮询差量比较（同类别连续失败不重复重绘）。
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::BinaryNotFound => "binary-not-found",
            Self::NoDevice => "no-device",
            Self::Unauthorized => "unauthorized",
            Self::Timeout { .. } => "timeout",
            Self::CommandFailed { .. } => "command-failed",
            Self::VersionMismatch { .. } => "version-mismatch",
        }
    }
}

impl std::error::Error for HdcError {}
