//! 预置主题：默认浅色 / 深色采用 GitHub Light 与 Ayu Dark，另附几套常见配色。
//!
//! 每套主题只定义 [`Palette`] 的 13 个界面颜色；语法高亮、代码块等
//! gpui-kit 内置样式跟随主题的明暗（[`ThemePreset::dark`]）切换，
//! 配色最终由 [`super::apply_theme_with_palette`] 注入全局 `Theme`。

use super::Palette;
use crate::i18n;

/// 一套预置主题。
#[derive(Clone, Copy, Debug)]
pub struct ThemePreset {
    /// 写入 `config.json` `theme` 字段的标识
    pub id: &'static str,
    /// 设置面板与顶栏主题菜单中显示的名称
    pub name: &'static str,
    /// 设置面板按钮的元素 id（driver 自动化定位用）
    pub element_id: &'static str,
    /// 是否深色主题
    pub dark: bool,
    /// 应用界面调色板
    pub palette: Palette,
}

/// 全部预置主题（含默认浅色 `light` 与默认深色 `dark`）。
pub const PRESETS: &[ThemePreset] = &[
    // GitHub Light（默认浅色，GitHub Primer 浅色配色）
    ThemePreset {
        id: "light",
        name: i18n::THEME_GITHUB_LIGHT,
        element_id: "set-theme-light",
        dark: false,
        palette: Palette {
            bg: 0xffffff,
            sidebar_bg: 0xf6f8fa,
            bar_bg: 0xf6f8fa,
            border: 0xd0d7de,
            fg: 0x1f2328,
            muted: 0x656d76,
            accent: 0x0969da,
            accent_hover: 0x0550ae,
            topbar_hover: 0xeaeef2,
            selected: 0xddf4ff,
            hover: 0xf3f4f6,
            danger: 0xcf222e,
            success: 0x1a7f37,
        },
    },
    // 古籍：宣纸底色 + 墨褐文字 + 朱砂强调
    ThemePreset {
        id: "ancient",
        name: i18n::THEME_ANCIENT,
        element_id: "set-theme-ancient",
        dark: false,
        palette: Palette {
            bg: 0xf5ecd7,
            sidebar_bg: 0xefe4c9,
            bar_bg: 0xefe4c9,
            border: 0xd9c8a4,
            fg: 0x3b2f2a,
            muted: 0x8a7a63,
            accent: 0x9c2f24,
            accent_hover: 0x7d241b,
            topbar_hover: 0xe8dcc0,
            selected: 0xe6d3a8,
            hover: 0xede2c9,
            danger: 0xc0392b,
            success: 0x5c7a4a,
        },
    },
    // Ayu Dark（默认深色，Zed 的 Ayu Dark 配色）
    ThemePreset {
        id: "dark",
        name: i18n::THEME_AYU_DARK,
        element_id: "set-theme-dark",
        dark: true,
        palette: Palette {
            bg: 0x0a0e14,
            sidebar_bg: 0x0d1017,
            bar_bg: 0x0d1017,
            border: 0x1b1f27,
            fg: 0xb3b1ad,
            muted: 0x626a73,
            accent: 0xe6b450,
            accent_hover: 0xffb454,
            topbar_hover: 0x151a21,
            selected: 0x1f2a36,
            hover: 0x141821,
            danger: 0xf07178,
            success: 0xaad94c,
        },
    },
    // One Dark（Atom）
    ThemePreset {
        id: "one-dark",
        name: i18n::THEME_ONE_DARK,
        element_id: "set-theme-one-dark",
        dark: true,
        palette: Palette {
            bg: 0x282c34,
            sidebar_bg: 0x21252b,
            bar_bg: 0x21252b,
            border: 0x3e4451,
            fg: 0xabb2bf,
            muted: 0x7f848e,
            accent: 0x61afef,
            accent_hover: 0x8ac2f5,
            topbar_hover: 0x2c313a,
            selected: 0x3e4451,
            hover: 0x2c313a,
            danger: 0xe06c75,
            success: 0x98c379,
        },
    },
    // Nord
    ThemePreset {
        id: "nord",
        name: i18n::THEME_NORD,
        element_id: "set-theme-nord",
        dark: true,
        palette: Palette {
            bg: 0x2e3440,
            sidebar_bg: 0x272c36,
            bar_bg: 0x272c36,
            border: 0x3b4252,
            fg: 0xeceff4,
            muted: 0x81a1c1,
            accent: 0x88c0d0,
            accent_hover: 0x8fbcbb,
            topbar_hover: 0x3b4252,
            selected: 0x434c5e,
            hover: 0x3b4252,
            danger: 0xbf616a,
            success: 0xa3be8c,
        },
    },
    // Dracula
    ThemePreset {
        id: "dracula",
        name: i18n::THEME_DRACULA,
        element_id: "set-theme-dracula",
        dark: true,
        palette: Palette {
            bg: 0x282a36,
            sidebar_bg: 0x21222c,
            bar_bg: 0x21222c,
            border: 0x44475a,
            fg: 0xf8f8f2,
            muted: 0x6272a4,
            accent: 0xbd93f9,
            accent_hover: 0xc7a6fa,
            topbar_hover: 0x343746,
            selected: 0x44475a,
            hover: 0x343746,
            danger: 0xff5555,
            success: 0x50fa7b,
        },
    },
    // RustRover Dark（JetBrains New UI 深色）
    ThemePreset {
        id: "rustrover-dark",
        name: i18n::THEME_RUSTROVER_DARK,
        element_id: "set-theme-rustrover-dark",
        dark: true,
        palette: Palette {
            bg: 0x1e1f22,
            sidebar_bg: 0x2b2d30,
            bar_bg: 0x2b2d30,
            border: 0x393b40,
            fg: 0xdfe1e5,
            muted: 0x868a91,
            accent: 0x3574f0,
            accent_hover: 0x548af7,
            topbar_hover: 0x35383d,
            selected: 0x2e436e,
            hover: 0x35383d,
            danger: 0xf75464,
            success: 0x5fb865,
        },
    },
];

