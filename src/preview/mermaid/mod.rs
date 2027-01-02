//! Mermaid 插件：解析 ` ```mermaid ` 代码块并用原生 GPUI 元素绘制。
//!
//! 支持 flowchart / sequence / class / state / ER / requirement / journey / gantt /
//! pie / quadrant / gitGraph / C4 / mindmap / timeline / zenuml / sankey / xychart /
//! block / packet / kanban / architecture / radar / treemap；无法识别的图类型
//! 降级为带标记的代码块。

mod charts;
mod graph;
mod kit;
mod schedule;
mod sequence;
mod structure;
mod system;

pub use graph::{Direction, FlowEdge, FlowNode, Flowchart, parse_flowchart};

use gpui_kit::component::text::{MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, IntoElement, Window, div};

/// 节点来自源文本的哪个 Mermaid 代码块。
#[derive(Clone, Debug, PartialEq)]
pub struct MermaidData {
    pub source: String,
    pub diagram: Diagram,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Diagram {
    Flowchart(Flowchart),
    Sequence(sequence::Sequence),
    Class(Flowchart),
    State(Flowchart),
    Er(Flowchart),
    Requirement(Flowchart),
    C4(Flowchart),
    Architecture(Flowchart),
    Mindmap(Flowchart),
    Gantt(schedule::Gantt),
    Journey(schedule::Journey),
    Timeline(schedule::Timeline),
    GitGraph(schedule::GitGraph),
    Packet(schedule::Packet),
    Kanban(schedule::Kanban),
    Block(schedule::Block),
    Pie(charts::Pie),
    Quadrant(charts::Quadrant),
    XyChart(charts::XyChart),
    Sankey(charts::Sankey),
    Radar(charts::Radar),
    Treemap(charts::Treemap),
    Unsupported,
}

impl Diagram {
    /// 图类型的中文名称（用于 PDF 导出等文本描述）。
    pub fn kind_name(&self) -> &'static str {
        match self {
            Diagram::Flowchart(_) => "流程图",
            Diagram::Sequence(_) => "时序图",
            Diagram::Class(_) => "类图",
            Diagram::State(_) => "状态图",
            Diagram::Er(_) => "ER 图",
            Diagram::Requirement(_) => "需求图",
            Diagram::C4(_) => "C4 图",
            Diagram::Architecture(_) => "架构图",
            Diagram::Mindmap(_) => "思维导图",
            Diagram::Gantt(_) => "甘特图",
            Diagram::Journey(_) => "用户旅程图",
            Diagram::Timeline(_) => "时间线",
            Diagram::GitGraph(_) => "Git 图",
            Diagram::Packet(_) => "数据包图",
            Diagram::Kanban(_) => "看板",
            Diagram::Block(_) => "块图",
            Diagram::Pie(_) => "饼图",
            Diagram::Quadrant(_) => "象限图",
            Diagram::XyChart(_) => "XY 图表",
            Diagram::Sankey(_) => "桑基图",
            Diagram::Radar(_) => "雷达图",
            Diagram::Treemap(_) => "矩形树图",
            Diagram::Unsupported => "图",
        }
    }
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
        render_diagram(&data.diagram, &data.source, cx)
    }
}

