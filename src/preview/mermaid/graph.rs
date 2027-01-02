//! 通用图模型与分层布局：flowchart / graph，以及其他图家族转进来的有向图。

use std::collections::{HashMap, VecDeque};

use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Hsla, SharedString, div, px};

use super::kit::{Skin, measure, truncate};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Direction {
    Vertical,
    Horizontal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowNode {
    pub id: String,
    pub label: String,
    /// 节点内的附加行（类成员、ER 属性、需求条目等）。
    pub details: Vec<String>,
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

#[cfg(test)]
pub fn node(id: impl Into<String>, label: impl Into<String>) -> FlowNode {
    FlowNode {
        id: id.into(),
        label: label.into(),
        details: Vec::new(),
    }
}

/// 用节点与边构造分层图（自动计算层）。
pub fn build_graph(direction: Direction, nodes: Vec<FlowNode>, edges: Vec<FlowEdge>) -> Flowchart {
    let edges: Vec<FlowEdge> = edges
        .into_iter()
        .filter(|edge| edge.from < nodes.len() && edge.to < nodes.len())
        .collect();
    let layers = compute_layers(nodes.len(), &edges);
    Flowchart {
        direction,
        nodes,
        edges,
        layers,
    }
}

/// 便捷构造：`GraphBuilder` 按 id 追加节点与边（其他图解析器共用）。
#[derive(Default)]
pub struct GraphBuilder {
    nodes: Vec<FlowNode>,
    index: HashMap<String, usize>,
    edges: Vec<FlowEdge>,
}

impl GraphBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn node(&mut self, id: &str, label: impl Into<String>) -> usize {
        if let Some(&ix) = self.index.get(id) {
            let label = label.into();
            if !label.is_empty() {
                self.nodes[ix].label = label;
            }
            return ix;
        }
        let ix = self.nodes.len();
        let label = label.into();
        self.nodes.push(FlowNode {
            id: id.to_string(),
            label: if label.is_empty() {
                id.to_string()
            } else {
                label
            },
            details: Vec::new(),
        });
        self.index.insert(id.to_string(), ix);
        ix
    }

    pub fn add_detail(&mut self, id: &str, line: impl Into<String>) {
        let ix = self.node(id, "");
        let line = line.into();
        if !line.trim().is_empty() {
            self.nodes[ix].details.push(line);
        }
    }

    pub fn edge(&mut self, from: usize, to: usize, label: Option<String>, dashed: bool) {
        self.edges.push(FlowEdge {
            from,
            to,
            label,
            dashed,
        });
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn finish(self, direction: Direction) -> Flowchart {
        build_graph(direction, self.nodes, self.edges)
    }
}

// ---------------------------------------------------------------------------
// flowchart / graph 解析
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
            details: Vec::new(),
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

/// 分层：先用 DFS 忽略回边得到 DAG，再按拓扑序取最长路径作为层号。
pub fn compute_layers(nodes: usize, edges: &[FlowEdge]) -> Vec<Vec<usize>> {
    if nodes == 0 {
        return Vec::new();
    }
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); nodes];
    for edge in edges {
        if edge.from < nodes && edge.to < nodes && edge.from != edge.to {
            adj[edge.from].push(edge.to);
        }
    }
    fn visit(v: usize, adj: &[Vec<usize>], state: &mut [u8], dag: &mut [Vec<usize>]) {
        state[v] = 1;
        for &w in &adj[v] {
            match state[w] {
                1 => continue, // 回边（成环）忽略，避免层号往复抬升
                0 => visit(w, adj, state, dag),
                _ => {}
            }
            dag[v].push(w);
        }
        state[v] = 2;
    }
    let mut state = vec![0u8; nodes];
    let mut dag: Vec<Vec<usize>> = vec![Vec::new(); nodes];
    for v in 0..nodes {
        if state[v] == 0 {
            visit(v, &adj, &mut state, &mut dag);
        }
    }
    let mut indegree = vec![0usize; nodes];
    for targets in &dag {
        for &w in targets {
            indegree[w] += 1;
        }
    }
    let mut queue: VecDeque<usize> = (0..nodes).filter(|&v| indegree[v] == 0).collect();
    let mut layer = vec![0usize; nodes];
    while let Some(v) = queue.pop_front() {
        let next = layer[v] + 1;
        for &w in &dag[v] {
            if layer[w] < next {
                layer[w] = next;
            }
            indegree[w] -= 1;
            if indegree[w] == 0 {
                queue.push_back(w);
            }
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

/// 解析 flowchart / graph 源码；非该类型或解析不到节点时返回 `None`。
pub fn parse_flowchart(source: &str) -> Option<Flowchart> {
    let mut direction = Direction::Vertical;
    let mut builder = Builder::new();
    let mut saw_header = false;

    let first_line = source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))?;
    let first_lower = first_line.to_ascii_lowercase();
    if !first_lower.starts_with("flowchart") && !first_lower.starts_with("graph") {
        return None;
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
        return None;
    }
    let layers = compute_layers(builder.nodes.len(), &builder.edges);
    Some(Flowchart {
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
const DETAIL_LINE: f32 = 15.0;
const MIN_NODE_W: f32 = 72.0;
const MAX_NODE_W: f32 = 260.0;

#[derive(Clone)]
struct NodeBox {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: String,
    details: Vec<String>,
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

fn node_size(node: &FlowNode) -> (f32, f32) {
    let label_w = measure(&node.label, 28.0, MIN_NODE_W, MAX_NODE_W);
    let detail_w = node
        .details
        .iter()
        .map(|line| measure(line, 28.0, MIN_NODE_W, MAX_NODE_W))
        .fold(MIN_NODE_W, f32::max);
    let h = NODE_H + node.details.len() as f32 * DETAIL_LINE + 4.0;
    (label_w.max(detail_w).min(MAX_NODE_W), h)
}

#[allow(clippy::too_many_lines)]
fn layout_flowchart(flow: &Flowchart) -> FlowLayout {
    let sizes: Vec<(f32, f32)> = flow.nodes.iter().map(node_size).collect();
    let mut boxes = vec![
        NodeBox {
            x: 0.0,
            y: 0.0,
            w: MIN_NODE_W,
            h: NODE_H,
            label: String::new(),
            details: Vec::new(),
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
            let row_heights: Vec<f32> = flow
                .layers
                .iter()
                .map(|layer| layer.iter().map(|&ix| sizes[ix].1).fold(0.0f32, f32::max))
                .collect();
            let max_row = row_widths.iter().copied().fold(0.0f32, f32::max).max(160.0);
            width = max_row + PAD * 2.0;
            height = PAD * 2.0
                + row_heights.iter().sum::<f32>()
                + GAP_Y * (flow.layers.len().saturating_sub(1) as f32);
            let mut y = PAD;
            for (layer_ix, layer) in flow.layers.iter().enumerate() {
                let mut x = PAD + (max_row - row_widths[layer_ix]) / 2.0;
                for &ix in layer {
                    let (w, h) = sizes[ix];
                    boxes[ix].x = x;
                    boxes[ix].y = y;
                    boxes[ix].w = w;
                    boxes[ix].h = h;
                    boxes[ix].label = truncate(&flow.nodes[ix].label, 28);
                    boxes[ix].details = flow.nodes[ix]
                        .details
                        .iter()
                        .map(|line| truncate(line, 28))
                        .collect();
                    x += w + GAP_X;
                }
                y += row_heights[layer_ix] + GAP_Y;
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
                    let sum: f32 = layer.iter().map(|&ix| sizes[ix].1).sum();
                    sum + GAP_Y * (layer.len().saturating_sub(1) as f32)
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
                    boxes[ix].label = truncate(&flow.nodes[ix].label, 28);
                    boxes[ix].details = flow.nodes[ix]
                        .details
                        .iter()
                        .map(|line| truncate(line, 28))
                        .collect();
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

fn render_flowchart_with(flow: &Flowchart, skin: &Skin) -> Div {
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
    let fg = skin.fg;
    let border = skin.border;
    let container_bg = skin.panel;
    let node_bg = skin.card;
    let muted_fg = skin.muted_fg;
    let font = skin.font.clone();

    let mut diagram = div()
        .relative()
        .w(px(width))
        .h(px(height))
        .rounded_md()
        .bg(container_bg)
        .border_1()
        .border_color(skin.frame_border);

    diagram = paint_edges(&edges, muted_fg, diagram);

    for node in nodes {
        let mut box_el = div()
            .absolute()
            .left(px(node.x))
            .top(px(node.y))
            .w(px(node.w))
            .h(px(node.h))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_0p5()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(node_bg)
            .border_1()
            .border_color(border)
            .font_family(font.clone())
            .text_color(fg)
            .text_sm()
            .child(SharedString::from(node.label.clone()));
        for line in &node.details {
            box_el = box_el.child(
                div()
                    .text_xs()
                    .text_color(muted_fg)
                    .child(SharedString::from(line.clone())),
            );
        }
        diagram = diagram.child(box_el);
    }

    for (x, y, label) in edge_labels {
        diagram = diagram.child(
            div()
                .absolute()
                .left(px(x - 14.0))
                .top(px(y))
                .px_1()
                .rounded_sm()
                .bg(skin.edge_label_bg)
                .text_xs()
                .text_color(fg)
                .child(label),
        );
    }

    div().w_full().flex().justify_center().child(diagram)
}

/// 绘制任意分层图（flowchart 以及类图 / 状态图 / ER / 需求 / C4 / 架构 / 思维导图）。
pub fn render_graph(flow: &Flowchart, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_flowchart_with(flow, &skin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flowchart_nodes_edges_and_labels() {
        let source = "flowchart TD\n    A[开始] --> B{判断}\n    B -->|是| C(结束)\n    B -.-> D[取消]\n    style A fill:#fff\n";
        let flow = parse_flowchart(source).expect("should parse as flowchart");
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
        let flow = parse_flowchart("graph LR; A --> B --> C").expect("should parse");
        assert_eq!(flow.direction, Direction::Horizontal);
        assert_eq!(flow.nodes.len(), 3);
        assert_eq!(flow.edges.len(), 2);
        assert_eq!((flow.edges[0].from, flow.edges[0].to), (0, 1));
        assert_eq!((flow.edges[1].from, flow.edges[1].to), (1, 2));
    }

    #[test]
    fn layouts_nodes_without_overlap() {
        let flow = parse_flowchart("flowchart TD\nA --> B\nA --> C").expect("should parse");
        let layout = layout_flowchart(&flow);
        assert!(layout.width > 0.0 && layout.height > 0.0);
        let b = &layout.nodes[1];
        let c = &layout.nodes[2];
        assert!(c.x >= b.x + b.w, "同一层节点不应重叠");
        assert!(layout.edges.len() == 2);
    }

    #[test]
    fn details_and_truncation_are_bounded() {
        let mut item = node("A", "一个非常长的节点名称用来测试截断逻辑是否生效");
        item.details = vec!["成员一".to_string()];
        let (w, h) = node_size(&item);
        assert!(w <= MAX_NODE_W);
        assert!(h > NODE_H);
        assert!(crate::preview::mermaid::kit::is_wide('中'));
    }
}
