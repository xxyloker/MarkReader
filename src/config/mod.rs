//! 配置读写：保存于用户配置目录的 `config.json`，字段全部可选并带默认值，
//! 保证旧版本配置可以被新版本读取。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::theme::{self, Palette, ThemePreset};

/// 最多保留的最近文件数量。
pub const MAX_RECENT: usize = 12;

/// 自定义主题：在 config.json 的 `custom_theme` 中覆盖调色板颜色。
///
/// 颜色为十六进制字符串（`#rrggbb` 或 `#rgb`），未填写的项使用内置主题颜色。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CustomThemeConfig {
    /// 主题无法识别时作为基础模板的明暗；开启自定义主题时写入当前主题明暗。
    #[serde(default)]
    pub dark: Option<bool>,
    #[serde(default)]
    pub bg: Option<String>,
    #[serde(default)]
    pub sidebar_bg: Option<String>,
    #[serde(default)]
    pub bar_bg: Option<String>,
    #[serde(default)]
    pub border: Option<String>,
    #[serde(default)]
    pub fg: Option<String>,
    #[serde(default)]
    pub muted: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub accent_hover: Option<String>,
    #[serde(default)]
    pub topbar_hover: Option<String>,
    #[serde(default)]
    pub selected: Option<String>,
    #[serde(default)]
    pub hover: Option<String>,
    #[serde(default)]
    pub danger: Option<String>,
    #[serde(default)]
    pub success: Option<String>,
}

impl CustomThemeConfig {
    /// 从现有调色板生成完整配置（供设置面板开启自定义主题时写入模板）。
    pub fn from_palette(palette: &Palette, dark: bool) -> Self {
        let hex = |value: u32| Some(format!("#{value:06x}"));
        Self {
            dark: Some(dark),
            bg: hex(palette.bg),
            sidebar_bg: hex(palette.sidebar_bg),
            bar_bg: hex(palette.bar_bg),
            border: hex(palette.border),
            fg: hex(palette.fg),
            muted: hex(palette.muted),
            accent: hex(palette.accent),
            accent_hover: hex(palette.accent_hover),
            topbar_hover: hex(palette.topbar_hover),
            selected: hex(palette.selected),
            hover: hex(palette.hover),
            danger: hex(palette.danger),
            success: hex(palette.success),
        }
    }

    /// 把自定义颜色叠加到基础调色板上；非法颜色忽略。
    pub fn resolve(&self, base: Palette) -> Palette {
        let pick = |over: &Option<String>, fallback: u32| {
            over.as_deref()
                .and_then(parse_hex_color)
                .unwrap_or(fallback)
        };
        Palette {
            bg: pick(&self.bg, base.bg),
            sidebar_bg: pick(&self.sidebar_bg, base.sidebar_bg),
            bar_bg: pick(&self.bar_bg, base.bar_bg),
            border: pick(&self.border, base.border),
            fg: pick(&self.fg, base.fg),
            muted: pick(&self.muted, base.muted),
            accent: pick(&self.accent, base.accent),
            accent_hover: pick(&self.accent_hover, base.accent_hover),
            topbar_hover: pick(&self.topbar_hover, base.topbar_hover),
            selected: pick(&self.selected, base.selected),
            hover: pick(&self.hover, base.hover),
            danger: pick(&self.danger, base.danger),
            success: pick(&self.success, base.success),
        }
    }
}