/// 按 id 查找预置主题。
pub fn preset(id: &str) -> Option<&'static ThemePreset> {
    PRESETS.iter().find(|item| item.id == id)
}

/// 解析配置中的主题 id；缺失或未知时按 `fallback_dark` 回退到默认浅色 / 深色。
pub fn resolve(id: Option<&str>, fallback_dark: bool) -> &'static ThemePreset {
    id.and_then(preset)
        .unwrap_or_else(|| default_preset(fallback_dark))
}

/// 默认浅色 / 深色主题（`light` / `dark`）。
pub fn default_preset(dark: bool) -> &'static ThemePreset {
    preset(if dark { "dark" } else { "light" }).expect("默认主题必须存在")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_unique_ids_and_matching_brightness() {
        let mut ids: Vec<_> = PRESETS.iter().map(|item| item.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), PRESETS.len(), "主题 id 不能重复");

        for item in PRESETS {
            let bg = item.palette.bg;
            let average = ((bg >> 16 & 0xff) + (bg >> 8 & 0xff) + (bg & 0xff)) / 3;
            assert_eq!(
                average > 128,
                !item.dark,
                "主题 {} 的背景亮度应与明暗标记一致",
                item.id
            );
            assert!(
                !item.name.is_empty() && !item.element_id.is_empty(),
                "主题 {} 缺少名称或元素 id",
                item.id
            );
        }
    }

    #[test]
    fn resolve_falls_back_to_default_light_or_dark() {
        assert_eq!(default_preset(false).id, "light");
        assert_eq!(default_preset(true).id, "dark");
        assert_eq!(resolve(Some("one-dark"), false).id, "one-dark");
        assert_eq!(resolve(Some("nord"), false).id, "nord");
        assert_eq!(resolve(Some("rustrover-dark"), false).id, "rustrover-dark");
        assert_eq!(resolve(Some("bogus"), false).id, "light");
        assert_eq!(resolve(Some("bogus"), true).id, "dark");
        assert_eq!(resolve(None, false).id, "light");
        // 默认浅色 / 深色分别复用 GitHub Light 与 Ayu Dark
        assert_eq!(resolve(Some("light"), true).name, "GitHub Light");
        assert_eq!(resolve(Some("dark"), false).name, "Ayu Dark");
        assert_eq!(resolve(Some("ancient"), true).name, "古籍");
    }
}
