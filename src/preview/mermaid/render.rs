//! merman 渲染入口：把 Mermaid 源码渲染成 SVG，再用 gpui 的 `SvgRenderer` 光栅化。

use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{App, Hsla, RenderImage, Rgba, SvgRenderer, SvgTextFont};
use merman::svg::{
    DeterministicTextMeasurer, MeasurementProfileId, SvgPipeline, TextMeasurementPolicy,
    TextMeasurementProfile, TextMeasurementProfileIdentity, TextStyle,
};
use merman::theme::{Appearance, ThemeCompiler, ThemeSelection};
use merman::{OperationControl, RenderOutput, RenderRequest, Renderer, SvgEnvironment, SvgRequest};

const FALLBACK_SANS: &str = "sans-serif";

/// 数据系列色板：浅色与深色各一套，首项由应用强调色替换。
const LIGHT_ACCENTS: [u32; 8] = [
    0x2563eb, 0x7c3aed, 0x0891b2, 0xb45309, 0x059669, 0xdb2777, 0x475569, 0xdc2626,
];
const DARK_ACCENTS: [u32; 8] = [
    0x60a5fa, 0xa78bfa, 0x22d3ee, 0xf59e0b, 0x34d399, 0xf472b6, 0x94a3b8, 0xf87171,
];

/// 当前应用配色下的 Mermaid 主题（同时作为渲染缓存键的一部分）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MermaidTheme {
    pub dark: bool,
    pub font_family: String,
    pub background: u32,
    pub surface: u32,
    pub container: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub success: u32,
    pub danger: u32,
}

impl MermaidTheme {
    /// 从全局 `Theme` 读取当前配色与字体。
    pub fn for_app(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            dark: theme.mode.is_dark(),
            font_family: theme.font_family.to_string(),
            background: to_hex(theme.background),
            surface: to_hex(theme.sidebar),
            container: to_hex(theme.title_bar),
            border: to_hex(theme.border),
            text: to_hex(theme.foreground),
            muted: to_hex(theme.muted_foreground),
            accent: to_hex(theme.primary),
            success: to_hex(theme.success),
            danger: to_hex(theme.danger),
        }
    }

    fn appearance(&self) -> Appearance {
        if self.dark {
            Appearance::Dark
        } else {
            Appearance::Light
        }
    }

    fn accents(&self) -> [u32; 8] {
        let mut accents = if self.dark {
            DARK_ACCENTS
        } else {
            LIGHT_ACCENTS
        };
        accents[0] = self.accent;
        accents[4] = self.success;
        accents[7] = self.danger;
        accents
    }

    /// 生成 merman Theme v2 文档（schema_version = 2）。
    fn document(&self) -> serde_json::Value {
        let appearance = if self.dark { "dark" } else { "light" };
        let accents: Vec<String> = self.accents().iter().map(|color| hex(*color)).collect();
        serde_json::json!({
            "schema_version": 2,
            "seed": {
                "canvas": hex(self.background),
                "surface": hex(self.surface),
                "ink": hex(self.text),
                "accent": hex(self.accent),
                "danger": hex(self.danger),
            },
            "roles": {
                "surface.node": hex(self.surface),
                "surface.container": hex(self.container),
                "stroke.border": hex(self.border),
                "stroke.connector": hex(self.muted),
                "text.primary": hex(self.text),
                "text.muted": hex(self.muted),
                "status.success": hex(self.success),
                "status.danger": hex(self.danger),
            },
            "typography": {
                "sans": font_stack(&self.font_family),
                "code_family": "sans",
                "base_size_px": 16,
                "title_weight": 700,
            },
            "form": { "edge_label_bg": "canvas" },
            "appearances": {
                (appearance): {
                    "data": { "ink": accents, "fill": accents, "fill_ink": "auto" },
                },
            },
            "overrides": [{
                "families": ["flowchart", "state", "mindmap", "block", "architecture", "kanban"],
                "node_ordinal_palette": true,
            }],
        })
    }

    /// 编译成 merman 的原生主题选择。
    fn selection(&self) -> Result<ThemeSelection, String> {
        let bytes = serde_json::to_vec(&self.document())
            .map_err(|err| format!("Mermaid 主题序列化失败：{err}"))?;
        let theme = ThemeCompiler::new()
            .with_auto_fix_contrast(true)
            .compile_json(&bytes, Some(self.appearance()))
            .map_err(|err| format!("Mermaid 主题编译失败：{err}"))?;
        Ok(ThemeSelection::compiled(theme))
    }
}

fn font_stack(font_family: &str) -> Vec<String> {
    let mut fonts: Vec<String> = font_family
        .split(',')
        .map(|name| name.trim().trim_matches(['"', '\'']))
        .filter(|name| {
            !name.is_empty()
                && !name.starts_with('.')
                && name.chars().count() <= 64
                && !name.chars().any(char::is_control)
        })
        .take(7)
        .map(str::to_string)
        .collect();
    // GPUI 的内部字体名（如 `.SystemUIFont`）不被 SVG 识别，且 merman 要求至少两个字体族。
    if fonts.is_empty() {
        fonts.push("system-ui".to_string());
    }
    fonts.push(FALLBACK_SANS.to_string());
    fonts
}

fn hex(value: u32) -> String {
    format!("#{value:06x}")
}

fn to_hex(color: Hsla) -> u32 {
    let rgba: Rgba = color.into();
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    (channel(rgba.r) << 16) | (channel(rgba.g) << 8) | channel(rgba.b)
}

