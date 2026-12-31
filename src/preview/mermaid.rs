//! Mermaid 插件：解析 ` ```mermaid ` 代码块并用原生 GPUI 元素绘制。
//!
//! 支持 `flowchart` / `graph`（TD / TB / LR / RL / BT）的节点、链式连线与
//! 连线标签；其他图类型（如 sequenceDiagram）降级为带标记的代码块展示。

use std::collections::HashMap;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Hsla, IntoElement, SharedString, Window, div, px};

/// 节点来自源文本的哪个 Mermaid 代码块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MermaidData {
    pub source: String,
    pub diagram: Diagram,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Direction {
    Vertical,
    Horizontal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowNode {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowEdge {
    pub from: usize,
    pub to: usize,
    pub label: Option<String>,
    pub dashed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flowchart {
    pub direction: Direction,
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
    pub layers: Vec<Vec<usize>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Diagram {
    Flowchart(Flowchart),
    Unsupported,
}

pub struct MermaidPlugin;

impl MarkdownPlugin for MermaidPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "mermaid"
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        _cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Code(code) = node else {
            return None;
        };
        if !code
            .lang
            .as_deref()
            .is_some_and(|lang| lang.eq_ignore_ascii_case("mermaid"))
        {
            return None;
        }
        let source = code.value.clone();
        let diagram = parse_mermaid(&source);
        Some(
            MarkdownNode::new(
                "mermaid",
                MermaidData {
                    source: source.clone(),
                    diagram,
                },
            )
            .text(source)
            .markdown(format!("```mermaid\n{}\n```", code.value)),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let data = node.data::<MermaidData>().expect("mermaid node data");
        match &data.diagram {
            Diagram::Flowchart(flow) => render_flowchart(flow, cx),
            Diagram::Unsupported => render_fallback(&data.source, cx),
        }
    }
}

// ---------------------------------------------------------------------------
// 解析
// ---------------------------------------------------------------------------

struct Builder {
    nodes: Vec<FlowNode>,
    index: HashMap<String, usize>,
    edges: Vec<FlowEdge>,
}

impl Builder {
    fn new() -> Self {
        Self {
            nodes: Vec::new(),
            index: HashMap::new(),
            edges: Vec::new(),
        }
    }

    fn node(&mut self, id: &str, label: Option<String>) -> usize {
        if let Some(&ix) = self.index.get(id) {
            if let Some(label) = label
                && !label.is_empty()
            {
                self.nodes[ix].label = label;
            }
            return ix;
        }
        let ix = self.nodes.len();
        let label = label
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| id.to_string());
        self.nodes.push(FlowNode {
            id: id.to_string(),
            label,
        });
        self.index.insert(id.to_string(), ix);
        ix
    }
}

struct Arrow {
    label: Option<String>,
    dashed: bool,
}

fn clean_label(raw: &str) -> String {
    let trimmed = raw.trim();
    let unquoted = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| {
            trimmed
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
        })
        .unwrap_or(trimmed);
    unquoted
        .replace("<br/>", " ")
        .replace("<br>", " ")
        .replace("<br />", " ")
        .trim()
        .to_string()
}

/// 解析语句开头的节点引用：`A`、`A[文本]`、`A(文本)`、`A{文本}`、`A((文本))`。
fn parse_node_ref(input: &str) -> Option<((String, Option<String>), &str)> {
    let s = input.trim_start();
    let bytes = s.as_bytes();
    let mut end = 0;
    while end < bytes.len()
        && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_' || bytes[end] == b'.')
    {
        end += 1;
    }
    if end == 0 {
        return None;
    }
    let id = s[..end].to_string();
    let rest = &s[end..];
    match rest.chars().next() {
        Some('[') => {
            // 忽略 `[[...]]` 的双括号外壳
            let body_start = if rest.starts_with("[[") { 2 } else { 1 };
            let close = rest[body_start..].find(']')?;
            let label = clean_label(&rest[body_start..body_start + close]);
            let mut after = body_start + close + 1;
            if rest.starts_with("[[") && rest[after..].starts_with(']') {
                after += 1;
            }
            return Some(((id, Some(label)), &rest[after..]));
        }
        Some('(') => {
            if rest.starts_with("((") && rest.contains("))") {
                let close = rest[2..].find("))")?;
                let label = clean_label(&rest[2..2 + close]);
                return Some(((id, Some(label)), &rest[2 + close + 2..]));
            }
            let close = rest[1..].find(')')?;
            let label = clean_label(&rest[1..1 + close]);
            return Some(((id, Some(label)), &rest[1 + close + 1..]));
        }
        Some('{') => {
            let close = rest[1..].find('}')?;
            let label = clean_label(&rest[1..1 + close]);
            return Some(((id, Some(label)), &rest[1 + close + 1..]));
        }
        _ => {}
    }
    Some(((id, None), rest))
}

fn parse_arrow(input: &str) -> Option<(Arrow, &str)> {
    let s = input.trim_start();
    // `-- 文本 -->` 形式：中间文字折行作为连线标签
    if let Some(rest) = s.strip_prefix("--")
        && !rest.starts_with('>')
        && !rest.starts_with('-')
    {
        let mut found = None;
        for delim in ["-->", "---", "==>"] {
            if let Some(pos) = rest.find(delim) {
                let label = clean_label(&rest[..pos]);
                found = Some((
                    Arrow {
                        label: (!label.is_empty()).then_some(label),
                        dashed: false,
                    },
                    &rest[pos + delim.len()..],
                ));
                break;
            }
        }
        return found;
    }

    let (token_len, dashed) = if s.starts_with("-.->") {
        (4, true)
    } else if s.starts_with("-.-") || s.starts_with("~~~") {
        (3, true)
    } else if s.starts_with("-->")
        || s.starts_with("==>")
        || s.starts_with("---")
        || s.starts_with("===")
    {
        (3, false)
    } else if s.starts_with("->") {
        (2, false)
    } else if s.starts_with("-.") {
        (2, true)
    } else if s.starts_with("--") {
        (2, false)
    } else {
        return None;
    };
    let rest = s[token_len..].trim_start();
    let (label, rest) = if let Some(after) = rest.strip_prefix('|') {
        if let Some(close) = after.find('|') {
            let label = clean_label(&after[..close]);
            (
                (!label.is_empty()).then_some(label),
                after[close + 1..].trim_start(),
            )
        } else {
            (None, rest)
        }
    } else {
        (None, rest)
    };
    Some((Arrow { label, dashed }, rest))
}

fn parse_statement(rest: &str, builder: &mut Builder) {
    let Some(((id, label), mut rest)) = parse_node_ref(rest) else {
        return;
    };
    let mut current = builder.node(&id, label);
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let Some((arrow, after_edge)) = parse_arrow(rest) else {
            break;
        };
        let after_edge = after_edge.trim_start();
        let Some(((next_id, next_label), after_node)) = parse_node_ref(after_edge) else {
            break;
        };
        let next = builder.node(&next_id, next_label);
        builder.edges.push(FlowEdge {
            from: current,
            to: next,
            label: arrow.label,
            dashed: arrow.dashed,
        });
        current = next;
        rest = after_node;
    }
}

