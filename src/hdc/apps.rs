//! M4-2 应用列表：`bm dump -a` 逐行输出 bundle 名；解析是纯逻辑，必须有单测（AGENTS）。
//! 数量与手机设置一致性属真机人工验收；这里只保证解析口径（空行/错误行丢弃）。

use std::path::Path;
use std::time::Duration;

use super::client::run;
use super::error::HdcError;

pub const TIMEOUT: Duration = Duration::from_secs(10);

/// 纯逻辑：解析 `bm dump -a` 输出：一行一个 bundle 名；空行与 [Fail] 错误行丢弃。
pub fn parse_bundle_names(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .map(str::trim)
        // 真机首行是 `ID: 100:` 表头，不是 bundle 名（M4-3 验收发现）。
        .filter(|line| {
            !line.is_empty()
                && !line.starts_with("ID:")
                && !line.contains("[Fail]")
                && !line.contains("error")
        })
        .map(|line| line.to_string())
        .collect()
}

/// 同步抓 bundle 名列表（D-003：UI 线程不碰子进程，调用方放后台执行器）。
pub fn list_bundle_names(bin: &Path, serial: Option<&str>) -> Result<Vec<String>, HdcError> {
    // -t 是 hdc 全局参数，必须放在 shell 子命令之前（放后面会 [Fail] 且退出码 0）。
    let mut args: Vec<&str> = Vec::new();
    if let Some(s) = serial {
        args.push("-t");
        args.push(s);
    }
    args.extend(["shell", "bm", "dump", "-a"]);
    let out = run(bin, &args, TIMEOUT)?;
    Ok(parse_bundle_names(&out))
}

/// 安装/卸载超时（M4-3）：大 hap 推送需要余量。
pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(120);

/// 纯逻辑：hdc/bm 安装失败输出翻译为三句式中文。
pub fn translate_install_error(output: &str) -> String {
    let lower = output.to_lowercase();
    if lower.contains("signature") || lower.contains("sign") {
        return "发生了什么：hap 签名校验未通过，安装被拒绝。\n为什么：包没有用设备信任的证书签名（未签名或签名不匹配）。\n现在做什么：用 DevEco 自动签名或有效证书重签后再装。".to_string();
    }
    if lower.contains("version") {
        return "发生了什么：包版本冲突，安装被拒绝。\n为什么：设备上已有版本比安装包新，不允许降级覆盖。\n现在做什么：换更高版本的包再装。".to_string();
    }
    if lower.contains("permission") || lower.contains("denied") {
        return "发生了什么：设备拒绝了这次安装。\n为什么：系统正被其他安装流程占用，或权限不足。\n现在做什么：稍后重试；持续被拒就重启手机后再试。".to_string();
    }
    let first = output
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_string();
    format!("发生了什么：安装失败。\n为什么：{first}。\n现在做什么：核对包与设备状态后重试。")
}

/// 纯逻辑：卸载失败输出翻译为三句式中文。
pub fn translate_uninstall_error(output: &str) -> String {
    let lower = output.to_lowercase();
    if lower.contains("system") || lower.contains("permission") || lower.contains("denied") {
        return "发生了什么：这个应用卸载不了。\n为什么：它是系统预装应用或被系统占用。\n现在做什么：系统应用只能在手机设置里停用；三方应用稍后重试卸载。".to_string();
    }
    if lower.contains("not exist") || lower.contains("no such") || lower.contains("not found") {
        return "发生了什么：应用不在设备上。\n为什么：可能已被卸载，或 bundle 名不匹配。\n现在做什么：刷新应用列表后核对再试。".to_string();
    }
    let first = output
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_string();
    format!(
        "发生了什么：卸载失败。\n为什么：{first}。\n现在做什么：重试；持续失败就重启手机后再试。"
    )
}

