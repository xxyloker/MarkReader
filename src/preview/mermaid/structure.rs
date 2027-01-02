//! 结构化图：classDiagram / stateDiagram / erDiagram / requirementDiagram。
//!
//! 四者都转换为通用分层图（`Flowchart`）：实体为节点（成员 / 属性 / 条目放 details），
//! 关系为带标签的边。

use super::graph::{Direction, Flowchart, GraphBuilder};

/// 取一行中第一个标识符（去掉引号、泛型与前后标点）。
fn first_id(text: &str) -> Option<String> {
    let token = text.split_whitespace().next()?;
    sanitize_id(token)
}

fn last_id(text: &str) -> Option<String> {
    let token = text.split_whitespace().next_back()?;
    sanitize_id(token)
}

fn sanitize_id(token: &str) -> Option<String> {
    let id: String = token
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '[' | ']' | '*'))
        .collect();
    if id.is_empty() { None } else { Some(id) }
}

/// 找出一行中的关系箭头 token（返回位置与 token）。
fn find_arrow(line: &str, tokens: &[&'static str]) -> Option<(usize, &'static str)> {
    let mut best: Option<(usize, &'static str)> = None;
    for token in tokens {
        if let Some(pos) = line.find(token) {
            let better = match best {
                None => true,
                Some((best_pos, best_token)) => {
                    pos < best_pos || (pos == best_pos && token.len() > best_token.len())
                }
            };
            if better {
                best = Some((pos, token));
            }
        }
    }
    best
}

/// 类图 / 需求图共用：`A <箭头> B : label`。
fn parse_relation(
    line: &str,
    tokens: &[&'static str],
) -> Option<(String, String, Option<String>, bool)> {
    let (body, relation_label) = match line.split_once(':') {
        Some((body, label)) => (body.trim(), Some(label.trim().to_string())),
        None => (line.trim(), None),
    };
    let (pos, token) = find_arrow(body, tokens)?;
    let left = body[..pos].trim();
    let right = body[pos + token.len()..].trim();
    let from = first_id(left)?;
    let to = last_id(right)?;
    let label = relation_label.filter(|label| !label.is_empty());
    let dashed = token.contains("..");
    Some((from, to, label, dashed))
}

// ---------------------------------------------------------------------------
// classDiagram
// ---------------------------------------------------------------------------

const CLASS_ARROWS: &[&str] = &[
    "<|--", "--|>", "*--", "--*", "o--", "--o", "<|..", "..|>", "<--", "-->", "<..", "..>", "..",
    "--",
];

pub fn parse_class(source: &str) -> Option<Flowchart> {
    let mut gb = GraphBuilder::new();
    let mut block: Option<String> = None;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("classdiagram") || lower.starts_with("direction ") {
            continue;
        }
        if let Some(id) = block.as_ref() {
            if line == "}" {
                block = None;
                continue;
            }
            gb.add_detail(id, line);
            continue;
        }
        if lower.starts_with("note")
            || lower.starts_with("classdef")
            || lower.starts_with("cssclass")
            || lower.starts_with("style ")
            || lower.starts_with("link ")
            || lower.starts_with("click ")
            || lower.starts_with("callback")
            || lower.starts_with("acc")
        {
            continue;
        }
        if lower.starts_with("namespace ") {
            continue;
        }
        if lower == "}" {
            continue;
        }
        if let Some(rest) = line.strip_prefix("class ") {
            let rest = rest.trim();
            let name = rest
                .trim_end_matches('{')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string();
            if !name.is_empty() {
                gb.node(&name, "");
                if line.ends_with('{') {
                    block = Some(name);
                }
            }
            continue;
        }
        if line.starts_with("<<") {
            continue;
        }
        if let Some((from, to, label, dashed)) = parse_relation(line, CLASS_ARROWS) {
            let a = gb.node(&from, "");
            let b = gb.node(&to, "");
            gb.edge(a, b, label, dashed);
            continue;
        }
        // `ClassName : +member()` 单个成员声明
        if let Some((name, member)) = line.split_once(':') {
            let name = name.trim();
            if !name.is_empty() && !name.contains(' ') && !member.trim().is_empty() {
                gb.add_detail(name, member.trim());
            }
        }
    }
    (!gb.is_empty()).then(|| gb.finish(Direction::Vertical))
}

// ---------------------------------------------------------------------------
// stateDiagram
// ---------------------------------------------------------------------------

fn state_id(raw: &str, target: bool) -> (String, Option<String>) {
    let raw = raw.trim();
    if raw == "[*]" {
        // 起点与终点是独立的伪状态，避免合并成一个节点形成环
        let id = if target { "[*]end" } else { "[*]start" };
        return (id.to_string(), Some("●".to_string()));
    }
    (raw.to_string(), None)
}

pub fn parse_state(source: &str) -> Option<Flowchart> {
    let mut gb = GraphBuilder::new();
    let mut in_composite = 0usize;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("statediagram")
            || lower.starts_with("direction ")
            || lower.starts_with("classdef")
            || lower.starts_with("class ")
            || lower.starts_with("style ")
            || lower.starts_with("note")
            || lower.starts_with("acc")
        {
            continue;
        }
        if line.starts_with("state ") {
            let rest = line["state ".len()..].trim();
            if let Some((desc, alias)) = rest.split_once(" as ") {
                let id = alias.trim().trim_end_matches('{').trim();
                gb.node(id, desc.trim().trim_matches('"'));
            } else if let Some(name) = rest.strip_suffix('{') {
                gb.node(name.trim(), "");
            } else {
                gb.node(rest, "");
            }
            if line.ends_with('{') {
                in_composite += 1;
            }
            continue;
        }
        if line == "}" {
            in_composite = in_composite.saturating_sub(1);
            continue;
        }
        if in_composite > 0 && lower == "end" {
            in_composite -= 1;
            continue;
        }
        let (body, label) = match line.split_once(':') {
            Some((body, label)) => (body.trim(), Some(label.trim().to_string())),
            None => (line, None),
        };
        if let Some((pos, _)) = find_arrow(body, &["-->"]) {
            let left = body[..pos].trim();
            let right = body[pos + 3..].trim();
            let (from_id, from_label) = state_id(left, false);
            let (to_id, to_label) = state_id(right, true);
            let a = gb.node(&from_id, from_label.unwrap_or_default());
            let b = gb.node(&to_id, to_label.unwrap_or_default());
            gb.edge(a, b, label.filter(|l| !l.is_empty()), false);
            continue;
        }
        // `State : description`
        if let Some(label) = label
            && !body.is_empty()
            && !body.contains(' ')
        {
            gb.add_detail(body, label);
        }
    }
    (!gb.is_empty()).then(|| gb.finish(Direction::Vertical))
}

// ---------------------------------------------------------------------------
// erDiagram
// ---------------------------------------------------------------------------

const ER_ARROWS: &[&str] = &["--", ".."];

pub fn parse_er(source: &str) -> Option<Flowchart> {
    let mut gb = GraphBuilder::new();
    let mut block: Option<String> = None;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("erdiagram") || lower.starts_with("direction ") {
            continue;
        }
        if let Some(id) = block.as_ref() {
            if line == "}" {
                block = None;
                continue;
            }
            gb.add_detail(id, line.split_whitespace().collect::<Vec<_>>().join(" "));
            continue;
        }
        if line.ends_with('{') {
            let name = line.trim_end_matches('{').trim();
            if !name.is_empty() {
                gb.node(name, "");
                block = Some(name.to_string());
            }
            continue;
        }
        if lower.starts_with("acc") || lower.starts_with("style") || lower.starts_with("classdef") {
            continue;
        }
        if let Some((from, to, label, dashed)) = parse_relation(line, ER_ARROWS) {
            let a = gb.node(&from, "");
            let b = gb.node(&to, "");
            gb.edge(a, b, label, dashed);
        }
    }
    (!gb.is_empty()).then(|| gb.finish(Direction::Vertical))
}

