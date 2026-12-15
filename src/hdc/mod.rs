//! HDC 控制面封装：设备信息、截图、应用、日志、重启、shell 都走这里。
//! 对外只暴露同步函数与纯数据类型（AGENTS 约定）；UI 层不直接 `Command::new`。

pub mod apps;
pub mod client;
pub mod error;
pub mod logs;
pub mod parse;
pub mod paths;
pub mod screenshot;

pub use error::HdcError;

use std::path::PathBuf;
use std::time::Duration;

/// 单条 hdc 命令的默认超时（开发计划 4.2：3s）。
pub const CMD_TIMEOUT: Duration = Duration::from_secs(3);

/// 设备基础信息。M2-1 探针完整化：name/model/brand/os/api/kernel/serial。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub serial: String,
    /// `const.product.name`，如「HUAWEI Mate 80」
    pub name: String,
    /// `const.product.model`，如 VYG-AL30
    pub model: String,
    /// `const.product.brand`，如 HUAWEI
    pub brand: String,
    /// `const.ohos.fullname`，如 OpenHarmony-7.0.0.130
    pub os_version: String,
    /// `uname -r`，如 HongMeng Kernel 1.13.0
    pub kernel: String,
    /// `const.ohos.apiversion`，如 26
    pub api_level: String,
}

/// 探测结果：hdc 可执行路径 + 第一台设备的信息。
/// 多设备时先取第一台；设备选择 UI 在 M2 补。
#[derive(Debug, Clone)]
pub struct ProbeOutput {
    pub hdc_path: PathBuf,
    pub device: DeviceInfo,
}

/// 完整探测：找 hdc → 列设备 → 取基础参数。
/// 每一步的错误都带用户可操作的中文提示。
pub fn probe() -> Result<ProbeOutput, HdcError> {
    let hdc_path = paths::find_hdc().ok_or(HdcError::BinaryNotFound)?;
    let device = probe_first_device(&hdc_path)?;
    Ok(ProbeOutput { hdc_path, device })
}

/// 在已确定 hdc 路径的前提下探测第一台设备。
pub fn probe_first_device(hdc_path: &std::path::Path) -> Result<DeviceInfo, HdcError> {
    let stdout = client::run(hdc_path, &["list", "targets"], CMD_TIMEOUT).map_err(classify)?;
    // 未授权态：targets 里即使有序列号设备也不可用，直接进引导分支
    if parse::has_unauthorized(&stdout) {
        return Err(HdcError::Unauthorized);
    }
    let targets = parse::parse_targets(&stdout);
    let serial = match targets.into_iter().next() {
        Some(serial) => serial,
        None => return Err(HdcError::NoDevice),
    };

    let name = get_param(hdc_path, "const.product.name")?;
    let model = get_param(hdc_path, "const.product.model")?;
    let api_level = get_param(hdc_path, "const.ohos.apiversion")?;
    let brand = get_param(hdc_path, "const.product.brand")?;
    let os_version = get_param(hdc_path, "const.ohos.fullname")?;
    // kernel 不走 param：真机验证 `uname -r` 是唯一稳定来源
    let kernel = client::run(hdc_path, &["shell", "uname", "-r"], CMD_TIMEOUT)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    Ok(DeviceInfo {
        serial,
        name,
        model,
        brand,
        os_version,
        kernel,
        api_level,
    })
}

/// 错误分类：hdc 版本不匹配在命令层表现为 connect failed / version 字样，
/// 单独成类以便空状态页给「对齐版本」的三步指引（计划 M2-5）。
fn classify(err: HdcError) -> HdcError {
    match err {
        HdcError::CommandFailed { stderr, .. }
            if stderr.contains("version") || stderr.contains("connect failed") =>
        {
            HdcError::VersionMismatch { detail: stderr }
        }
        other => other,
    }
}

/// 读单个系统参数；取不到时给空串而不是报错——
/// 个别机型可能缺某个 key，缺字段不该让整次探测失败。
fn get_param(hdc_path: &std::path::Path, key: &str) -> Result<String, HdcError> {
    let stdout =
        client::run(hdc_path, &["shell", "param", "get", key], CMD_TIMEOUT).map_err(classify)?;
    let value = parse::parse_param(&stdout).unwrap_or_default();
    // 重启窗口内 param 可能返回 [Fail] 错误文本；当缺失处理，避免污染设备卡
    if value.trim_start().starts_with("[Fail]") {
        return Ok(String::new());
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真机探测（M0-3 验收）：`cargo test -- --ignored --nocapture`。
    /// 需要 Mate 80 已连接并授权；无设备时会走错误分支，正好验证错误文案。
    #[test]
    #[ignore]
    fn probe_real_device() {
        match probe() {
            Ok(out) => {
                println!("hdc 路径: {}", out.hdc_path.display());
                println!("设备: {:?}", out.device);
                assert!(!out.device.serial.is_empty());
                assert!(!out.device.model.is_empty(), "model 不应为空");
                assert!(!out.device.os_version.is_empty(), "os 版本不应为空");
                assert!(!out.device.kernel.is_empty(), "kernel 不应为空");
            }
            Err(e) => {
                println!("探测失败（预期分支）:\n{e}");
                panic!("真机探测失败");
            }
        }
    }
}
