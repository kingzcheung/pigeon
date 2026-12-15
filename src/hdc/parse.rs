//! hdc 输出解析，全部是纯函数，单测覆盖（开发计划 7.1 `hdc::parse`）。
//! 只处理 M0-3 需要的 `list targets` 与 `param get`；`bm dump` 解析在 M4-2 补。

/// 解析 `hdc list targets` 输出：一行一个序列号。
/// 无设备时输出为空或占位词 `Empty`，都要过滤掉。
pub fn parse_targets(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.eq_ignore_ascii_case("empty"))
        .map(String::from)
        .collect()
}

/// 输出里是否出现未授权标记。
/// 鸿蒙 hdc 对未信任设备会带 `Unauthorized` 字样（具体形态以 M2 真机观察为准）。
pub fn has_unauthorized(stdout: &str) -> bool {
    stdout
        .lines()
        .map(str::trim)
        .any(|line| line.contains("Unauthorized") || line.contains("unauthorized"))
}

/// 解析 `param get` 输出：取第一个非空行，去掉 `\r\n` 与首尾空白。
/// hdc 在 Windows 风格的换行或尾部空白下也能取到干净值。
pub fn parse_param(stdout: &str) -> Option<String> {
    stdout
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_empty_output() {
        assert!(parse_targets("").is_empty());
        assert!(parse_targets("\n\n").is_empty());
        assert!(parse_targets("Empty\n").is_empty());
        assert!(parse_targets("empty\r\n").is_empty());
    }

    #[test]
    fn targets_single_device() {
        assert_eq!(
            parse_targets("7GG0226818002061\n"),
            vec!["7GG0226818002061".to_string()]
        );
    }

    #[test]
    fn targets_multiple_devices() {
        assert_eq!(
            parse_targets("AAA111\nBBB222\n"),
            vec!["AAA111".to_string(), "BBB222".to_string()]
        );
    }

    #[test]
    fn targets_ignores_blank_lines_around_serials() {
        assert_eq!(parse_targets("\n AAA111 \n\n"), vec!["AAA111".to_string()]);
    }

    #[test]
    fn unauthorized_detected() {
        assert!(has_unauthorized("7GG0226818002061\tUnauthorized"));
        assert!(has_unauthorized("Unauthorized"));
        assert!(!has_unauthorized("7GG0226818002061"));
    }

    #[test]
    fn param_with_crlf_and_spaces() {
        assert_eq!(
            parse_param("HUAWEI Mate 80\r\n"),
            Some("HUAWEI Mate 80".to_string())
        );
        assert_eq!(parse_param("  26 \n"), Some("26".to_string()));
    }

    #[test]
    fn param_takes_first_non_empty_line() {
        assert_eq!(
            parse_param("\n\nVYG-AL30\nextra\n"),
            Some("VYG-AL30".to_string())
        );
    }

    #[test]
    fn param_empty_returns_none() {
        assert_eq!(parse_param(""), None);
        assert_eq!(parse_param("\n  \n"), None);
    }
}