/// 解析 `#rgb` / `#rrggbb` 颜色字符串（不区分大小写）。
pub fn parse_hex_color(value: &str) -> Option<u32> {
    let text = value.trim().trim_start_matches('#');
    match text.len() {
        3 => {
            let mut out = 0u32;
            for ch in text.chars() {
                let digit = ch.to_digit(16)?;
                out = (out << 4) | digit;
                out = (out << 4) | digit;
            }
            Some(out)
        }
        6 => u32::from_str_radix(text, 16).ok(),
        _ => None,
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Config {
    /// 主题：预置主题 id，如 "light" | "dark" | "one-dark"（见 `theme::PRESETS`）
    #[serde(default)]
    pub theme: Option<String>,
    /// 上次打开的文件夹（工作区）
    #[serde(default)]
    pub folder: Option<PathBuf>,
    /// 上次打开的标签页
    #[serde(default)]
    pub open_files: Vec<PathBuf>,
    /// 上次激活的标签
    #[serde(default)]
    pub active_file: Option<PathBuf>,
    /// 视图模式："edit" | "split" | "preview"
    #[serde(default)]
    pub view_mode: Option<String>,
    /// 侧边栏是否可见
    #[serde(default)]
    pub sidebar: Option<bool>,
    /// 大纲面板是否可见
    #[serde(default)]
    pub outline: Option<bool>,
    /// 左侧文件栏宽度（px）
    #[serde(default)]
    pub sidebar_width: Option<f32>,
    /// 右侧大纲栏宽度（px）
    #[serde(default)]
    pub outline_width: Option<f32>,
    /// 自动保存
    #[serde(default)]
    pub auto_save: Option<bool>,
    /// 字号（px，11..=28）
    #[serde(default)]
    pub font_size: Option<f32>,
    /// 编辑区 ↔ 预览区同步滚动
    #[serde(default)]
    pub sync_scroll: Option<bool>,
    /// 预览文档宽度挡位："standard"（900）| "wide"（1200）| "full"（铺满）
    #[serde(default)]
    pub preview_width: Option<String>,
    /// 自定义主题颜色（config.json 内联配置，可选）
    #[serde(default)]
    pub custom_theme: Option<CustomThemeConfig>,
    /// 自定义快捷键：动作名 → 按键串（如 "save": "ctrl-s"），重启生效
    #[serde(default)]
    pub keybindings: BTreeMap<String, String>,
    /// 最近打开的文件（最新在前）
    #[serde(default)]
    pub recent: Vec<PathBuf>,
    /// 窗口几何（位置 / 尺寸 / 最大化），重启后恢复
    #[serde(default)]
    pub window: Option<WindowGeometry>,
}

/// 窗口几何（逻辑像素）。
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// 退出时是否处于最大化（还原尺寸仍保留在其余字段）
    #[serde(default)]
    pub maximized: bool,
}

impl Config {
    /// 当前生效的预置主题；`theme` 缺失或未知时按自定义主题的明暗回退。
    pub fn theme_preset(&self) -> &'static ThemePreset {
        let fallback_dark = self
            .custom_theme
            .as_ref()
            .and_then(|theme| theme.dark)
            .unwrap_or(false);
        theme::resolve(self.theme.as_deref(), fallback_dark)
    }

    pub fn theme_is_dark(&self) -> bool {
        self.theme_preset().dark
    }

    /// 生效的深色 / 浅色模式（与 [`Self::theme_is_dark`] 一致）。
    pub fn effective_dark(&self) -> bool {
        self.theme_is_dark()
    }
}

/// 用户配置目录：Linux `$XDG_CONFIG_HOME` / `~/.config`，Windows `%APPDATA%`，
/// macOS `~/Library/Application Support`。
pub fn config_dir() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("markreader"))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join("Library/Application Support/markreader"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .map(|dir| dir.join("markreader"))
    }
}

pub fn config_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("config.json"))
}

