//! 系统 / 结构类图：C4、architecture-beta、mindmap。

use std::collections::HashMap;

use super::graph::{Direction, Flowchart, GraphBuilder};

fn unquote(text: &str) -> String {
    let text = text.trim();
    text.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(text)
        .trim()
        .to_string()
}

/// 拆分逗号分隔的参数（忽略引号内的逗号）。
fn split_args(args: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for ch in args.chars() {
        match quote {
            Some(q) => {
                current.push(ch);
                if ch == q {
                    quote = None;
                }
            }
            None => match ch {
                '"' | '\'' => {
                    quote = Some(ch);
                    current.push(ch);
                }
                ',' => {
                    out.push(current.trim().to_string());
                    current.clear();
                }
                _ => current.push(ch),
            },
        }
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

/// 解析 `macro(arg1, arg2, ...) trailing`。
fn parse_macro(line: &str) -> Option<(String, Vec<String>, String)> {
    let open = line.find('(')?;
    let name: String = line[..open]
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        return None;
    }
    let close = line[open + 1..].find(')')?;
    let args = split_args(&line[open + 1..open + 1 + close]);
    let trailing = line[open + 1 + close + 1..].trim().to_string();
    Some((name, args, trailing))
}

// ---------------------------------------------------------------------------
// C4
// ---------------------------------------------------------------------------

pub fn parse_c4(source: &str) -> Option<Flowchart> {
    let mut gb = GraphBuilder::new();
    for raw in source.lines() {
        let line = raw.trim();
        let lower = line.to_ascii_lowercase();
        if line.is_empty()
            || line.starts_with("%%")
            || lower.starts_with("c4")
            || lower.starts_with("title")
            || lower.starts_with("update")
            || lower.starts_with("lay_")
            || lower.starts_with("acc")
            || line == "}"
        {
            continue;
        }
        let Some((name, args, _trailing)) = parse_macro(line) else {
            continue;
        };
        let lower_name = name.to_ascii_lowercase();
        if lower_name.starts_with("rel") {
            // Rel(from, to, "label", ...) / BiRel / Rel_Back / Rel_U...
            if args.len() >= 2 {
                let from = unquote(&args[0]);
                let to = unquote(&args[1]);
                let label = args
                    .get(2)
                    .map(|arg| unquote(arg))
                    .filter(|label| !label.is_empty());
                if !from.is_empty() && !to.is_empty() {
                    let a = gb.node(&from, "");
                    let b = gb.node(&to, "");
                    gb.edge(a, b, label, false);
                }
            }
            continue;
        }
        if lower_name.starts_with("update") || lower_name.starts_with("lay") {
            continue;
        }
        if lower_name.ends_with("boundary") {
            if args.len() >= 2 {
                let alias = unquote(&args[0]);
                let label = unquote(&args[1]);
                if !alias.is_empty() {
                    gb.node(&alias, label);
                }
            }
            continue;
        }
        // 实体宏：Person / System / Container / Component / Node / Deployment_Node...
        if args.is_empty() {
            continue;
        }
        let alias = unquote(&args[0]);
        if alias.is_empty() {
            continue;
        }
        let label = args
            .get(1)
            .map(|arg| unquote(arg))
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| alias.clone());
        gb.node(&alias, label);
        if let Some(descr) = args.get(2).map(|arg| unquote(arg))
            && !descr.is_empty()
        {
            gb.add_detail(&alias, descr);
        }
        if let Some(tech) = args.get(3).map(|arg| unquote(arg))
            && !tech.is_empty()
        {
            gb.add_detail(&alias, tech);
        }
    }
    (!gb.is_empty()).then(|| gb.finish(Direction::Vertical))
}

// ---------------------------------------------------------------------------
// architecture-beta
// ---------------------------------------------------------------------------

/// 从 `id(icon)[label]` 中取出 id 与 label。
fn arch_decl(text: &str) -> (String, String) {
    let text = text.trim();
    let id = text
        .split(|c: char| c == '(' || c == '[' || c.is_whitespace())
        .next()
        .unwrap_or("")
        .trim();
    let label = text
        .find('[')
        .and_then(|open| {
            text[open + 1..]
                .find(']')
                .map(|close| &text[open + 1..open + 1 + close])
        })
        .map(unquote)
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| id.to_string());
    (id.to_string(), label)
}

/// 连线端点：左侧 `id{group}:side` 取 `:` 前的 id；右侧 `side:id` 取 `:` 后的 id。
fn arch_endpoint(part: &str, right: bool) -> String {
    let part = part.trim();
    let part = match (part.find('{'), part.find('}')) {
        (Some(open), Some(close)) if close > open => {
            format!("{}{}", &part[..open], &part[close + 1..])
        }
        _ => part.to_string(),
    };
    let segments: Vec<&str> = part.split(':').collect();
    let pick = if right {
        segments.last().copied().unwrap_or("")
    } else {
        segments.first().copied().unwrap_or("")
    };
    pick.trim().to_string()
}

