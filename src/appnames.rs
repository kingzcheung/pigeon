//! 已知 bundle → 中文显示名映射（用户拍板：系统解析不了资源引用，应用内维护表）。
//! 真机实测 `bm dump -n` 只给 `$string:app_name` 资源引用，资源库 shell 拒读，
//! 中文名无法从设备解析；故本表只收「真机确认存在 + 名称有把握」的条目，宁缺毋滥。
//! 未映射的应用保持显示 bundle 名（不假装翻译）。新增条目须对着 `bm dump -a` 核存在性。

/// 静态映射表：(bundle, 中文显示名)。线性查找（260 行 × 24 项，成本可忽略）。
pub const KNOWN: &[(&str, &str)] = &[
    ("com.huawei.hmos.settings", "设置"),
    ("com.huawei.hmos.camera", "相机"),
    ("com.huawei.hmos.calculator", "计算器"),
    ("com.huawei.hmos.calendar", "日历"),
    ("com.huawei.hmos.clock", "时钟"),
    ("com.huawei.hmos.browser", "浏览器"),
    ("com.huawei.hmos.filemanager", "文件管理"),
    ("com.huawei.hmos.photos", "图库"),
    ("com.huawei.hmos.videoplayer", "视频"),
    ("com.huawei.hmos.soundrecorder", "录音机"),
    ("com.huawei.hmos.notepad", "备忘录"),
    ("com.huawei.hmos.health", "健康"),
    ("com.huawei.hmos.wallet", "钱包"),
    ("com.ohos.contacts", "联系人"),
    ("com.huawei.hmsapp.appgallery", "应用市场"),
    ("com.huawei.hmsapp.music", "音乐"),
    ("com.huawei.hmsapp.thememanager", "主题"),
    ("com.tencent.wechat", "微信"),
    ("com.alipay.mobile.client", "支付宝"),
    ("com.taobao.taobao4hmos", "淘宝"),
    ("com.netease.cloudmusic.hm", "网易云音乐"),
    ("com.tencent.weread.hmos", "微信读书"),
    ("com.yuewen.qqreaderhm", "QQ阅读"),
    ("com.tencent.mqq", "QQ"),
];

/// bundle → 中文显示名；未映射返回 None（调用方回落 bundle 名）。
pub fn display_name(bundle: &str) -> Option<&'static str> {
    KNOWN
        .iter()
        .find(|(b, _)| *b == bundle)
        .map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spot_checks() {
        assert_eq!(display_name("com.huawei.hmos.settings"), Some("设置"));
        assert_eq!(display_name("com.tencent.wechat"), Some("微信"));
        assert_eq!(display_name("com.unknown.app"), None);
    }

    #[test]
    fn keys_unique_and_well_formed() {
        let mut seen: Vec<&str> = Vec::new();
        for (bundle, name) in KNOWN {
            assert!(!seen.contains(bundle), "重复键: {bundle}");
            seen.push(bundle);
            assert!(
                bundle
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.'),
                "非法 bundle 键: {bundle}"
            );
            assert!(!name.is_empty(), "空名称: {bundle}");
        }
    }
}