/// 按首行关键字识别图类型并解析。
pub fn parse_mermaid(source: &str) -> Diagram {
    let Some(first) = source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
    else {
        return Diagram::Unsupported;
    };
    let lower = first.to_ascii_lowercase();
    let head = lower
        .split(|c: char| c.is_whitespace() || c == ';' || c == ':')
        .next()
        .unwrap_or("");
    let parsed = if lower.starts_with("flowchart") || lower.starts_with("graph") {
        parse_flowchart(source).map(Diagram::Flowchart)
    } else if lower.starts_with("sequencediagram") || lower.starts_with("zenuml") {
        sequence::parse_sequence(source).map(Diagram::Sequence)
    } else if lower.starts_with("classdiagram") {
        structure::parse_class(source).map(Diagram::Class)
    } else if lower.starts_with("statediagram") {
        structure::parse_state(source).map(Diagram::State)
    } else if lower.starts_with("erdiagram") {
        structure::parse_er(source).map(Diagram::Er)
    } else if lower.starts_with("requirementdiagram") {
        structure::parse_requirement(source).map(Diagram::Requirement)
    } else if head.starts_with("c4") {
        system::parse_c4(source).map(Diagram::C4)
    } else if lower.starts_with("architecture") {
        system::parse_architecture(source).map(Diagram::Architecture)
    } else if lower.starts_with("mindmap") {
        system::parse_mindmap(source).map(Diagram::Mindmap)
    } else if lower.starts_with("gantt") {
        schedule::parse_gantt(source).map(Diagram::Gantt)
    } else if lower.starts_with("journey") {
        schedule::parse_journey(source).map(Diagram::Journey)
    } else if lower.starts_with("timeline") {
        schedule::parse_timeline(source).map(Diagram::Timeline)
    } else if lower.starts_with("gitgraph") {
        schedule::parse_gitgraph(source).map(Diagram::GitGraph)
    } else if lower.starts_with("packet") {
        schedule::parse_packet(source).map(Diagram::Packet)
    } else if lower.starts_with("kanban") {
        schedule::parse_kanban(source).map(Diagram::Kanban)
    } else if lower.starts_with("block") {
        schedule::parse_block(source).map(Diagram::Block)
    } else if lower.starts_with("pie") {
        charts::parse_pie(source).map(Diagram::Pie)
    } else if lower.starts_with("quadrantchart") {
        charts::parse_quadrant(source).map(Diagram::Quadrant)
    } else if lower.starts_with("xychart") {
        charts::parse_xychart(source).map(Diagram::XyChart)
    } else if lower.starts_with("sankey") {
        charts::parse_sankey(source).map(Diagram::Sankey)
    } else if lower.starts_with("radar") {
        charts::parse_radar(source).map(Diagram::Radar)
    } else if lower.starts_with("treemap") {
        charts::parse_treemap(source).map(Diagram::Treemap)
    } else {
        None
    };
    parsed.unwrap_or(Diagram::Unsupported)
}

fn render_graph_variant(flow: &Flowchart, cx: &App) -> Div {
    div()
        .w_full()
        .flex()
        .justify_center()
        .py_2()
        .child(graph::render_graph(flow, cx))
}

fn render_diagram(diagram: &Diagram, source: &str, cx: &App) -> Div {
    match diagram {
        Diagram::Flowchart(flow)
        | Diagram::Class(flow)
        | Diagram::State(flow)
        | Diagram::Er(flow)
        | Diagram::Requirement(flow)
        | Diagram::C4(flow)
        | Diagram::Architecture(flow)
        | Diagram::Mindmap(flow) => render_graph_variant(flow, cx),
        Diagram::Sequence(seq) => sequence::render_sequence(seq, cx),
        Diagram::Gantt(gantt) => schedule::render_gantt_graph(gantt, cx),
        Diagram::Journey(journey) => schedule::render_journey_graph(journey, cx),
        Diagram::Timeline(timeline) => schedule::render_timeline_graph(timeline, cx),
        Diagram::GitGraph(graph) => schedule::render_gitgraph_graph(graph, cx),
        Diagram::Packet(packet) => schedule::render_packet_graph(packet, cx),
        Diagram::Kanban(kanban) => schedule::render_kanban_graph(kanban, cx),
        Diagram::Block(block) => schedule::render_block_graph(block, cx),
        Diagram::Pie(pie) => charts::render_pie_graph(pie, cx),
        Diagram::Quadrant(chart) => charts::render_quadrant_graph(chart, cx),
        Diagram::XyChart(chart) => charts::render_xychart_graph(chart, cx),
        Diagram::Sankey(sankey) => charts::render_sankey(sankey, cx),
        Diagram::Radar(radar) => charts::render_radar_graph(radar, cx),
        Diagram::Treemap(treemap) => charts::render_treemap_graph(treemap, cx),
        Diagram::Unsupported => {
            let skin = kit::Skin::new(cx);
            kit::fallback_note(source, &skin)
        }
    }
}

