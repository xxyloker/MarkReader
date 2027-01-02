//! Mermaid 绘制公用件：主题配色、文字宽度估算与通用小部件。
//!
//! 配色遵循 Mermaid v11 官方 `default` / `dark` 主题（即 Typora、GitHub、
//! Obsidian 实际渲染的经典配色）：主节点淡紫底 `#ECECFF` + 紫色边框 `#9370DB`，
//! 次级 / 注释淡黄 `#FFFFDE` / `#FFF5AD` + 橄榄边框 `#AAAA33`，文字与连线 `#333`，
//! 甘特任务蓝紫 `#8A90DD`，以及官方 cScale / pie / journey / git / xy 色板。

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, FontWeight, Hsla, SharedString, div, rgb, rgba};

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

/// 当前主题下的配色与字体，供各图类型绘制复用。
pub struct Skin {
    pub dark: bool,
    pub fg: Hsla,
    pub muted_fg: Hsla,
    /// 节点 / 图形边框（Mermaid `primaryBorderColor`）
    pub border: Hsla,
    /// 外框与网格的细边（跟随应用主题）
    pub frame_border: Hsla,
    /// 图背景（跟随应用背景色）
    pub panel: Hsla,
    /// 主节点填充（Mermaid `primaryColor`）
    pub card: Hsla,
    pub secondary_bg: Hsla,
    pub secondary_border: Hsla,
    pub note_bg: Hsla,
    pub note_border: Hsla,
    pub edge_label_bg: Hsla,
    pub actor_border: Hsla,
    pub track: Hsla,
    pub task_bg: Hsla,
    pub task_border: Hsla,
    pub task_active: Hsla,
    pub task_done: Hsla,
    pub task_done_border: Hsla,
    pub task_crit_border: Hsla,
    pub danger: Hsla,
    pub quadrant: [Hsla; 4],
    /// Mermaid `cScale` 分类色板
    pub scale: [Hsla; 12],
    /// Mermaid `pie1..12`
    pub pie: [Hsla; 12],
    /// Mermaid `git0..7`
    pub git: [Hsla; 8],
    /// Mermaid `fillType0..7`（journey）
    pub journey: [Hsla; 8],
    /// Mermaid `xyChart.plotColorPalette`
    pub xy: [Hsla; 8],
    pub mono: SharedString,
    pub font: SharedString,
}

