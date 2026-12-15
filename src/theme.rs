//! 语义 token：全应用颜色/字号/字重/圆角的唯一来源（开发计划 5.2）。
//! 视图禁止硬编码色值与字号；新增颜色先加 token，再补两套取值，不允许只写浅色。

use gpui::{FontWeight, Pixels, Rgba, px, rgb, rgba};

/// 一套主题的完整取值。`light()` / `dark()` 的字段集合必须一致。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    // —— 背景 ——
    pub bg_sidebar: Rgba,
    pub bg_content: Rgba,
    pub bg_card: Rgba,
    pub bg_input: Rgba,
    pub bg_hover: Rgba,
    pub bg_selected: Rgba,
    // —— 边框 ——
    pub border_default: Rgba,
    pub border_strong: Rgba,
    // —— 文字 ——
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_tertiary: Rgba,
    /// 输入框占位符（M3-9）；比 tertiary 更淡，两套主题各自给值。
    pub text_placeholder: Rgba,
    /// 文本选区背景（M3-9 内联输入）；半透明强调色。
    pub selection_bg: Rgba,
    // —— 强调与状态色 ——
    pub accent: Rgba,
    pub accent_subtle: Rgba,
    pub success: Rgba,
    pub warning: Rgba,
    pub danger: Rgba,
    /// 设备被占用（MTP 被抢占）指示点；计划 4.3 的橙点，与 warning 的黄点区分。
    pub occupied: Rgba,
    /// 强调色背景上的文字（primary/danger 按钮、开关旋钮）；两套主题同值纯白。
    pub on_accent: Rgba,
    // —— 阴影与遮罩 ——
    pub shadow_card: Rgba,
    pub scrim: Rgba,
    // —— 字号（页面标题 22 / 卡片标题 15 / 正文 13 / 说明 11）——
    pub font_page_title: Pixels,
    pub font_card_title: Pixels,
    pub font_body: Pixels,
    pub font_caption: Pixels,
    // —— 字重（600 / 500 / 400）——
    pub weight_page_title: FontWeight,
    pub weight_card_title: FontWeight,
    // —— 圆角（卡片 12 / 控件 8 / 胶囊 999）——
    pub radius_card: Pixels,
    pub radius_control: Pixels,
    pub radius_pill: Pixels,
}

impl Theme {
    pub fn light() -> Self {
        Self {
            bg_sidebar: rgb(0xF4F4F6),
            bg_content: rgb(0xFFFFFF),
            bg_card: rgb(0xFFFFFF),
            bg_input: rgb(0xFFFFFF),
            bg_hover: rgb(0xEFEFF2),
            bg_selected: rgb(0xE8F1FF),
            border_default: rgb(0xE6E6EB),
            border_strong: rgb(0xD5D5DA),
            text_primary: rgb(0x1D1D1F),
            text_secondary: rgb(0x6E6E73),
            text_tertiary: rgb(0x9A9AA0),
            text_placeholder: rgba(0x00000059),
            selection_bg: rgba(0x3311FF30),
            accent: rgb(0x0A84FF),
            accent_subtle: rgb(0xE8F1FF),
            success: rgb(0x30A46C),
            warning: rgb(0xE5A000),
            danger: rgb(0xE5484D),
            occupied: rgb(0xEA580C),
            on_accent: rgb(0xFFFFFF),
            shadow_card: black_alpha(0.08),
            scrim: black_alpha(0.25),
            font_page_title: px(22.0),
            font_card_title: px(15.0),
            font_body: px(13.0),
            font_caption: px(11.0),
            weight_page_title: FontWeight(600.0),
            weight_card_title: FontWeight(500.0),
            radius_card: px(12.0),
            radius_control: px(8.0),
            radius_pill: px(999.0),
        }
    }

