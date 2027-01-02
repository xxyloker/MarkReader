//! 数据图表类：pie、quadrantChart、xychart-beta、sankey-beta、radar-beta、treemap-beta。

use gpui_kit::prelude::*;
use gpui_kit::{App, Div, FontWeight, div, px, relative};

use super::graph::{Direction, GraphBuilder, render_graph};
use super::kit::{Skin, truncate};

/// 数字展示：整数不带小数点，小数保留最多两位。
fn fmt_num(value: f32) -> String {
    if (value.fract()).abs() < 0.005 {
        format!("{}", value.round() as i64)
    } else {
        let text = format!("{value:.2}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn unquote(text: &str) -> String {
    let text = text.trim();
    text.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(text)
        .trim()
        .to_string()
}

/// 取 `[a, b, c]` 中括号内的逗号分隔列表。
fn bracket_list(line: &str) -> Option<Vec<String>> {
    let open = line.find('[')?;
    let close = line[open + 1..].find(']')?;
    let body = &line[open + 1..open + 1 + close];
    let items: Vec<String> = body
        .split(',')
        .map(|item| unquote(item))
        .filter(|item| !item.is_empty())
        .collect();
    (!items.is_empty()).then_some(items)
}

fn number_list(line: &str) -> Option<Vec<f32>> {
    bracket_list(line).map(|items| {
        items
            .iter()
            .filter_map(|item| item.parse::<f32>().ok())
            .collect()
    })
}

fn first_quoted(line: &str) -> Option<String> {
    let open = line.find('"')?;
    let rest = &line[open + 1..];
    let close = rest.find('"')?;
    Some(rest[..close].to_string())
}

// ---------------------------------------------------------------------------
// pie
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Pie {
    pub title: Option<String>,
    pub slices: Vec<(String, f32)>,
}

pub fn parse_pie(source: &str) -> Option<Pie> {
    let mut title: Option<String> = None;
    let mut slices = Vec::new();
    let mut saw_header = false;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("pie") {
                saw_header = true;
                if let Some(pos) = lower.find("title ") {
                    let value = line[pos + "title ".len()..].trim();
                    if !value.is_empty() {
                        title = Some(value.to_string());
                    }
                }
            }
            continue;
        }
        if lower.starts_with("acc") {
            continue;
        }
        if let Some((label, value)) = line.split_once(':') {
            let label = unquote(label);
            if let Ok(value) = value.trim().parse::<f32>()
                && value > 0.0
                && !label.is_empty()
            {
                slices.push((label, value));
            }
        }
    }
    if slices.is_empty() {
        return None;
    }
    Some(Pie { title, slices })
}

fn render_pie(pie: &Pie, skin: &Skin) -> Div {
    let total: f32 = pie.slices.iter().map(|(_, value)| *value).sum();
    let total = if total > 0.0 { total } else { 1.0 };
    let mut bar = div()
        .flex()
        .w(px(600.))
        .h(px(26.))
        .rounded_sm()
        .overflow_hidden();
    let mut legend = div().flex().flex_col().gap_1();
    for (ix, (label, value)) in pie.slices.iter().enumerate() {
        let frac = value / total;
        bar = bar.child(
            div()
                .w(relative(frac))
                .h_full()
                .bg(skin.pie_color(ix).opacity(0.78)),
        );
        legend = legend.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(10.))
                        .h(px(10.))
                        .rounded_full()
                        .bg(skin.pie_color(ix)),
                )
                .child(
                    div()
                        .w(px(180.))
                        .text_xs()
                        .text_color(skin.fg)
                        .child(truncate(label, 24)),
                )
                .child(div().text_xs().text_color(skin.muted_fg).child(format!(
                    "{}（{:.1}%）",
                    fmt_num(*value),
                    frac * 100.0
                ))),
        );
    }
    super::kit::frame(
        pie.title.as_deref(),
        skin,
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w(px(600.))
            .child(bar)
            .child(legend),
    )
}

// ---------------------------------------------------------------------------
// quadrantChart
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Quadrant {
    pub title: Option<String>,
    pub x_labels: (String, String),
    pub y_labels: (String, String),
    pub quadrants: [String; 4],
    pub points: Vec<(String, f32, f32)>,
}