pub fn parse_architecture(source: &str) -> Option<Flowchart> {
    let mut gb = GraphBuilder::new();
    let mut groups: HashMap<String, String> = HashMap::new();
    let mut service_group: Vec<(String, String)> = Vec::new();
    for raw in source.lines() {
        let line = raw.trim();
        let lower = line.to_ascii_lowercase();
        if line.is_empty()
            || line.starts_with("%%")
            || lower.starts_with("architecture")
            || lower.starts_with("acc")
        {
            continue;
        }
        if let Some(rest) = line.strip_prefix("group ") {
            let (id, label) = arch_decl(rest.split(" in ").next().unwrap_or(rest));
            if !id.is_empty() {
                groups.insert(id, label);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("service ") {
            let (head, tail) = match rest.rsplit_once(" in ") {
                Some((head, group)) => (head, Some(group.trim().to_string())),
                None => (rest, None),
            };
            let (id, label) = arch_decl(head);
            if !id.is_empty() {
                gb.node(&id, label);
                if let Some(group) = tail {
                    service_group.push((id, group));
                }
            }
            continue;
        }
        // 连线：`a:T -- B:b` / `a:T --> B:b`
        let arrow = if let Some(pos) = line.find("-->") {
            Some((pos, 3))
        } else {
            line.find("--").map(|pos| (pos, 2))
        };
        if let Some((pos, len)) = arrow {
            let from = arch_endpoint(&line[..pos], false);
            let to = arch_endpoint(&line[pos + len..], true);
            if !from.is_empty() && !to.is_empty() {
                let a = gb.node(&from, "");
                let b = gb.node(&to, "");
                gb.edge(a, b, None, len == 2);
            }
        }
    }
    for (id, group) in service_group {
        if let Some(label) = groups.get(&group) {
            gb.add_detail(&id, format!("分组：{label}"));
        } else {
            gb.add_detail(&id, format!("分组：{group}"));
        }
    }
    (!gb.is_empty()).then(|| gb.finish(Direction::Vertical))
}

// ---------------------------------------------------------------------------
// mindmap
// ---------------------------------------------------------------------------

/// 提取思维导图节点文本：`id((text))`、`id[text]`、`id(text)`、`id{{text}}` 或纯文本。
fn mindmap_label(line: &str) -> String {
    let mut line = line.trim();
    if let Some(pos) = line.find("::icon") {
        line = line[..pos].trim();
    }
    if let Some(pos) = line.find(":::") {
        line = line[..pos].trim();
    }
    for (open, close) in [("((", "))"), ("{{", "}}"), ("[", "]"), ("(", ")")] {
        if let Some(start) = line.find(open)
            && let Some(end) = line[start + open.len()..].find(close)
        {
            let text = line[start + open.len()..start + open.len() + end].trim();
            if !text.is_empty() {
                return unquote(text);
            }
        }
    }
    line.to_string()
}

pub fn parse_mindmap(source: &str) -> Option<Flowchart> {
    let mut gb = GraphBuilder::new();
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut seq = 0usize;
    let mut saw_header = false;
    for raw in source.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        if !saw_header {
            if trimmed.to_ascii_lowercase().starts_with("mindmap") {
                saw_header = true;
            }
            continue;
        }
        let indent = raw
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum::<usize>();
        let label = mindmap_label(trimmed);
        if label.is_empty() {
            continue;
        }
        let id = format!("m{seq}");
        seq += 1;
        let ix = gb.node(&id, label);
        while let Some(&(top_indent, _)) = stack.last() {
            if top_indent >= indent {
                stack.pop();
            } else {
                break;
            }
        }
        if let Some(&(_, parent)) = stack.last() {
            gb.edge(parent, ix, None, false);
        }
        stack.push((indent, ix));
    }
    (!gb.is_empty()).then(|| gb.finish(Direction::Horizontal))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_c4_persons_systems_and_relations() {
        let src = "C4Context\n    Person(user, \"用户\", \"使用系统的人\")\n    System(sys, \"系统\", \"核心系统\")\n    Rel(user, sys, \"使用\")\n";
        let flow = parse_c4(src).expect("c4");
        let labels: Vec<&str> = flow.nodes.iter().map(|n| n.label.as_str()).collect();
        assert!(labels.contains(&"用户"));
        assert!(labels.contains(&"系统"));
        assert_eq!(flow.edges.len(), 1);
        assert_eq!(flow.edges[0].label.as_deref(), Some("使用"));
    }

    #[test]
    fn parses_architecture_services_groups_and_edges() {
        let src = "architecture-beta\n    group api(cloud)[API]\n    service db(database)[数据库] in api\n    service server(server)[服务器] in api\n    db:R -- L:server\n";
        let flow = parse_architecture(src).expect("architecture");
        let labels: Vec<&str> = flow.nodes.iter().map(|n| n.label.as_str()).collect();
        assert!(labels.contains(&"数据库"));
        assert!(labels.contains(&"服务器"));
        assert_eq!(flow.edges.len(), 1);
        assert!(
            flow.nodes
                .iter()
                .any(|n| n.id == "db" && n.details.iter().any(|d| d.contains("API")))
        );
    }

    #[test]
    fn parses_mindmap_indentation_hierarchy() {
        let src = "mindmap\n  root((主题))\n    分支A\n      子项1\n    分支B\n";
        let flow = parse_mindmap(src).expect("mindmap");
        assert_eq!(flow.nodes.len(), 4);
        assert_eq!(flow.nodes[0].label, "主题");
        assert_eq!(flow.edges.len(), 3);
        assert_eq!(flow.direction, Direction::Horizontal);
    }
}