/// PDF / 文本导出用：把图转成若干行文字关系。无法识别时返回 `None`。
pub fn diagram_text_lines(diagram: &Diagram) -> Option<Vec<String>> {
    let heading = format!("Mermaid {}", diagram.kind_name());
    match diagram {
        Diagram::Flowchart(flow)
        | Diagram::Class(flow)
        | Diagram::State(flow)
        | Diagram::Er(flow)
        | Diagram::Requirement(flow)
        | Diagram::C4(flow)
        | Diagram::Architecture(flow)
        | Diagram::Mindmap(flow) => {
            let mut lines = vec![heading];
            for item in &flow.nodes {
                let details: Vec<&str> = item.details.iter().map(String::as_str).collect();
                if details.is_empty() {
                    lines.push(format!("• {}", item.label));
                } else {
                    lines.push(format!("• {}：{}", item.label, details.join("；")));
                }
            }
            for edge in &flow.edges {
                let from = flow
                    .nodes
                    .get(edge.from)
                    .map(|n| n.label.as_str())
                    .unwrap_or("");
                let to = flow
                    .nodes
                    .get(edge.to)
                    .map(|n| n.label.as_str())
                    .unwrap_or("");
                let label = edge
                    .label
                    .as_ref()
                    .map(|label| format!("（{label}）"))
                    .unwrap_or_default();
                lines.push(format!("{from} → {to}{label}"));
            }
            Some(lines)
        }
        Diagram::Sequence(seq) => {
            let mut lines = vec![heading];
            let names: Vec<&str> = seq.actors.iter().map(String::as_str).collect();
            lines.push(format!("参与者：{}", names.join("、")));
            for item in &seq.items {
                match item {
                    sequence::SeqItem::Message { from, to, text, .. } => {
                        let from = seq.actors.get(*from).map(String::as_str).unwrap_or("");
                        let to = seq.actors.get(*to).map(String::as_str).unwrap_or("");
                        lines.push(format!("{from} → {to}：{text}"));
                    }
                    sequence::SeqItem::Note { over, text } => {
                        let names: Vec<&str> = over
                            .iter()
                            .filter_map(|ix| seq.actors.get(*ix).map(String::as_str))
                            .collect();
                        lines.push(format!("注（{}）：{text}", names.join("、")));
                    }
                }
            }
            Some(lines)
        }
        Diagram::Gantt(gantt) => {
            let mut lines = vec![heading];
            for section in &gantt.sections {
                if !section.name.is_empty() {
                    lines.push(format!("【{}】", section.name));
                }
                for task in &section.tasks {
                    lines.push(format!(
                        "• {}（{} 天）",
                        task.name,
                        task.duration.round() as i32
                    ));
                }
            }
            Some(lines)
        }
        Diagram::Journey(journey) => {
            let mut lines = vec![heading];
            for section in &journey.sections {
                if !section.name.is_empty() {
                    lines.push(format!("【{}】", section.name));
                }
                for task in &section.tasks {
                    lines.push(format!("• {}（评分 {}/5）", task.name, task.score));
                }
            }
            Some(lines)
        }
        Diagram::Timeline(timeline) => {
            let mut lines = vec![heading];
            for entry in &timeline.entries {
                lines.push(format!("{}：{}", entry.period, entry.events.join("，")));
            }
            Some(lines)
        }
        Diagram::GitGraph(graph) => {
            let mut lines = vec![heading];
            for commit in &graph.commits {
                let branch = graph
                    .branches
                    .get(commit.branch)
                    .map(String::as_str)
                    .unwrap_or("");
                if commit.msg.is_empty() {
                    lines.push(format!("• {branch}：{}", commit.id));
                } else {
                    lines.push(format!("• {branch}：{} {}", commit.id, commit.msg));
                }
            }
            Some(lines)
        }
        Diagram::Packet(packet) => {
            let mut lines = vec![heading];
            for field in &packet.fields {
                lines.push(format!(
                    "{}：{}",
                    format_range(field.start, field.end),
                    field.label
                ));
            }
            Some(lines)
        }
        Diagram::Kanban(kanban) => {
            let mut lines = vec![heading];
            for column in &kanban.columns {
                lines.push(format!("【{}】", column.title));
                for card in &column.cards {
                    lines.push(format!("• {}", card.text));
                }
            }
            Some(lines)
        }
        Diagram::Block(block) => {
            let mut lines = vec![heading];
            let labels: Vec<&str> = block
                .items
                .iter()
                .filter(|item| !item.empty)
                .map(|item| item.label.as_str())
                .collect();
            lines.push(labels.join(" | "));
            for (from, to) in &block.edges {
                lines.push(format!("{from} → {to}"));
            }
            Some(lines)
        }
        Diagram::Pie(pie) => {
            let mut lines = vec![heading];
            for (label, value) in &pie.slices {
                lines.push(format!("• {label}：{value}"));
            }
            Some(lines)
        }
        Diagram::Quadrant(chart) => {
            let mut lines = vec![heading];
            for (name, x, y) in &chart.points {
                lines.push(format!("• {name}：({x}, {y})"));
            }
            Some(lines)
        }
        Diagram::XyChart(chart) => {
            let mut lines = vec![heading];
            if !chart.bars.is_empty() {
                let values: Vec<String> = chart.bars.iter().map(|v| format!("{v}")).collect();
                lines.push(format!("柱状：{}", values.join("、")));
            }
            if !chart.lines.is_empty() {
                let values: Vec<String> = chart.lines.iter().map(|v| format!("{v}")).collect();
                lines.push(format!("折线：{}", values.join("、")));
            }
            Some(lines)
        }
        Diagram::Sankey(sankey) => {
            let mut lines = vec![heading];
            for (from, to, value) in &sankey.links {
                lines.push(format!("{from} → {to}（{value}）"));
            }
            Some(lines)
        }
        Diagram::Radar(radar) => {
            let mut lines = vec![heading];
            for (name, values) in &radar.curves {
                let pairs: Vec<String> = radar
                    .axes
                    .iter()
                    .enumerate()
                    .map(|(ix, axis)| format!("{axis}={}", values.get(ix).copied().unwrap_or(0.0)))
                    .collect();
                lines.push(format!("• {name}：{}", pairs.join("，")));
            }
            Some(lines)
        }
        Diagram::Treemap(treemap) => {
            let mut lines = vec![heading];
            fn push_node(lines: &mut Vec<String>, node: &charts::TreemapNode, depth: usize) {
                let indent = "  ".repeat(depth);
                lines.push(format!("{indent}• {}（{}）", node.name, node.total()));
                for child in &node.children {
                    push_node(lines, child, depth + 1);
                }
            }
            for root in &treemap.roots {
                push_node(&mut lines, root, 0);
            }
            Some(lines)
        }
        Diagram::Unsupported => None,
    }
}