fn compute_layers(nodes: usize, edges: &[FlowEdge]) -> Vec<Vec<usize>> {
    if nodes == 0 {
        return Vec::new();
    }
    let mut layer = vec![0usize; nodes];
    for _ in 0..nodes {
        let mut changed = false;
        for edge in edges {
            let target = layer[edge.from] + 1;
            if target < nodes && layer[edge.to] < target {
                layer[edge.to] = target;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let max_layer = layer.iter().copied().max().unwrap_or(0);
    let mut layers = vec![Vec::new(); max_layer + 1];
    for (node, &l) in layer.iter().enumerate() {
        layers[l].push(node);
    }
    layers.retain(|l| !l.is_empty());
    layers
}

/// 解析 Mermaid 源码；非 flowchart 或解析不到任何节点时返回 Unsupported。
pub fn parse_mermaid(source: &str) -> Diagram {
    let mut direction = Direction::Vertical;
    let mut builder = Builder::new();
    let mut saw_header = false;

    let first_line = source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"));
    let Some(first_line) = first_line else {
        return Diagram::Unsupported;
    };
    let first_lower = first_line.to_ascii_lowercase();
    if !first_lower.starts_with("flowchart") && !first_lower.starts_with("graph") {
        return Diagram::Unsupported;
    }

    for raw_line in source.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header && (lower.starts_with("flowchart") || lower.starts_with("graph")) {
            saw_header = true;
            let mut parts = line.splitn(2, ';');
            let header = parts.next().unwrap_or("");
            let dir = header
                .split_whitespace()
                .nth(1)
                .unwrap_or("TD")
                .to_ascii_uppercase();
            if dir == "LR" || dir == "RL" {
                direction = Direction::Horizontal;
            }
            if let Some(rest) = parts.next() {
                for statement in rest.split(';') {
                    let statement = statement.trim();
                    if !statement.is_empty() {
                        parse_statement(statement, &mut builder);
                    }
                }
            }
            continue;
        }
        if lower.starts_with("subgraph")
            || lower == "end"
            || lower.starts_with("direction ")
            || lower.starts_with("style ")
            || lower.starts_with("classdef ")
            || lower.starts_with("class ")
            || lower.starts_with("linkstyle ")
            || lower.starts_with("click ")
            || lower.starts_with("acc")
        {
            continue;
        }
        for statement in line.split(';') {
            let statement = statement.trim();
            if !statement.is_empty() {
                parse_statement(statement, &mut builder);
            }
        }
    }

    if builder.nodes.is_empty() {
        return Diagram::Unsupported;
    }
    let layers = compute_layers(builder.nodes.len(), &builder.edges);
    Diagram::Flowchart(Flowchart {
        direction,
        nodes: builder.nodes,
        edges: builder.edges,
        layers,
    })
}

// ---------------------------------------------------------------------------
// 布局与绘制
// ---------------------------------------------------------------------------

const PAD: f32 = 16.0;
const GAP_X: f32 = 40.0;
const GAP_Y: f32 = 44.0;
const NODE_H: f32 = 36.0;
const MIN_NODE_W: f32 = 72.0;
const MAX_NODE_W: f32 = 240.0;

struct NodeBox {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: String,
}

impl Clone for NodeBox {
    fn clone(&self) -> Self {
        Self {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
            label: self.label.clone(),
        }
    }
}

struct EdgeLine {
    from: (f32, f32),
    to: (f32, f32),
    label: Option<(f32, f32, String)>,
    dashed: bool,
}

struct FlowLayout {
    width: f32,
    height: f32,
    nodes: Vec<NodeBox>,
    edges: Vec<EdgeLine>,
}

fn is_wide(ch: char) -> bool {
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

fn node_width(label: &str) -> f32 {
    let units: usize = label.chars().map(|c| if is_wide(c) { 2 } else { 1 }).sum();
    ((units as f32) * 8.0 + 28.0).clamp(MIN_NODE_W, MAX_NODE_W)
}

#[allow(clippy::too_many_lines)]
fn layout_flowchart(flow: &Flowchart) -> FlowLayout {
    let sizes: Vec<(f32, f32)> = flow
        .nodes
        .iter()
        .map(|node| (node_width(&node.label), NODE_H))
        .collect();
    let mut boxes = vec![
        NodeBox {
            x: 0.0,
            y: 0.0,
            w: MIN_NODE_W,
            h: NODE_H,
            label: String::new(),
        };
        flow.nodes.len()
    ];

    let width: f32;
    let height: f32;

    match flow.direction {
        Direction::Vertical => {
            let row_widths: Vec<f32> = flow
                .layers
                .iter()
                .map(|layer| {
                    let sum: f32 = layer.iter().map(|&ix| sizes[ix].0).sum();
                    sum + GAP_X * (layer.len().saturating_sub(1) as f32)
                })
                .collect();
            let max_row = row_widths.iter().copied().fold(0.0f32, f32::max).max(160.0);
            width = max_row + PAD * 2.0;
            let layer_count = flow.layers.len();
            height = PAD * 2.0 + layer_count as f32 * (NODE_H + GAP_Y)
                - if layer_count > 0 { GAP_Y } else { 0.0 };
            for (layer_ix, layer) in flow.layers.iter().enumerate() {
                let y = PAD + layer_ix as f32 * (NODE_H + GAP_Y);
                let mut x = PAD + (max_row - row_widths[layer_ix]) / 2.0;
                for &ix in layer {
                    let (w, h) = sizes[ix];
                    boxes[ix].x = x;
                    boxes[ix].y = y;
                    boxes[ix].w = w;
                    boxes[ix].h = h;
                    boxes[ix].label = flow.nodes[ix].label.clone();
                    x += w + GAP_X;
                }
            }
        }
        Direction::Horizontal => {
            let col_widths: Vec<f32> = flow
                .layers
                .iter()
                .map(|layer| layer.iter().map(|&ix| sizes[ix].0).fold(0.0f32, f32::max))
                .collect();
            let col_heights: Vec<f32> = flow
                .layers
                .iter()
                .map(|layer| {
                    layer.len() as f32 * NODE_H + GAP_Y * (layer.len().saturating_sub(1) as f32)
                })
                .collect();
            let max_col_h = col_heights
                .iter()
                .copied()
                .fold(0.0f32, f32::max)
                .max(NODE_H);
            let layer_count = flow.layers.len();
            let total_cols: f32 = col_widths.iter().sum::<f32>()
                + if layer_count > 0 {
                    GAP_X * (layer_count - 1) as f32
                } else {
                    0.0
                };
            width = PAD * 2.0 + total_cols.max(160.0);
            height = PAD * 2.0 + max_col_h;
            let mut x = PAD;
            for (layer_ix, layer) in flow.layers.iter().enumerate() {
                let mut y = PAD + (max_col_h - col_heights[layer_ix]) / 2.0;
                for &ix in layer {
                    let (w, h) = sizes[ix];
                    boxes[ix].x = x + (col_widths[layer_ix] - w) / 2.0;
                    boxes[ix].y = y;
                    boxes[ix].w = w;
                    boxes[ix].h = h;
                    boxes[ix].label = flow.nodes[ix].label.clone();
                    y += h + GAP_Y;
                }
                x += col_widths[layer_ix] + GAP_X;
            }
        }
    }

    let vertical = flow.direction == Direction::Vertical;
    let edges = flow
        .edges
        .iter()
        .map(|edge| {
            let (from, to) = edge_anchors(&boxes[edge.from], &boxes[edge.to], vertical);
            let label = edge.label.as_ref().map(|text| {
                (
                    (from.0 + to.0) / 2.0,
                    (from.1 + to.1) / 2.0 - 10.0,
                    text.clone(),
                )
            });
            EdgeLine {
                from,
                to,
                label,
                dashed: edge.dashed,
            }
        })
        .collect();

    FlowLayout {
        width,
        height,
        nodes: boxes,
        edges,
    }
}

/// 选择两个节点边框上的连线锚点（从源节点指向目标节点）。
fn edge_anchors(a: &NodeBox, b: &NodeBox, prefer_vertical: bool) -> ((f32, f32), (f32, f32)) {
    let ac = (a.x + a.w / 2.0, a.y + a.h / 2.0);
    let bc = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    let dx = bc.0 - ac.0;
    let dy = bc.1 - ac.1;
    let use_vertical = if prefer_vertical {
        dy.abs() >= dx.abs()
    } else {
        dy.abs() > dx.abs()
    };
    if use_vertical {
        if dy >= 0.0 {
            ((ac.0, a.y + a.h), (bc.0, b.y))
        } else {
            ((ac.0, a.y), (bc.0, b.y + b.h))
        }
    } else if dx >= 0.0 {
        ((a.x + a.w, ac.1), (b.x, bc.1))
    } else {
        ((a.x, ac.1), (b.x + b.w, bc.1))
    }
}

#[allow(clippy::too_many_lines)]
fn paint_edges(edges: &[EdgeLine], line_color: Hsla, mut diagram: Div) -> Div {
    for edge in edges {
        let dx = edge.to.0 - edge.from.0;
        let dy = edge.to.1 - edge.from.1;
        let diagonal = dx.abs() >= 0.5 && dy.abs() >= 0.5;
        if diagonal {
            let len = (dx * dx + dy * dy).sqrt();
            let steps = (len / 3.0).ceil().max(1.0) as usize;
            for step in 0..=steps {
                let t = step as f32 / steps as f32;
                let x = edge.from.0 + dx * t;
                let y = edge.from.1 + dy * t;
                diagram = diagram.child(
                    div()
                        .absolute()
                        .left(px(x - 1.0))
                        .top(px(y - 1.0))
                        .w(px(2.0))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(line_color),
                );
            }
        } else if dx.abs() < 0.5 {
            let start = edge.from.1.min(edge.to.1);
            let end = edge.from.1.max(edge.to.1);
            if edge.dashed {
                let mut t = start;
                while t < end {
                    let height = (end - t).min(6.0);
                    diagram = diagram.child(
                        div()
                            .absolute()
                            .left(px(edge.from.0 - 0.75))
                            .top(px(t))
                            .w(px(1.5))
                            .h(px(height))
                            .bg(line_color),
                    );
                    t += 10.0;
                }
            } else {
                diagram = diagram.child(
                    div()
                        .absolute()
                        .left(px(edge.from.0 - 0.75))
                        .top(px(start))
                        .w(px(1.5))
                        .h(px((end - start).max(1.0)))
                        .bg(line_color),
                );
            }
        } else {
            let start = edge.from.0.min(edge.to.0);
            let end = edge.from.0.max(edge.to.0);
            if edge.dashed {
                let mut t = start;
                while t < end {
                    let width = (end - t).min(6.0);
                    diagram = diagram.child(
                        div()
                            .absolute()
                            .left(px(t))
                            .top(px(edge.from.1 - 0.75))
                            .w(px(width))
                            .h(px(1.5))
                            .bg(line_color),
                    );
                    t += 10.0;
                }
            } else {
                diagram = diagram.child(
                    div()
                        .absolute()
                        .left(px(start))
                        .top(px(edge.from.1 - 0.75))
                        .w(px((end - start).max(1.0)))
                        .h(px(1.5))
                        .bg(line_color),
                );
            }
        }

        let (glyph, ax, ay) = if dx.abs() < 0.5 {
            if dy >= 0.0 {
                ("▼", edge.to.0 - 5.0, edge.to.1 - 9.0)
            } else {
                ("▲", edge.to.0 - 5.0, edge.to.1 - 2.0)
            }
        } else if dy.abs() < 0.5 {
            if dx >= 0.0 {
                ("▶", edge.to.0 - 8.0, edge.to.1 - 6.0)
            } else {
                ("◀", edge.to.0 - 1.0, edge.to.1 - 6.0)
            }
        } else {
            match (dx > 0.0, dy > 0.0) {
                (true, true) => ("↘", edge.to.0 - 6.0, edge.to.1 - 10.0),
                (false, true) => ("↙", edge.to.0 - 3.0, edge.to.1 - 10.0),
                (true, false) => ("↗", edge.to.0 - 6.0, edge.to.1 - 2.0),
                (false, false) => ("↖", edge.to.0 - 3.0, edge.to.1 - 2.0),
            }
        };
        diagram = diagram.child(
            div()
                .absolute()
                .left(px(ax))
                .top(px(ay))
                .text_size(px(10.))
                .text_color(line_color)
                .child(glyph),
        );
    }
    diagram
}

fn render_flowchart(flow: &Flowchart, cx: &mut App) -> Div {
    let FlowLayout {
        width,
        height,
        nodes,
        edges,
    } = layout_flowchart(flow);
    let edge_labels: Vec<(f32, f32, SharedString)> = edges
        .iter()
        .filter_map(|edge| {
            edge.label
                .as_ref()
                .map(|(x, y, text)| (*x, *y, SharedString::from(text.clone())))
        })
        .collect();
    let theme = cx.theme();
    let fg = theme.colors.foreground;
    let border = theme.colors.border;
    let container_bg = theme.colors.muted;
    let node_bg = theme.colors.background;
    let muted_fg = theme.colors.muted_foreground;
    let font = theme.font_family.clone();

    let mut diagram = div()
        .relative()
        .w(px(width))
        .h(px(height))
        .rounded_md()
        .bg(container_bg)
        .border_1()
        .border_color(border);

    diagram = paint_edges(&edges, muted_fg, diagram);

    for node in nodes {
        diagram = diagram.child(
            div()
                .absolute()
                .left(px(node.x))
                .top(px(node.y))
                .w(px(node.w))
                .h(px(node.h))
                .flex()
                .items_center()
                .justify_center()
                .px_2()
                .rounded_md()
                .bg(node_bg)
                .border_1()
                .border_color(border)
                .font_family(font.clone())
                .text_color(fg)
                .text_sm()
                .child(SharedString::from(node.label)),
        );
    }

    for (x, y, label) in edge_labels {
        diagram = diagram.child(
            div()
                .absolute()
                .left(px(x - 14.0))
                .top(px(y))
                .px_1()
                .rounded_sm()
                .bg(container_bg)
                .text_xs()
                .text_color(muted_fg)
                .child(label),
        );
    }

    div().w_full().flex().justify_center().py_2().child(diagram)
}

fn render_fallback(source: &str, cx: &mut App) -> Div {
    let theme = cx.theme();
    let bg = theme.colors.muted;
    let border = theme.colors.border;
    let fg = theme.colors.foreground;
    let muted = theme.colors.muted_foreground;
    let mono = theme.mono_font_family.clone();
    div().w_full().py_2().child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded_md()
            .bg(bg)
            .border_1()
            .border_color(border)
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Mermaid（暂不支持该图类型，显示源码）"),
            )
            .child(
                div()
                    .font_family(mono)
                    .text_sm()
                    .text_color(fg)
                    .child(SharedString::from(source.trim().to_string())),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flowchart_nodes_edges_and_labels() {
        let source = "flowchart TD\n    A[开始] --> B{判断}\n    B -->|是| C(结束)\n    B -.-> D[取消]\n    style A fill:#fff\n";
        let Diagram::Flowchart(flow) = parse_mermaid(source) else {
            panic!("should parse as flowchart");
        };
        assert_eq!(flow.direction, Direction::Vertical);
        let labels: Vec<&str> = flow.nodes.iter().map(|n| n.label.as_str()).collect();
        assert_eq!(labels, vec!["开始", "判断", "结束", "取消"]);
        assert_eq!(flow.edges.len(), 3);
        assert_eq!(flow.edges[1].label.as_deref(), Some("是"));
        assert!(flow.edges[2].dashed);
        assert_eq!(flow.layers, vec![vec![0], vec![1], vec![2, 3]]);
    }

    #[test]
    fn parses_chains_and_horizontal_direction() {
        let flow = match parse_mermaid("graph LR; A --> B --> C") {
            Diagram::Flowchart(flow) => flow,
            _ => panic!("should parse"),
        };
        assert_eq!(flow.direction, Direction::Horizontal);
        assert_eq!(flow.nodes.len(), 3);
        assert_eq!(flow.edges.len(), 2);
        assert_eq!((flow.edges[0].from, flow.edges[0].to), (0, 1));
        assert_eq!((flow.edges[1].from, flow.edges[1].to), (1, 2));
    }

    #[test]
    fn unknown_diagrams_fall_back() {
        assert_eq!(
            parse_mermaid("sequenceDiagram\nA->>B: hi"),
            Diagram::Unsupported
        );
        assert_eq!(parse_mermaid(""), Diagram::Unsupported);
    }

    #[test]
    fn layouts_nodes_without_overlap() {
        let Diagram::Flowchart(flow) = parse_mermaid("flowchart TD\nA --> B\nA --> C") else {
            panic!("should parse");
        };
        let layout = layout_flowchart(&flow);
        assert!(layout.width > 0.0 && layout.height > 0.0);
        let b = &layout.nodes[1];
        let c = &layout.nodes[2];
        assert!(c.x >= b.x + b.w, "同一层节点不应重叠");
        assert!(layout.edges.len() == 2);
    }
}