pub fn parse_quadrant(source: &str) -> Option<Quadrant> {
    let mut chart = Quadrant {
        title: None,
        x_labels: ("Low".to_string(), "High".to_string()),
        y_labels: ("Low".to_string(), "High".to_string()),
        quadrants: [
            "Quadrant 1".to_string(),
            "Quadrant 2".to_string(),
            "Quadrant 3".to_string(),
            "Quadrant 4".to_string(),
        ],
        points: Vec::new(),
    };
    let mut saw_header = false;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("quadrantchart") {
                saw_header = true;
            }
            continue;
        }
        if lower.starts_with("title ") {
            chart.title = Some(line["title ".len()..].trim().to_string());
            continue;
        }
        if lower.starts_with("acc") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("x-axis ") {
            if let Some((low, high)) = rest.split_once("-->") {
                chart.x_labels = (
                    low.trim().trim_matches('"').to_string(),
                    high.trim().trim_matches('"').to_string(),
                );
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("y-axis ") {
            if let Some((low, high)) = rest.split_once("-->") {
                chart.y_labels = (
                    low.trim().trim_matches('"').to_string(),
                    high.trim().trim_matches('"').to_string(),
                );
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("quadrant-") {
            let mut parts = rest.splitn(2, char::is_whitespace);
            if let Some(ix) = parts.next().and_then(|n| n.parse::<usize>().ok())
                && (1..=4).contains(&ix)
            {
                let label = parts.next().unwrap_or("").trim().to_string();
                if !label.is_empty() {
                    chart.quadrants[ix - 1] = label;
                }
            }
            continue;
        }
        if let Some((name, rest)) = line.split_once(':') {
            if let Some(values) = bracket_list(rest) {
                if values.len() >= 2 {
                    if let (Ok(x), Ok(y)) = (values[0].parse::<f32>(), values[1].parse::<f32>()) {
                        chart.points.push((unquote(name), x, y));
                    }
                }
            }
        }
    }
    if chart.points.is_empty() {
        return None;
    }
    Some(chart)
}

fn render_quadrant(chart: &Quadrant, skin: &Skin) -> Div {
    const SIZE: f32 = 360.0;
    const HALF: f32 = SIZE / 2.0;
    let mut plot = div()
        .relative()
        .w(px(SIZE))
        .h(px(SIZE))
        .bg(skin.panel)
        .border_1()
        .border_color(skin.border)
        .rounded_sm();
    let corners: [(f32, f32, &str); 4] = [
        (HALF, 0.0, &chart.quadrants[0]),  // 右上
        (0.0, 0.0, &chart.quadrants[1]),   // 左上
        (0.0, HALF, &chart.quadrants[2]),  // 左下
        (HALF, HALF, &chart.quadrants[3]), // 右下
    ];
    for (quadrant_ix, (x, y, label)) in corners.into_iter().enumerate() {
        plot = plot.child(
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(HALF))
                .h(px(HALF))
                .p_2()
                .bg(skin.quadrant[quadrant_ix])
                .border_1()
                .border_color(skin.border)
                .text_xs()
                .text_color(skin.fg)
                .child(label.to_string()),
        );
    }
    for (name, x, y) in &chart.points {
        let px_x = x.clamp(0.0, 1.0) * SIZE;
        let px_y = (1.0 - y.clamp(0.0, 1.0)) * SIZE;
        let label = truncate(name, 12);
        plot = plot.child(
            div()
                .absolute()
                .left(px(px_x - 4.0))
                .top(px(px_y - 4.0))
                .w(px(8.))
                .h(px(8.))
                .rounded_full()
                .bg(skin.border)
                .border_1()
                .border_color(skin.panel),
        );
        plot = plot.child(
            div()
                .absolute()
                .left(px((px_x + 6.0).min(SIZE - 80.0)))
                .top(px((px_y - 8.0).max(0.0)))
                .text_xs()
                .text_color(skin.fg)
                .child(label),
        );
    }
    let body = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(plot)
        .child(
            div()
                .flex()
                .justify_between()
                .w(px(SIZE))
                .text_xs()
                .text_color(skin.muted_fg)
                .child(chart.x_labels.0.clone())
                .child(chart.x_labels.1.clone()),
        )
        .child(
            div()
                .text_xs()
                .text_color(skin.muted_fg)
                .child(format!("纵轴：{} → {}", chart.y_labels.0, chart.y_labels.1)),
        );
    super::kit::frame(chart.title.as_deref(), skin, body)
}

// ---------------------------------------------------------------------------
// xychart-beta
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct XyChart {
    pub title: Option<String>,
    pub x_title: Option<String>,
    pub y_title: Option<String>,
    pub x_labels: Vec<String>,
    pub y_min: f32,
    pub y_max: f32,
    pub bars: Vec<f32>,
    pub lines: Vec<f32>,
}

pub fn parse_xychart(source: &str) -> Option<XyChart> {
    let mut chart = XyChart {
        title: None,
        x_title: None,
        y_title: None,
        x_labels: Vec::new(),
        y_min: 0.0,
        y_max: 0.0,
        bars: Vec::new(),
        lines: Vec::new(),
    };
    let mut saw_header = false;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("xychart") {
                saw_header = true;
            }
            continue;
        }
        if lower.starts_with("title ") {
            chart.title = Some(line["title ".len()..].trim().to_string());
            continue;
        }
        if lower.starts_with("acc") {
            continue;
        }
        if lower.starts_with("x-axis") {
            chart.x_title = first_quoted(line);
            if let Some(labels) = bracket_list(line) {
                chart.x_labels = labels;
            }
            continue;
        }
        if lower.starts_with("y-axis") {
            chart.y_title = first_quoted(line);
            if let Some((low, high)) = line.split_once("-->") {
                let low_part = low.trim().trim_end_matches('.');
                let min = low_part
                    .split_whitespace()
                    .next_back()
                    .and_then(|token| token.trim_matches('"').parse::<f32>().ok());
                if let Some(min) = min {
                    chart.y_min = min;
                }
                if let Ok(max) = high.trim().parse::<f32>() {
                    chart.y_max = max;
                }
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("bar ") {
            if let Some(values) = number_list(rest) {
                chart.bars = values;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("line ") {
            if let Some(values) = number_list(rest) {
                chart.lines = values;
            }
        }
    }
    if chart.bars.is_empty() && chart.lines.is_empty() {
        return None;
    }
    let max_value = chart
        .bars
        .iter()
        .chain(chart.lines.iter())
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    if chart.y_max <= chart.y_min {
        chart.y_max = max_value.max(1.0);
    }
    Some(chart)
}

fn render_xychart(chart: &XyChart, skin: &Skin) -> Div {
    const WIDTH: f32 = 420.0;
    const HEIGHT: f32 = 180.0;
    let span = (chart.y_max - chart.y_min).max(0.0001);
    let count = chart
        .bars
        .len()
        .max(chart.lines.len())
        .max(chart.x_labels.len())
        .max(1);
    let step = WIDTH / count as f32;
    let mut plot = div()
        .relative()
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .bg(skin.panel)
        .border_1()
        .border_color(skin.frame_border)
        .rounded_sm();
    for (ix, value) in chart.bars.iter().enumerate() {
        let frac = ((value - chart.y_min) / span).clamp(0.0, 1.0);
        let h = (frac * HEIGHT).max(2.0);
        plot = plot.child(
            div()
                .absolute()
                .left(px(ix as f32 * step + step * 0.2))
                .top(px(HEIGHT - h))
                .w(px((step * 0.6).max(3.0)))
                .h(px(h))
                .rounded_sm()
                .bg(skin.xy[0])
                .border_1()
                .border_color(skin.border),
        );
    }
    for (ix, value) in chart.lines.iter().enumerate() {
        let frac = ((value - chart.y_min) / span).clamp(0.0, 1.0);
        let y = HEIGHT - frac * HEIGHT;
        let x = ix as f32 * step + step * 0.5;
        plot = plot.child(
            div()
                .absolute()
                .left(px(x - 4.0))
                .top(px((y - 4.0).clamp(0.0, HEIGHT - 8.0)))
                .w(px(8.))
                .h(px(8.))
                .rounded_full()
                .bg(skin.xy[1]),
        );
    }
    plot = plot
        .child(
            div()
                .absolute()
                .left(px(4.))
                .top(px(2.))
                .text_xs()
                .text_color(skin.muted_fg)
                .child(format!("{}", fmt_num(chart.y_max))),
        )
        .child(
            div()
                .absolute()
                .left(px(4.))
                .top(px(HEIGHT - 16.0))
                .text_xs()
                .text_color(skin.muted_fg)
                .child(format!("{}", fmt_num(chart.y_min))),
        );
    let mut body = div().flex().flex_col().gap_1().child(plot);
    if !chart.x_labels.is_empty() {
        let mut labels = div().flex().w(px(WIDTH));
        for label in &chart.x_labels {
            labels = labels.child(
                div()
                    .flex_1()
                    .flex()
                    .justify_center()
                    .text_xs()
                    .text_color(skin.muted_fg)
                    .child(truncate(label, 10)),
            );
        }
        body = body.child(labels);
    }
    let mut axis = div().flex().gap_2().text_xs().text_color(skin.muted_fg);
    if let Some(title) = &chart.x_title {
        axis = axis.child(format!("横轴：{title}"));
    }
    if let Some(title) = &chart.y_title {
        axis = axis.child(format!("纵轴：{title}"));
    }
    body = body.child(axis);
    super::kit::frame(chart.title.as_deref(), skin, body)
}

// ---------------------------------------------------------------------------
// sankey-beta
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Sankey {
    pub links: Vec<(String, String, f32)>,
}

pub fn parse_sankey(source: &str) -> Option<Sankey> {
    let mut links = Vec::new();
    let mut saw_header = false;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("sankey") {
                saw_header = true;
            }
            continue;
        }
        if lower.starts_with("acc") {
            continue;
        }
        let parts: Vec<&str> = line.split(',').collect();
        if parts.len() < 3 {
            continue;
        }
        let from = unquote(parts[0]);
        let to = unquote(parts[1]);
        let Ok(value) = parts[2].trim().trim_matches('"').parse::<f32>() else {
            continue;
        };
        if !from.is_empty() && !to.is_empty() && value > 0.0 {
            links.push((from, to, value));
        }
    }
    (!links.is_empty()).then_some(Sankey { links })
}

pub fn render_sankey(sankey: &Sankey, cx: &App) -> Div {
    let mut gb = GraphBuilder::new();
    for (from, to, value) in &sankey.links {
        let a = gb.node(from, "");
        let b = gb.node(to, "");
        let text = fmt_num(*value);
        gb.edge(a, b, Some(text), false);
    }
    let flow = gb.finish(Direction::Horizontal);
    div()
        .w_full()
        .flex()
        .justify_center()
        .py_2()
        .child(render_graph(&flow, cx))
}

// ---------------------------------------------------------------------------
// radar-beta
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Radar {
    pub title: Option<String>,
    pub axes: Vec<String>,
    pub curves: Vec<(String, Vec<f32>)>,
}

pub fn parse_radar(source: &str) -> Option<Radar> {
    let mut title = None;
    let mut axes = Vec::new();
    let mut curves = Vec::new();
    let mut saw_header = false;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("radar") {
                saw_header = true;
            }
            continue;
        }
        if lower.starts_with("title ") {
            title = Some(line["title ".len()..].trim().to_string());
            continue;
        }
        if lower.starts_with("max ")
            || lower.starts_with("min ")
            || lower.starts_with("ticks")
            || lower.starts_with("showlegend")
            || lower.starts_with("acc")
        {
            continue;
        }
        if lower.starts_with("axis") {
            let mut rest = line;
            while let Some(open) = rest.find('[') {
                let Some(close) = rest[open + 1..].find(']') else {
                    break;
                };
                let label = unquote(&rest[open + 1..open + 1 + close]);
                if !label.is_empty() {
                    axes.push(label);
                }
                rest = &rest[open + 1 + close + 1..];
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("curve ") {
            let Some(open) = rest.find('{') else {
                continue;
            };
            let Some(close) = rest[open + 1..].find('}') else {
                continue;
            };
            let name_part = rest[..open].trim();
            let name = if let Some(start) = name_part.find('[') {
                let label = name_part[start + 1..]
                    .split(']')
                    .next()
                    .unwrap_or("")
                    .trim();
                unquote(label)
            } else {
                name_part
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_string()
            };
            let values: Vec<f32> = rest[open + 1..open + 1 + close]
                .split(',')
                .filter_map(|value| value.trim().parse::<f32>().ok())
                .collect();
            if !values.is_empty() {
                curves.push((name, values));
            }
        }
    }
    if axes.is_empty() || curves.is_empty() {
        return None;
    }
    Some(Radar {
        title,
        axes,
        curves,
    })
}

fn render_radar(radar: &Radar, skin: &Skin) -> Div {
    let max = radar
        .curves
        .iter()
        .flat_map(|(_, values)| values.iter())
        .copied()
        .fold(0.0f32, f32::max)
        .max(1.0);
    let mut legend = div().flex().flex_wrap().gap_3().pb_1();
    for (ix, (name, _)) in radar.curves.iter().enumerate() {
        legend = legend.child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .w(px(10.))
                        .h(px(10.))
                        .rounded_full()
                        .bg(skin.color(ix)),
                )
                .child(div().text_xs().text_color(skin.fg).child(name.clone())),
        );
    }
    let mut rows = div().flex().flex_col().gap_1().w(px(620.));
    for (axis_ix, axis) in radar.axes.iter().enumerate() {
        let mut row = div().flex().items_center().gap_2().child(
            div()
                .w(px(110.))
                .flex_shrink_0()
                .text_xs()
                .text_color(skin.fg)
                .child(truncate(axis, 16)),
        );
        for (curve_ix, (_, values)) in radar.curves.iter().enumerate() {
            let value = values.get(axis_ix).copied().unwrap_or(0.0);
            let frac = (value / max).clamp(0.0, 1.0);
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .w(px(90.))
                            .h(px(9.))
                            .rounded_full()
                            .bg(skin.track)
                            .child(
                                div()
                                    .w(relative(frac))
                                    .h(px(9.))
                                    .rounded_full()
                                    .bg(skin.color(curve_ix)),
                            ),
                    )
                    .child(
                        div()
                            .w(px(36.))
                            .text_xs()
                            .text_color(skin.muted_fg)
                            .child(fmt_num(value)),
                    ),
            );
        }
        rows = rows.child(row);
    }
    super::kit::frame(
        radar.title.as_deref(),
        skin,
        div().flex().flex_col().child(legend).child(rows),
    )
}