fn format_range(start: u32, end: u32) -> String {
    if start == end {
        format!("位 {start}")
    } else {
        format!("位 {start}-{end}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_diagrams_fall_back() {
        assert_eq!(parse_mermaid(""), Diagram::Unsupported);
        assert_eq!(
            parse_mermaid("unknownDiagram\nA --> B"),
            Diagram::Unsupported
        );
        // 已知类型但内容解析不出任何节点也降级
        assert_eq!(
            parse_mermaid("sequenceDiagram\n%% 只有注释"),
            Diagram::Unsupported
        );
    }

    #[test]
    fn all_23_diagram_types_parse() {
        let cases: &[(&str, &str)] = &[
            ("flowchart", "flowchart TD\nA --> B"),
            ("graph", "graph LR\nA --> B"),
            ("sequence", "sequenceDiagram\nA->>B: hi"),
            ("zenuml", "zenuml\nA->B: hi"),
            ("class", "classDiagram\nclass A\nA --> B"),
            ("state", "stateDiagram-v2\n[*] --> A"),
            ("er", "erDiagram\nA ||--o{ B : has"),
            (
                "requirement",
                "requirementDiagram\nrequirement r {\nid: 1\n}\nelement e\ne - satisfies -> r",
            ),
            (
                "c4",
                "C4Context\nPerson(u, \"用户\")\nSystem(s, \"系统\")\nRel(u, s, \"用\")",
            ),
            (
                "architecture",
                "architecture-beta\nservice a(server)[A]\nservice b(database)[B]\na -- b",
            ),
            ("mindmap", "mindmap\n  root((R))\n    child"),
            ("gantt", "gantt\nsection S\n任务 :a1, 2024-01-01, 2d"),
            ("journey", "journey\nsection S\n任务: 3: 我"),
            ("timeline", "timeline\n2002 : 事件"),
            ("gitgraph", "gitGraph\ncommit"),
            ("packet", "packet-beta\n0-7: \"Flag\""),
            ("kanban", "kanban\ntodo[待办]\n    a[任务]"),
            ("block", "block-beta\ncolumns 2\nA[\"甲\"] B[\"乙\"]"),
            ("pie", "pie\n\"A\" : 1\n\"B\" : 2"),
            ("quadrant", "quadrantChart\nA: [0.5, 0.5]"),
            ("xychart", "xychart-beta\nbar [1, 2]\nline [2, 1]"),
            ("sankey", "sankey-beta\nA,B,1"),
            (
                "radar",
                "radar-beta\naxis a[\"A\"], b[\"B\"]\ncurve c[\"C\"]{1, 2}",
            ),
            ("treemap", "treemap-beta\n\"A\": 1\n\"B\": 2"),
        ];
        for (name, source) in cases {
            let diagram = parse_mermaid(source);
            assert!(
                !matches!(diagram, Diagram::Unsupported),
                "{name} 应能被解析：{diagram:?}"
            );
        }
    }

    #[test]
    fn diagram_text_lines_covers_graph_and_chart_types() {
        let seq = parse_mermaid("sequenceDiagram\nA->>B: hi");
        let lines = diagram_text_lines(&seq).expect("seq lines");
        assert!(lines.iter().any(|line| line.contains("A → B：hi")));
        let pie = parse_mermaid("pie\n\"猫\" : 2\n\"狗\" : 1");
        let lines = diagram_text_lines(&pie).expect("pie lines");
        assert!(lines.iter().any(|line| line.contains("猫")));
    }
}