/// 同步安装 hap（D-003：调用方放后台执行器）；replace=true 用 -r 覆盖安装。
pub fn install_hap(
    bin: &Path,
    serial: Option<&str>,
    path: &Path,
    replace: bool,
) -> Result<String, HdcError> {
    let Some(path_str) = path.to_str() else {
        return Err(HdcError::CommandFailed {
            cmd: "install".to_string(),
            code: None,
            stderr: "包路径含非 UTF-8 字符，hdc 无法传参".to_string(),
        });
    };
    let mut args: Vec<&str> = Vec::new();
    if let Some(s) = serial {
        args.push("-t");
        args.push(s);
    }
    args.push("install");
    if replace {
        args.push("-r");
    }
    args.push(path_str);
    let out = run(bin, &args, INSTALL_TIMEOUT)?;
    // 真机 quirk：安装失败退出码仍为 0，错误埋在 stdout（`error: ... code:`）。
    if out.contains("error:") || out.contains("failed") {
        return Err(HdcError::CommandFailed {
            cmd: "install".to_string(),
            code: None,
            stderr: out,
        });
    }
    Ok(out.trim().to_string())
}

/// 同步卸载 bundle：`bm uninstall -n`（hdc 无 uninstall 子命令，真机 help 确认）。
pub fn uninstall_bundle(
    bin: &Path,
    serial: Option<&str>,
    bundle: &str,
) -> Result<String, HdcError> {
    let mut args: Vec<&str> = Vec::new();
    if let Some(s) = serial {
        args.push("-t");
        args.push(s);
    }
    args.extend(["shell", "bm", "uninstall", "-n", bundle]);
    let out = run(bin, &args, INSTALL_TIMEOUT)?;
    // 同安装：失败退出码仍为 0，错误在 stdout。
    if out.contains("error:") || out.contains("failed") {
        return Err(HdcError::CommandFailed {
            cmd: "uninstall".to_string(),
            code: None,
            stderr: out,
        });
    }
    Ok(out.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::parse_bundle_names;

    /// 真机验收（M4-2）：`bm dump -a` 能解析出非空列表。`cargo test -- --ignored`。
    #[test]
    #[ignore]
    fn real_device_bundle_names() {
        let Some(bin) = super::super::paths::find_hdc() else {
            panic!("找不到 hdc");
        };
        let names = super::list_bundle_names(&bin, None).expect("bm dump -a 应成功");
        assert!(
            names.len() > 10,
            "应解析出 >10 个 bundle，实际 {}",
            names.len()
        );
        println!("[m4-2] 解析出 {} 个 bundle，首项 {}", names.len(), names[0]);
    }

    #[test]
    fn install_error_translation_covers_matrix() {
        let sig = super::translate_install_error("install failed: signature verify fail");
        assert!(sig.contains("签名") && sig.contains("现在做什么"));
        let ver = super::translate_install_error("install failed: version code downgrade -24");
        assert!(ver.contains("版本冲突"));
        let perm = super::translate_install_error("[Fail] permission denied");
        assert!(perm.contains("设备拒绝"));
        let other = super::translate_install_error("install failed: unknown reason 42");
        assert!(other.contains("unknown reason 42") && other.contains("安装失败"));
    }

    #[test]
    fn uninstall_error_translation_covers_matrix() {
        let sys = super::translate_uninstall_error("fail: system app can not be removed");
        assert!(sys.contains("系统预装"));
        let missing = super::translate_uninstall_error("bundle not exist");
        assert!(missing.contains("不在设备上"));
    }

    #[test]
    fn parse_drops_empty_and_error_lines() {
        let out = "ID: 100:\ncom.huawei.hmos.settings\n\n[Fail]no permission\ncom.tencent.mm\n  com.alipay.arkome  \n";
        let names = parse_bundle_names(out);
        assert_eq!(
            names,
            vec![
                "com.huawei.hmos.settings".to_string(),
                "com.tencent.mm".to_string(),
                "com.alipay.arkome".to_string(),
            ]
        );
    }

    #[test]
    fn parse_empty_output() {
        assert!(parse_bundle_names("").is_empty());
        assert!(parse_bundle_names("[Fail]boom\n").is_empty());
    }
}