// ---------------------------------------------------------------------------
// treemap-beta
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct TreemapNode {
    pub name: String,
    pub value: f32,
    pub children: Vec<TreemapNode>,
}

impl TreemapNode {
    pub fn total(&self) -> f32 {
        if self.children.is_empty() {
            self.value.max(0.0)
        } else {
            self.children.iter().map(Self::total).sum::<f32>().max(0.0)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Treemap {
    pub roots: Vec<TreemapNode>,
}

fn treemap_line(line: &str) -> (String, f32) {
    if let Some((name, value)) = line.rsplit_once(':') {
        if let Ok(value) = value.trim().parse::<f32>() {
            return (unquote(name), value);
        }
    }
    (unquote(line), 0.0)
}

fn attach(stack: &mut Vec<(usize, TreemapNode)>, roots: &mut Vec<TreemapNode>, node: TreemapNode) {
    if let Some((_, parent)) = stack.last_mut() {
        parent.children.push(node);
    } else {
        roots.push(node);
    }
}

pub fn parse_treemap(source: &str) -> Option<Treemap> {
    let mut roots: Vec<TreemapNode> = Vec::new();
    let mut stack: Vec<(usize, TreemapNode)> = Vec::new();
    let mut saw_header = false;
    for raw in source.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        if !saw_header {
            if trimmed.to_ascii_lowercase().starts_with("treemap") {
                saw_header = true;
            }
            continue;
        }
        if trimmed.to_ascii_lowercase().starts_with("acc") {
            continue;
        }
        let indent = raw.chars().take_while(|c| c.is_whitespace()).count();
        let (name, value) = treemap_line(trimmed);
        if name.is_empty() {
            continue;
        }
        while let Some(&(top_indent, _)) = stack.last() {
            if top_indent >= indent {
                let (_, node) = stack.pop().expect("stack node");
                attach(&mut stack, &mut roots, node);
            } else {
                break;
            }
        }
        stack.push((
            indent,
            TreemapNode {
                name,
                value,
                children: Vec::new(),
            },
        ));
    }
    while let Some((_, node)) = stack.pop() {
        attach(&mut stack, &mut roots, node);
    }
    if roots.is_empty() {
        return None;
    }
    Some(Treemap { roots })
}

fn render_treemap(treemap: &Treemap, skin: &Skin) -> Div {
    const WIDTH: f32 = 620.0;
    let total: f32 = treemap.roots.iter().map(TreemapNode::total).sum();
    let total = if total > 0.0 { total } else { 1.0 };
    let mut row = div().flex().gap_1().w(px(WIDTH)).items_start();
    for (ix, root) in treemap.roots.iter().enumerate() {
        let root_total = root.total();
        let width = (root_total / total * WIDTH).clamp(48.0, WIDTH);
        let mut col = div()
            .flex()
            .flex_col()
            .gap_1()
            .w(px(width))
            .min_w(px(48.))
            .p_2()
            .rounded_sm()
            .bg(skin.fill(ix))
            .border_1()
            .border_color(skin.frame_border)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.fg)
                    .child(truncate(&root.name, ((width - 12.0) / 8.0) as usize)),
            );
        if root.children.is_empty() {
            col = col.child(
                div()
                    .text_xs()
                    .text_color(skin.muted_fg)
                    .child(fmt_num(root.value)),
            );
        } else {
            let child_total = if root_total > 0.0 { root_total } else { 1.0 };
            for (child_ix, child) in root.children.iter().enumerate() {
                let child_value = child.total();
                let height = (child_value / child_total * 140.0).clamp(20.0, 160.0);
                col = col.child(
                    div()
                        .w_full()
                        .h(px(height))
                        .flex()
                        .items_center()
                        .justify_center()
                        .px_1()
                        .rounded_sm()
                        .bg(skin.fill(ix + 1 + child_ix))
                        .border_1()
                        .border_color(skin.frame_border)
                        .text_xs()
                        .text_color(skin.fg)
                        .child(truncate(
                            &child.name,
                            ((width - 16.0) / 8.0).max(3.0) as usize,
                        )),
                );
            }
        }
        row = row.child(col);
    }
    div().w_full().flex().justify_center().py_2().child(row)
}