// ---------------------------------------------------------------------------
// requirementDiagram
// ---------------------------------------------------------------------------

pub fn parse_requirement(source: &str) -> Option<Flowchart> {
    let mut gb = GraphBuilder::new();
    let mut block: Option<String> = None;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("requirementdiagram") || lower.starts_with("direction ") {
            continue;
        }
        if let Some(id) = block.as_ref() {
            if line == "}" {
                block = None;
                continue;
            }
            gb.add_detail(id, line);
            continue;
        }
        if lower.starts_with("requirement") || lower.starts_with("element") {
            if let Some(open) = line.find('{') {
                let head = line[..open].trim();
                let name = head.split_whitespace().nth(1).unwrap_or("").trim();
                if !name.is_empty() {
                    gb.node(name, "");
                    block = Some(name.to_string());
                }
                continue;
            }
        }
        if line.contains("->") && !line.starts_with("style") && !line.starts_with("classDef") {
            if let Some((left, right)) = line.split_once("->") {
                let from = first_id(left);
                let to = last_id(right);
                if let (Some(from), Some(to)) = (from, to) {
                    let middle = left
                        .trim()
                        .trim_start_matches(&from)
                        .trim()
                        .trim_matches('-')
                        .trim();
                    let label = (!middle.is_empty()).then(|| middle.to_string());
                    let dashed = left.contains("..");
                    let a = gb.node(&from, "");
                    let b = gb.node(&to, "");
                    gb.edge(a, b, label, dashed);
                }
            }
        }
    }
    (!gb.is_empty()).then(|| gb.finish(Direction::Vertical))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_class_members_and_relations() {
        let src = "classDiagram\n    class Animal {\n        +String name\n        +eat()\n    }\n    Animal <|-- Dog : 继承\n    Dog --> Owner : \"1\"\n";
        let flow = parse_class(src).expect("class diagram");
        assert_eq!(flow.nodes[0].label, "Animal");
        assert_eq!(flow.nodes[0].details.len(), 2);
        let labels: Vec<&str> = flow.nodes.iter().map(|n| n.label.as_str()).collect();
        assert!(labels.contains(&"Dog"));
        assert!(labels.contains(&"Owner"));
        assert!(
            flow.edges
                .iter()
                .any(|e| e.label.as_deref() == Some("继承"))
        );
    }

    #[test]
    fn parses_state_transitions_and_labels() {
        let src = "stateDiagram-v2\n    state \"空闲\" as Idle\n    [*] --> Idle\n    Idle --> Busy : 开始\n    Busy --> [*]\n";
        let flow = parse_state(src).expect("state diagram");
        let labels: Vec<&str> = flow.nodes.iter().map(|n| n.label.as_str()).collect();
        assert!(labels.contains(&"空闲"));
        assert!(labels.contains(&"Busy"));
        assert!(
            flow.edges
                .iter()
                .any(|e| e.label.as_deref() == Some("开始"))
        );
    }

    #[test]
    fn parses_er_entities_and_relations() {
        let src = "erDiagram\n    CUSTOMER ||--o{ ORDER : places\n    CUSTOMER {\n        string name\n        int id PK\n    }\n";
        let flow = parse_er(src).expect("er diagram");
        let labels: Vec<&str> = flow.nodes.iter().map(|n| n.label.as_str()).collect();
        assert!(labels.contains(&"CUSTOMER"));
        assert!(labels.contains(&"ORDER"));
        assert_eq!(flow.nodes[0].details.len(), 2);
        assert_eq!(flow.edges[0].label.as_deref(), Some("places"));
    }

    #[test]
    fn parses_requirement_blocks_and_relations() {
        let src = "requirementDiagram\n    requirement test_req {\n        id: 1\n        text: 测试\n        risk: high\n    }\n    element test_entity {\n        type: simulation\n    }\n    test_entity - satisfies -> test_req\n";
        let flow = parse_requirement(src).expect("requirement diagram");
        let req = flow
            .nodes
            .iter()
            .find(|n| n.label == "test_req")
            .expect("requirement node");
        assert_eq!(req.details.len(), 3);
        assert!(
            flow.edges
                .iter()
                .any(|e| e.label.as_deref() == Some("satisfies"))
        );
    }
}