impl Skin {
    pub fn new(cx: &App) -> Self {
        let theme = cx.theme();
        let dark = theme.mode.is_dark();
        let app_border = theme.colors.border;
        let app_bg = theme.colors.background;
        let mono = theme.mono_font_family.clone();
        let font = theme.font_family.clone();

        if dark {
            // theme-dark.js
            let fg = hex(0xCCCCCC);
            Self {
                dark,
                fg,
                muted_fg: fg,
                border: hex(0xCCCCCC),
                frame_border: app_border,
                panel: app_bg,
                card: hex(0x1F2020),
                secondary_bg: hex(0x474949),
                secondary_border: hex(0x666666),
                note_bg: hex(0x474949),
                note_border: hex(0x666666),
                edge_label_bg: hex(0x4A4A4A),
                actor_border: hex(0xCCCCCC),
                track: hex(0x333333),
                task_bg: hex(0x5A5C5C),
                task_border: hex(0xCCCCCC),
                task_active: hex(0x81B1DB),
                task_done: hex(0xCCCCCC),
                task_done_border: hex(0x888888),
                task_crit_border: hex(0xE83737),
                danger: hex(0xE83737),
                quadrant: [hex(0x1F2020), hex(0x242525), hex(0x292A2A), hex(0x2E2F2F)],
                scale: [
                    hex(0x3B3F5C),
                    hex(0x6E1234),
                    hex(0x6A8993),
                    hex(0x7A4A2E),
                    hex(0x9E2020),
                    hex(0x5A1C72),
                    hex(0xC17A16),
                    hex(0x2A7A1A),
                    hex(0x2E3150),
                    hex(0x1E4A9E),
                    hex(0x1A80C8),
                    hex(0x2A2488),
                ],
                pie: [
                    hex(0x3B3F5C),
                    hex(0x6E1234),
                    hex(0x6A8993),
                    hex(0x7A4A2E),
                    hex(0x9E2020),
                    hex(0x5A1C72),
                    hex(0xC17A16),
                    hex(0x2A7A1A),
                    hex(0x2E3150),
                    hex(0x1E4A9E),
                    hex(0x1A80C8),
                    hex(0x2A2488),
                ],
                git: [
                    hex(0x797D7D),
                    hex(0x797D7D),
                    hex(0x797D7D),
                    hex(0x515454),
                    hex(0x515451),
                    hex(0x545451),
                    hex(0x515154),
                    hex(0x545154),
                ],
                journey: [
                    hex(0x1F2020),
                    hex(0x474949),
                    hex(0x2A2C2C),
                    hex(0x3A3D3D),
                    hex(0x333636),
                    hex(0x404343),
                    hex(0x252727),
                    hex(0x4E5151),
                ],
                xy: [
                    hex(0x81B1DB),
                    hex(0x2ECC71),
                    hex(0xE74C3C),
                    hex(0xF1C40F),
                    hex(0xBDC3C7),
                    hex(0xFFFFFF),
                    hex(0x34495E),
                    hex(0x9B59B6),
                ],
                mono,
                font,
            }
        } else {
            // theme-default.js（Mermaid v11 classic）
            let fg = hex(0x333333);
            Self {
                dark,
                fg,
                muted_fg: fg,
                border: hex(0x9370DB),
                frame_border: app_border,
                panel: app_bg,
                card: hex(0xECECFF),
                secondary_bg: hex(0xFFFFDE),
                secondary_border: hex(0xAAAA33),
                note_bg: hex(0xFFF5AD),
                note_border: hex(0xAAAA33),
                edge_label_bg: rgba(0xE8E8E8CC).into(),
                actor_border: hex(0xB39DDB),
                track: hex(0xF4F4F4),
                task_bg: hex(0x8A90DD),
                task_border: hex(0x534FBC),
                task_active: hex(0xBFC7FF),
                task_done: hex(0xD3D3D3),
                task_done_border: hex(0x808080),
                task_crit_border: hex(0xFF8888),
                danger: hex(0xFF0000),
                quadrant: [hex(0xECECFF), hex(0xF1F1FF), hex(0xF6F6FF), hex(0xFBFBFF)],
                scale: [
                    hex(0xB9B9FF),
                    hex(0xFFFFAB),
                    hex(0xE9FFB9),
                    hex(0xDEB9FF),
                    hex(0xFFB9FF),
                    hex(0xFFB9DE),
                    hex(0xFFB9B9),
                    hex(0xFFDEB9),
                    hex(0xDEFFB9),
                    hex(0xB9FFDE),
                    hex(0xB9FFFF),
                    hex(0xB9DEFF),
                ],
                pie: [
                    hex(0xECECFF),
                    hex(0xFFFFDE),
                    hex(0xB9FF20),
                    hex(0xB9B9FF),
                    hex(0xFFFF45),
                    hex(0xD9FF86),
                    hex(0xFF86FF),
                    hex(0x20FFFF),
                    hex(0xFF2020),
                    hex(0xFF20FF),
                    hex(0x20FF90),
                    hex(0xFF5353),
                ],
                git: [
                    hex(0x6D6DFF),
                    hex(0xFFFF5E),
                    hex(0xD1FF6D),
                    hex(0x6DBAFF),
                    hex(0x6DFFFF),
                    hex(0x6DFFBA),
                    hex(0xFF6DFF),
                    hex(0xFF6D6D),
                ],
                journey: [
                    hex(0xECECFF),
                    hex(0xFFFFDE),
                    hex(0xFFECFE),
                    hex(0xDEFFE0),
                    hex(0xECFFFE),
                    hex(0xFFDEE0),
                    hex(0xFFEFEC),
                    hex(0xDEFBFF),
                ],
                xy: [
                    hex(0xECECFF),
                    hex(0x8493A6),
                    hex(0xFFC3A0),
                    hex(0xDCDDE1),
                    hex(0xB8E994),
                    hex(0xD1A36F),
                    hex(0xC3CDE6),
                    hex(0xFFB6C1),
                ],
                mono,
                font,
            }
        }
    }

