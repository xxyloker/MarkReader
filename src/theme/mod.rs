//! 主题：默认浅色 / 深色与多套预置配色，并同步到 gpui-kit 的全局 `Theme`，
//! 让 Editor、TextView、Button 等内置控件跟随应用配色。

mod presets;

pub use presets::{PRESETS, ThemePreset, default_preset, preset, resolve};

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Rgba, Window, rgb};

/// 应用自有配色；与 gpui-kit 的 `Theme` 保持同步。
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// 编辑区 / 预览区背景
    pub bg: u32,
    /// 侧栏背景
    pub sidebar_bg: u32,
    /// 顶栏 / 状态栏背景
    pub bar_bg: u32,
    /// 分割线 / 边框
    pub border: u32,
    /// 主文字色
    pub fg: u32,
    /// 次要文字色
    pub muted: u32,
    /// 强调色（链接、选中、主按钮）
    pub accent: u32,
    /// 强调色悬停
    pub accent_hover: u32,
    /// 顶栏按钮悬停背景
    pub topbar_hover: u32,
    /// 选中项背景
    pub selected: u32,
    /// 悬停背景
    pub hover: u32,
    /// 错误色
    pub danger: u32,
    /// 成功色
    pub success: u32,
}

impl Palette {
    pub const LIGHT: Self = Self {
        bg: 0xffffff,
        sidebar_bg: 0xfafafa,
        bar_bg: 0xfafafa,
        border: 0xe5e5e5,
        fg: 0x171717,
        muted: 0x737373,
        accent: 0x2563eb,
        accent_hover: 0x1d4ed8,
        topbar_hover: 0xe8e8e8,
        selected: 0xdbeafe,
        hover: 0xf0f0f0,
        danger: 0xdc2626,
        success: 0x16a34a,
    };

    pub const DARK: Self = Self {
        bg: 0x121315,
        sidebar_bg: 0x0d0e10,
        bar_bg: 0x0d0e10,
        border: 0x26282c,
        fg: 0xe5e7eb,
        muted: 0x8f96a3,
        accent: 0x60a5fa,
        accent_hover: 0x93c5fd,
        topbar_hover: 0x222428,
        selected: 0x1d3554,
        hover: 0x1c1e22,
        danger: 0xf87171,
        success: 0x4ade80,
    };

    pub fn for_dark(dark: bool) -> Self {
        if dark { Self::DARK } else { Self::LIGHT }
    }

    #[inline]
    pub fn color(&self, value: u32) -> Rgba {
        rgb(value)
    }
}

/// 切换浅色 / 深色主题，并把配色注入 gpui-kit 的全局 `Theme`。
pub fn apply_theme(dark: bool, window: Option<&mut Window>, cx: &mut App) {
    apply_theme_with_palette(dark, None, window, cx);
}

/// 切换主题并应用自定义调色板（`None` 使用内置配色）。
pub fn apply_theme_with_palette(
    dark: bool,
    palette: Option<Palette>,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, window, cx);

    let pal = palette.unwrap_or_else(|| Palette::for_dark(dark));
    Theme::update(cx, |theme| {
        theme.background = rgb(pal.bg).into();
        theme.foreground = rgb(pal.fg).into();
        theme.border = rgb(pal.border).into();
        theme.muted = rgb(pal.hover).into();
        theme.muted_foreground = rgb(pal.muted).into();
        theme.accent = rgb(pal.hover).into();
        theme.accent_foreground = rgb(pal.fg).into();
        theme.primary = rgb(pal.accent).into();
        theme.primary_hover = rgb(pal.accent_hover).into();
        theme.primary_active = rgb(pal.accent_hover).into();
        theme.primary_foreground = rgb(0xffffff).into();
        theme.ring = rgb(pal.accent).into();
        theme.link = rgb(pal.accent).into();
        theme.link_hover = rgb(pal.accent_hover).into();
        theme.link_active = rgb(pal.accent_hover).into();
        theme.caret = rgb(pal.accent).into();
        theme.sidebar = rgb(pal.sidebar_bg).into();
        theme.sidebar_foreground = rgb(pal.fg).into();
        theme.sidebar_border = rgb(pal.border).into();
        theme.sidebar_accent = rgb(pal.selected).into();
        theme.sidebar_accent_foreground = rgb(pal.fg).into();
        theme.title_bar = rgb(pal.bar_bg).into();
        theme.title_bar_border = rgb(pal.border).into();
        theme.status_bar = rgb(pal.bar_bg).into();
        theme.status_bar_border = rgb(pal.border).into();
        theme.tab_bar = rgb(pal.bar_bg).into();
        theme.tab = rgb(pal.bar_bg).into();
        theme.tab_active = rgb(pal.bg).into();
        theme.tab_foreground = rgb(pal.muted).into();
        theme.tab_active_foreground = rgb(pal.fg).into();
        theme.list_hover = rgb(pal.hover).into();
        theme.list_active = rgb(pal.selected).into();
        theme.input = rgb(pal.border).into();
        theme.popover = rgb(pal.bg).into();
        theme.popover_foreground = rgb(pal.fg).into();
        theme.danger = rgb(pal.danger).into();
        theme.success = rgb(pal.success).into();
        theme.scrollbar_thumb = rgb(pal.muted).into();
        theme.table_head = rgb(pal.hover).into();
        theme.table_head_foreground = rgb(pal.muted).into();
        theme.table_hover = rgb(pal.hover).into();
    });
}