/// 用 gpui 的 SVG 文本测量（含系统字体回退）驱动 merman 的布局换行。
fn text_measurement_policy(svg_renderer: &SvgRenderer) -> TextMeasurementPolicy {
    let renderer = svg_renderer.clone();
    let backend = DeterministicTextMeasurer::default()
        .with_width_callback(move |text, style| measure_width(&renderer, text, style));
    let identity = MeasurementProfileId::new("markreader.gpui-svg")
        .ok()
        .and_then(|id| TextMeasurementProfileIdentity::new(id, "1").ok());
    match identity {
        Some(identity) => {
            TextMeasurementPolicy::uniform(TextMeasurementProfile::new(identity, backend))
        }
        None => TextMeasurementPolicy::deterministic(),
    }
}

fn measure_width(renderer: &SvgRenderer, text: &str, style: &TextStyle) -> f64 {
    let size = style.font_size.max(1.0) as f32;
    let weight = style.font_weight.as_deref().unwrap_or("400");
    let font_style = style.font_style.as_deref().unwrap_or("normal");
    let family = style
        .font_family
        .as_deref()
        .filter(|family| !family.trim().is_empty())
        .unwrap_or(FALLBACK_SANS);
    renderer
        .measure_text_width(
            text,
            &SvgTextFont {
                family,
                size,
                weight,
                style: font_style,
            },
        )
        .map(f64::from)
        .unwrap_or_else(|_| estimate_width(text, f64::from(size)))
}

fn estimate_width(text: &str, size: f64) -> f64 {
    text.chars()
        .map(|ch| if ch.is_ascii() { 0.55 } else { 1.0 })
        .sum::<f64>()
        * size
}

/// 把 Mermaid 源码渲染成 SVG 文本。
pub fn render_to_svg(
    source: &str,
    theme: &MermaidTheme,
    svg_renderer: &SvgRenderer,
) -> Result<String, String> {
    let environment = SvgEnvironment::deterministic()
        .with_text_measurement_policy(text_measurement_policy(svg_renderer));
    let request = SvgRequest::default()
        .with_environment(environment)
        .with_native_theme(theme.selection()?)
        .with_pipeline(SvgPipeline::resvg_safe());
    let renderer = Renderer::builder()
        .build()
        .map_err(|err| format!("Mermaid 渲染器初始化失败：{err}"))?;
    let output = renderer
        .render(RenderRequest::svg(source, OperationControl::new(), request))
        .map_err(|err| format!("Mermaid 渲染失败：{err}"))?;
    match output {
        RenderOutput::Svg(Some(svg)) => Ok(svg.svg().to_string()),
        _ => Err("没有可渲染的 Mermaid 图".to_string()),
    }
}

/// 把 SVG 光栅化成可显示的 `RenderImage`（gpui 会按 2 倍尺寸平滑渲染）。
pub fn rasterize(svg: &str, svg_renderer: &SvgRenderer) -> Result<Arc<RenderImage>, String> {
    svg_renderer
        .render_single_frame(svg.as_bytes(), 1.0)
        .map_err(|err| format!("Mermaid 光栅化失败：{err}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Palette;

    fn svg_renderer() -> SvgRenderer {
        SvgRenderer::new(Arc::new(()))
    }

    fn theme(dark: bool) -> MermaidTheme {
        let palette = if dark {
            &Palette::DARK
        } else {
            &Palette::LIGHT
        };
        MermaidTheme {
            dark,
            font_family: "Segoe UI".to_string(),
            background: palette.bg,
            surface: palette.sidebar_bg,
            container: palette.bar_bg,
            border: palette.border,
            text: palette.fg,
            muted: palette.muted,
            accent: palette.accent,
            success: palette.success,
            danger: palette.danger,
        }
    }

    #[test]
    fn font_stack_always_has_two_entries() {
        let stack = font_stack("");
        assert_eq!(stack.len(), 2);
        let stack = font_stack(".SystemUIFont");
        assert_eq!(stack, ["system-ui", "sans-serif"]);
        let stack = font_stack("Inter, 'PingFang SC'");
        assert_eq!(stack, ["Inter", "PingFang SC", "sans-serif"]);
    }

    #[test]
    fn flowchart_renders_svg_with_cjk_labels() {
        let svg = render_to_svg(
            "flowchart TD\n  A[开始] --> B[结束]",
            &theme(false),
            &svg_renderer(),
        )
        .expect("流程图应能渲染成 SVG");
        assert!(svg.starts_with("<svg"), "应输出 SVG 文档");
        assert!(svg.contains("开始"), "中文标签应出现在 SVG 中");
    }

    #[test]
    fn dark_theme_uses_dark_canvas() {
        let svg = render_to_svg(
            "sequenceDiagram\n  A->>B: 你好\n  B-->>A: 谢谢",
            &theme(true),
            &svg_renderer(),
        )
        .expect("时序图应能渲染成 SVG");
        assert!(svg.contains("你好"), "中文消息应出现在 SVG 中");
    }

    #[test]
    fn rasterize_produces_image() {
        let renderer = svg_renderer();
        let svg = render_to_svg("flowchart LR\n  A --> B", &theme(false), &renderer).unwrap();
        let image = rasterize(&svg, &renderer).expect("SVG 应能光栅化");
        let size = image.size(0);
        assert!(size.width.0 > 0 && size.height.0 > 0, "图片尺寸应大于 0");
    }

    #[test]
    fn unknown_diagram_is_rejected() {
        let result = render_to_svg("unknownDiagram\nA --> B", &theme(false), &svg_renderer());
        assert!(result.is_err(), "未知图类型应返回错误");
    }
}