    pub fn color(&self, ix: usize) -> Hsla {
        self.scale[ix % self.scale.len()]
    }

    /// 带文字的色块填充：深色模式压低透明度，保证 `#ccc` 文字可读。
    pub fn fill(&self, ix: usize) -> Hsla {
        let color = self.color(ix);
        if self.dark {
            color.opacity(0.45)
        } else {
            color
        }
    }

    pub fn pie_color(&self, ix: usize) -> Hsla {
        self.pie[ix % self.pie.len()]
    }

    pub fn git_color(&self, ix: usize) -> Hsla {
        self.git[ix % self.git.len()]
    }

    pub fn journey_color(&self, ix: usize) -> Hsla {
        self.journey[ix % self.journey.len()]
    }
}

pub fn is_wide(ch: char) -> bool {
    matches!(
        ch as u32,
        0x1100..=0x115F
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
    )
}

/// 文本宽度（以半角字符为单位）。
pub fn text_units(text: &str) -> usize {
    text.chars().map(|c| if is_wide(c) { 2 } else { 1 }).sum()
}

/// 按宽度估算盒宽：8px/半角字符 + 内边距。
pub fn measure(text: &str, pad: f32, min: f32, max: f32) -> f32 {
    ((text_units(text) as f32) * 8.0 + pad).clamp(min, max)
}

/// 截断超宽文本（按半角字符单位）。
pub fn truncate(text: &str, max_units: usize) -> String {
    if text_units(text) <= max_units {
        return text.to_string();
    }
    let mut out = String::new();
    let mut units = 0;
    for ch in text.chars() {
        let w = if is_wide(ch) { 2 } else { 1 };
        if units + w + 1 > max_units {
            break;
        }
        out.push(ch);
        units += w;
    }
    out.push('…');
    out
}

/// 统一的图容器：居中、圆角面板、可选标题。
pub fn frame(title: Option<&str>, skin: &Skin, body: Div) -> Div {
    let mut panel = div()
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .p_3()
        .rounded_md()
        .bg(skin.panel)
        .border_1()
        .border_color(skin.frame_border);
    if let Some(title) = title.filter(|t| !t.trim().is_empty()) {
        panel = panel.child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(skin.fg)
                .child(title.trim().to_string()),
        );
    }
    div()
        .w_full()
        .flex()
        .justify_center()
        .py_2()
        .child(panel.child(body))
}

/// 小标签（Mermaid 次级配色：淡黄底 + 橄榄边框）。
pub fn chip(text: impl Into<SharedString>, skin: &Skin) -> Div {
    div()
        .px_1p5()
        .py_0p5()
        .rounded_sm()
        .border_1()
        .border_color(skin.secondary_border)
        .bg(skin.secondary_bg)
        .text_xs()
        .text_color(skin.fg)
        .child(text.into())
}

/// 降级提示：不支持的图类型 / 语法无法解析时展示源码。
pub fn fallback_note(source: &str, skin: &Skin) -> Div {
    div().w_full().py_2().child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded_md()
            .bg(skin.panel)
            .border_1()
            .border_color(skin.frame_border)
            .child(
                div()
                    .text_xs()
                    .text_color(skin.muted_fg)
                    .child("Mermaid（暂不支持该图类型，显示源码）"),
            )
            .child(
                div()
                    .font_family(skin.mono.clone())
                    .text_sm()
                    .text_color(skin.fg)
                    .child(SharedString::from(source.trim().to_string())),
            ),
    )
}