pub fn render_pie_graph(pie: &Pie, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_pie(pie, &skin)
}

pub fn render_quadrant_graph(chart: &Quadrant, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_quadrant(chart, &skin)
}

pub fn render_xychart_graph(chart: &XyChart, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_xychart(chart, &skin)
}

pub fn render_radar_graph(radar: &Radar, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_radar(radar, &skin)
}

pub fn render_treemap_graph(treemap: &Treemap, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_treemap(treemap, &skin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pie_and_quadrant() {
        let pie =
            parse_pie("pie showData title 占比\n    \"猫\" : 60\n    \"狗\" : 40\n").expect("pie");
        assert_eq!(pie.title.as_deref(), Some("占比"));
        assert_eq!(pie.slices.len(), 2);

        let quadrant = parse_quadrant(
            "quadrantChart\n    title 矩阵\n    x-axis Low --> High\n    y-axis 低 --> 高\n    quadrant-1 优势\n    A: [0.3, 0.6]\n",
        )
        .expect("quadrant");
        assert_eq!(quadrant.quadrants[0], "优势");
        assert_eq!(quadrant.points[0], ("A".to_string(), 0.3, 0.6));
        assert_eq!(quadrant.y_labels, ("低".to_string(), "高".to_string()));
    }

    #[test]
    fn parses_xychart_and_sankey_and_radar_and_treemap() {
        let chart = parse_xychart(
            "xychart-beta\n    title 销量\n    x-axis [一月, 二月]\n    y-axis 销量 0 --> 100\n    bar [30, 60]\n    line [20, 80]\n",
        )
        .expect("xychart");
        assert_eq!(chart.x_labels.len(), 2);
        assert_eq!(chart.y_max, 100.0);
        assert_eq!(chart.bars, vec![30.0, 60.0]);
        assert_eq!(chart.lines, vec![20.0, 80.0]);

        let sankey = parse_sankey("sankey-beta\nA,B,10\nB,C,5\nA,C,2.5\n").expect("sankey");
        assert_eq!(sankey.links.len(), 3);

        let radar = parse_radar(
            "radar-beta\n    axis a[\"速度\"], b[\"力量\"]\n    curve c1[\"角色甲\"]{80, 60}\n    max 100\n",
        )
        .expect("radar");
        assert_eq!(radar.axes, vec!["速度", "力量"]);
        assert_eq!(radar.curves[0].0, "角色甲");
        assert_eq!(radar.curves[0].1, vec![80.0, 60.0]);

        let treemap = parse_treemap(
            "treemap-beta\n\"前端\"\n    \"HTML\": 30\n    \"CSS\": 20\n\"后端\": 50\n",
        )
        .expect("treemap");
        assert_eq!(treemap.roots.len(), 2);
        assert_eq!(treemap.roots[0].children.len(), 2);
        assert_eq!(treemap.roots[0].total(), 50.0);
    }
}