/// 读取配置；文件不存在或解析失败时返回默认配置。
pub fn load() -> Config {
    let Some(path) = config_path() else {
        return Config::default();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Config::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// 保存配置，返回错误信息（供状态栏提示）。
pub fn save(config: &Config) -> Result<(), String> {
    let Some(path) = config_path() else {
        return Err("找不到用户配置目录".to_string());
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|err| format!("创建配置目录失败：{err}"))?;
    }
    let json =
        serde_json::to_string_pretty(config).map_err(|err| format!("序列化配置失败：{err}"))?;
    crate::fs::write_atomic(&path, &json)
}

/// 把某个路径放到最近文件列表最前面，去重并截断到 [`MAX_RECENT`]。
pub fn push_recent(recent: &mut Vec<PathBuf>, path: &Path) {
    recent.retain(|item| item != path);
    recent.insert(0, path.to_path_buf());
    recent.truncate(MAX_RECENT);
}

/// 文件对话框的起始目录：优先当前文件所在目录，其次工作区目录与「文档」目录。
pub fn default_dir(folder: Option<&Path>, file: Option<&Path>) -> PathBuf {
    if let Some(dir) = file
        .and_then(|path| path.parent())
        .filter(|dir| dir.is_dir())
    {
        return dir.to_path_buf();
    }
    if let Some(dir) = folder.filter(|dir| dir.is_dir()) {
        return dir.to_path_buf();
    }
    if let Some(documents) = home_dir().map(|home| home.join("Documents"))
        && documents.is_dir()
    {
        return documents;
    }
    home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// 用户主目录：Windows 用 `%USERPROFILE%`，其余平台用 `HOME`。
fn home_dir() -> Option<PathBuf> {
    let key = if cfg!(target_os = "windows") {
        "USERPROFILE"
    } else {
        "HOME"
    };
    std::env::var_os(key).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_recent_moves_existing_to_front_and_dedups() {
        let mut recent = vec![PathBuf::from("/a.md"), PathBuf::from("/b.md")];
        push_recent(&mut recent, Path::new("/b.md"));
        assert_eq!(recent, vec![PathBuf::from("/b.md"), PathBuf::from("/a.md")]);

        for index in 0..(MAX_RECENT + 5) {
            push_recent(&mut recent, Path::new(&format!("/file-{index}.md")));
        }
        assert_eq!(recent.len(), MAX_RECENT);
        assert_eq!(
            recent[0],
            PathBuf::from(format!("/file-{}.md", MAX_RECENT + 4))
        );
    }

    #[test]
    fn config_ignores_unknown_fields_and_defaults_missing() {
        let raw = r#"{"theme":"dark","recent":["/notes/a.md"],"unknown_field": 1}"#;
        let config: Config = serde_json::from_str(raw).expect("config parses");
        assert_eq!(config.theme.as_deref(), Some("dark"));
        assert_eq!(config.recent, vec![PathBuf::from("/notes/a.md")]);
        assert_eq!(config.sidebar, None);
        assert!(config.theme_is_dark());
        assert!(config.keybindings.is_empty());
    }

    #[test]
    fn custom_theme_overrides_palette_colors() {
        let custom = CustomThemeConfig {
            bg: Some("#102030".into()),
            accent: Some("#abc".into()),
            fg: Some("not-a-color".into()),
            dark: Some(true),
            ..Default::default()
        };
        let palette = custom.resolve(Palette::LIGHT);
        assert_eq!(palette.bg, 0x102030);
        assert_eq!(palette.accent, 0xaabbcc);
        assert_eq!(palette.fg, Palette::LIGHT.fg);
        assert_eq!(palette.border, Palette::LIGHT.border);

        let roundtrip = CustomThemeConfig::from_palette(&Palette::DARK, true);
        assert_eq!(roundtrip.resolve(Palette::LIGHT).bg, Palette::DARK.bg);
        assert_eq!(roundtrip.dark, Some(true));
    }

    #[test]
    fn theme_presets_resolve_and_fall_back() {
        let one_dark = Config {
            theme: Some("one-dark".into()),
            ..Default::default()
        };
        assert!(one_dark.theme_is_dark());
        assert_eq!(one_dark.theme_preset().id, "one-dark");

        let ancient = Config {
            theme: Some("ancient".into()),
            ..Default::default()
        };
        assert!(!ancient.theme_is_dark());
        assert_eq!(ancient.theme_preset().id, "ancient");

        let unknown = Config {
            theme: Some("no-such-theme".into()),
            ..Default::default()
        };
        assert_eq!(unknown.theme_preset().id, "light");

        let unknown_with_custom = Config {
            theme: Some("no-such-theme".into()),
            custom_theme: Some(CustomThemeConfig {
                dark: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(unknown_with_custom.theme_preset().id, "dark");
        assert!(unknown_with_custom.theme_is_dark());
    }

    #[test]
    fn keybindings_and_custom_theme_are_persisted() {
        let mut config = Config::default();
        config
            .keybindings
            .insert("save".into(), "ctrl-shift-s".into());
        config.custom_theme = Some(CustomThemeConfig::default());
        let json = serde_json::to_string(&config).unwrap();
        let parsed: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed.keybindings.get("save").map(String::as_str),
            Some("ctrl-shift-s")
        );
        assert!(parsed.custom_theme.is_some());
    }

    #[test]
    fn preview_width_is_persisted() {
        let config = Config {
            preview_width: Some("wide".into()),
            ..Default::default()
        };
        let json = serde_json::to_string(&config).unwrap();
        let parsed: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.preview_width.as_deref(), Some("wide"));
    }
}