    pub fn dark() -> Self {
        Self {
            bg_sidebar: rgb(0x1C1C1E),
            bg_content: rgb(0x161617),
            bg_card: rgb(0x1F1F21),
            bg_input: rgb(0x242426),
            bg_hover: rgb(0x2A2A2D),
            bg_selected: rgb(0x143A5E),
            border_default: rgb(0x2E2E31),
            border_strong: rgb(0x3A3A3E),
            text_primary: rgb(0xF5F5F7),
            text_secondary: rgb(0xA1A1A6),
            text_tertiary: rgb(0x6E6E73),
            text_placeholder: rgba(0xFFFFFF59),
            selection_bg: rgba(0x4C8DFF40),
            accent: rgb(0x0A84FF),
            accent_subtle: rgb(0x12324F),
            success: rgb(0x3DD68C),
            warning: rgb(0xFFC53D),
            danger: rgb(0xFF6369),
            occupied: rgb(0xF97316),
            on_accent: rgb(0xFFFFFF),
            shadow_card: black_alpha(0.40),
            scrim: black_alpha(0.55),
            font_page_title: px(22.0),
            font_card_title: px(15.0),
            font_body: px(13.0),
            font_caption: px(11.0),
            weight_page_title: FontWeight(600.0),
            weight_card_title: FontWeight(500.0),
            radius_card: px(12.0),
            radius_control: px(8.0),
            radius_pill: px(999.0),
        }
    }
}

/// 主题模式：跟随系统或强制浅色/深色（M1-2 手动覆盖入口）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// UI 渲染与配置写回的枚举顺序。
    pub const ALL: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];

    /// 配置文件存储值。
    pub const fn as_str(self) -> &'static str {
        match self {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(ThemeMode::System),
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            _ => None,
        }
    }

    /// UI 展示文案。
    pub const fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "跟随系统",
            ThemeMode::Light => "浅色",
            ThemeMode::Dark => "深色",
        }
    }
}

/// 按模式解析主题；System 模式跟随窗口外观（M1-2）。
pub fn resolve(mode: ThemeMode, appearance: gpui::WindowAppearance) -> Theme {
    match mode {
        ThemeMode::System => for_appearance(appearance),
        ThemeMode::Light => Theme::light(),
        ThemeMode::Dark => Theme::dark(),
    }
}

/// 按窗口外观选主题；Vibrant* 归入对应明暗族。
pub fn for_appearance(appearance: gpui::WindowAppearance) -> Theme {
    match appearance {
        gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight => Theme::light(),
        gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark => Theme::dark(),
    }
}

/// 指定透明度的纯黑，用于阴影与遮罩。
fn black_alpha(alpha: f32) -> Rgba {
    Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: alpha,
    }
}

/// WCAG 相对亮度，用于对比度校验（计划 4.4：正文 ≥ 4.5:1，次要文字 ≥ 3:1）。
/// 目前只有单测用；M1 组件若需在非测试代码里算对比度再放开。
#[cfg(test)]
fn relative_luminance(color: Rgba) -> f64 {
    fn channel(v: f32) -> f64 {
        let v = v as f64;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0752 * channel(color.b)
}

/// WCAG 对比度，范围 1..=21。
#[cfg(test)]
pub fn contrast_ratio(fg: Rgba, bg: Rgba) -> f32 {
    let (l1, l2) = (relative_luminance(fg), relative_luminance(bg));
    let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    ((lighter + 0.05) / (darker + 0.05)) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 两套主题的对比度硬性要求（R13：深色主题发灰要在 CI 拦住）。
    #[test]
    fn contrast_requirements_met() {
        for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
            let primary = contrast_ratio(theme.text_primary, theme.bg_content);
            let secondary = contrast_ratio(theme.text_secondary, theme.bg_content);
            assert!(primary >= 4.5, "{name} 正文对比度 {primary:.2} < 4.5");
            assert!(
                secondary >= 3.0,
                "{name} 次要文字对比度 {secondary:.2} < 3.0"
            );
        }
    }

    /// 两套取值必须有实质差异，防止只改了一套。
    #[test]
    fn light_and_dark_differ() {
        let (light, dark) = (Theme::light(), Theme::dark());
        assert_ne!(light.bg_content, dark.bg_content);
        assert_ne!(light.text_primary, dark.text_primary);
        assert_ne!(light.shadow_card, dark.shadow_card);
    }
}
