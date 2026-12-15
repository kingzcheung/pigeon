//! 字节格式化纯函数（AGENTS：纯逻辑必须有单测）。
//! 容量口径用十进制 GB，与手机「设置」里的显示习惯一致。

/// 字节数 → 人类可读串：512 → `512 B`，1536 → `1.5 KB`，256e9 → `256 GB`。
pub fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = n as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        return format!("{n} B");
    }
    let num = format!("{value:.1}");
    // 256.0 GB 显示成 256 GB：去掉无意义的小数尾零
    let num = num.trim_end_matches('0').trim_end_matches('.');
    format!("{num} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_across_units() {
        assert_eq!(human_bytes(0), "0 B");
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(999), "999 B");
        assert_eq!(human_bytes(1000), "1 KB");
        assert_eq!(human_bytes(1536), "1.5 KB");
        assert_eq!(human_bytes(1_500_000), "1.5 MB");
        assert_eq!(human_bytes(256_000_000_000), "256 GB");
        assert_eq!(human_bytes(128_400_000_000), "128.4 GB");
        assert_eq!(human_bytes(2_000_000_000_000_000), "2000 TB");
    }
}
