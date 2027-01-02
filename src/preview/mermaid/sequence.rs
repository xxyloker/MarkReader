//! 时序图：sequenceDiagram 与 zenuml（按同一模型渲染）。

use std::collections::HashMap;

use gpui_kit::prelude::*;
use gpui_kit::{App, Div, SharedString, div, px};

use super::kit::{Skin, truncate};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sequence {
    pub title: Option<String>,
    pub actors: Vec<String>,
    pub items: Vec<SeqItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeqItem {
    Message {
        from: usize,
        to: usize,
        text: String,
        dashed: bool,
    },
    Note {
        over: Vec<usize>,
        text: String,
    },
}

struct Parser {
    title: Option<String>,
    actors: Vec<String>,
    index: HashMap<String, usize>,
    items: Vec<SeqItem>,
}

impl Parser {
    fn new() -> Self {
        Self {
            title: None,
            actors: Vec::new(),
            index: HashMap::new(),
            items: Vec::new(),
        }
    }

    fn actor(&mut self, raw: &str, label: Option<&str>) -> usize {
        let id = raw.trim().trim_matches('"');
        if let Some(&ix) = self.index.get(id) {
            if let Some(label) = label
                && !label.trim().is_empty()
            {
                self.actors[ix] = label.trim().to_string();
            }
            return ix;
        }
        let ix = self.actors.len();
        let label = label
            .map(|label| label.trim().to_string())
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| id.to_string());
        self.actors.push(label);
        self.index.insert(id.to_string(), ix);
        ix
    }
}

fn parse_message_line(line: &str, parser: &mut Parser) -> bool {
    let (head, text) = match line.split_once(':') {
        Some((head, text)) => (head.trim(), text.trim().to_string()),
        None => (line.trim(), String::new()),
    };
    const ARROWS: &[&str] = &["-->>", "->>", "-->", "->", "--x", "-x", "--)", "-)"];
    let mut best: Option<(usize, &str)> = None;
    for arrow in ARROWS {
        if let Some(pos) = head.find(arrow) {
            let better = match best {
                None => true,
                Some((best_pos, _)) => pos < best_pos,
            };
            if better {
                best = Some((pos, arrow));
            }
        }
    }
    let Some((pos, arrow)) = best else {
        return false;
    };
    let from_raw = head[..pos].trim().trim_end_matches(['+', '-']);
    let to_raw = head[pos + arrow.len()..]
        .trim()
        .trim_start_matches(['+', '-']);
    if from_raw.is_empty() || to_raw.is_empty() {
        return false;
    }
    let from = parser.actor(from_raw, None);
    let to = parser.actor(to_raw, None);
    let dashed = arrow.starts_with("--");
    parser.items.push(SeqItem::Message {
        from,
        to,
        text,
        dashed,
    });
    true
}

fn parse_note_line(line: &str, parser: &mut Parser) -> bool {
    let lower = line.to_ascii_lowercase();
    let rest = if lower.starts_with("note ") {
        &line["note ".len()..]
    } else {
        return false;
    };
    let Some((head, text)) = rest.split_once(':') else {
        return false;
    };
    let head = head.trim();
    let text = text.trim().to_string();
    let ids: Vec<&str> = if let Some(over) = head.strip_prefix("over ") {
        over.split(',').map(str::trim).collect()
    } else if let Some(pos) = head.rfind(" of ") {
        vec![head[pos + 4..].trim()]
    } else {
        vec![]
    };
    if ids.is_empty() {
        return false;
    }
    let over = ids
        .into_iter()
        .filter(|id| !id.is_empty())
        .map(|id| parser.actor(id, None))
        .collect();
    parser.items.push(SeqItem::Note { over, text });
    true
}

/// 解析 sequenceDiagram 与 zenuml（zenuml 的常见消息写法与之一致）。
pub fn parse_sequence(source: &str) -> Option<Sequence> {
    let mut parser = Parser::new();
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower == "sequencediagram"
            || lower == "zenuml"
            || lower.starts_with("sequencediagram ")
            || lower.starts_with("zenuml ")
        {
            continue;
        }
        if lower.starts_with("title ") {
            parser.title = Some(line["title ".len()..].trim().trim_matches('"').to_string());
            continue;
        }
        if lower.starts_with("autonumber")
            || lower.starts_with("activate ")
            || lower.starts_with("deactivate ")
            || lower.starts_with("loop")
            || lower.starts_with("alt ")
            || lower == "alt"
            || lower.starts_with("else")
            || lower.starts_with("opt ")
            || lower == "opt"
            || lower == "par"
            || lower.starts_with("par ")
            || lower.starts_with("and ")
            || lower.starts_with("critical")
            || lower.starts_with("break")
            || lower.starts_with("rect ")
            || lower.starts_with("box ")
            || lower == "end"
            || lower.starts_with("destroy ")
            || lower.starts_with("link ")
            || lower.starts_with("links ")
            || lower.starts_with("properties ")
            || lower.starts_with("details")
            || lower.starts_with("create ")
            || lower.starts_with("acc")
        {
            continue;
        }
        if lower.starts_with("participant ") || lower.starts_with("actor ") {
            let rest = line
                .split_once(' ')
                .map(|(_, rest)| rest.trim())
                .unwrap_or("");
            if let Some((id, label)) = rest.split_once(" as ") {
                parser.actor(id.trim(), Some(label.trim()));
            } else {
                parser.actor(rest, None);
            }
            continue;
        }
        if parse_note_line(line, &mut parser) {
            continue;
        }
        if parse_message_line(line, &mut parser) {
            continue;
        }
        // zenuml 的注释 `//` 等：忽略
    }
    if parser.actors.is_empty() || parser.items.is_empty() {
        return None;
    }
    Some(Sequence {
        title: parser.title,
        actors: parser.actors,
        items: parser.items,
    })
}

const PAD: f32 = 16.0;
const GAP: f32 = 24.0;
const ACTOR_H: f32 = 30.0;
const MSG_H: f32 = 46.0;
const NOTE_H: f32 = 52.0;

struct SeqLayout {
    width: f32,
    height: f32,
    cols: Vec<(f32, f32)>, // (center_x, width)
    rows: Vec<f32>,        // 每个 item 的顶部 y
}

fn layout(seq: &Sequence) -> SeqLayout {
    let widths: Vec<f32> = seq
        .actors
        .iter()
        .map(|actor| super::kit::measure(actor, 36.0, 96.0, 200.0))
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + GAP * (seq.actors.len().saturating_sub(1) as f32);
    let mut cols = Vec::new();
    let mut x = PAD;
    for width in &widths {
        cols.push((x + width / 2.0, *width));
        x += width + GAP;
    }
    let mut rows = Vec::new();
    let mut y = PAD + ACTOR_H + 18.0;
    for item in &seq.items {
        rows.push(y);
        y += match item {
            SeqItem::Message { .. } => MSG_H,
            SeqItem::Note { .. } => NOTE_H,
        };
    }
    let height = y + 10.0 + ACTOR_H + PAD;
    SeqLayout {
        width: total + PAD * 2.0,
        height,
        cols,
        rows,
    }
}

fn hline(cx_from: f32, cx_to: f32, y: f32, dashed: bool, skin: &Skin) -> Vec<Div> {
    let start = cx_from.min(cx_to);
    let end = cx_from.max(cx_to);
    let mut out = Vec::new();
    if dashed {
        let mut t = start;
        while t < end {
            let width = (end - t).min(6.0);
            out.push(
                div()
                    .absolute()
                    .left(px(t))
                    .top(px(y - 0.75))
                    .w(px(width.max(1.0)))
                    .h(px(1.5))
                    .bg(skin.muted_fg),
            );
            t += 10.0;
        }
    } else {
        out.push(
            div()
                .absolute()
                .left(px(start))
                .top(px(y - 0.75))
                .w(px((end - start).max(1.0)))
                .h(px(1.5))
                .bg(skin.muted_fg),
        );
    }
    out
}

pub fn render_sequence(seq: &Sequence, cx: &App) -> Div {
    let skin = Skin::new(cx);
    let layout = layout(seq);
    let mut root = div()
        .relative()
        .w(px(layout.width))
        .h(px(layout.height))
        .rounded_md()
        .bg(skin.panel)
        .border_1()
        .border_color(skin.frame_border);

    // 参与者框与生命线
    for (ix, actor) in seq.actors.iter().enumerate() {
        let (center, width) = layout.cols[ix];
        let label = truncate(actor, 20);
        for (top, y) in [(true, PAD), (false, layout.height - PAD - ACTOR_H)] {
            root = root.child(
                div()
                    .absolute()
                    .left(px(center - width / 2.0))
                    .top(px(y))
                    .w(px(width))
                    .h(px(ACTOR_H))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .bg(skin.card)
                    .border_1()
                    .border_color(skin.actor_border)
                    .text_sm()
                    .text_color(skin.fg)
                    .child(SharedString::from(label.clone())),
            );
            let _ = top;
        }
        root = root.child(
            div()
                .absolute()
                .left(px(center - 0.5))
                .top(px(PAD + ACTOR_H / 2.0))
                .w(px(1.0))
                .h(px((layout.height - PAD * 2.0 - ACTOR_H).max(1.0)))
                .bg(skin.actor_border),
        );
    }

    for (ix, item) in seq.items.iter().enumerate() {
        let y = layout.rows[ix];
        match item {
            SeqItem::Message {
                from,
                to,
                text,
                dashed,
            } => {
                let from_cx = layout.cols[*from].0;
                let to_cx = layout.cols[*to].0;
                let mid_y = y + 22.0;
                if from == to {
                    root = root.child(
                        div()
                            .absolute()
                            .left(px(from_cx))
                            .top(px(mid_y - 8.0))
                            .w(px(30.0))
                            .h(px(16.0))
                            .border_1()
                            .border_color(skin.muted_fg)
                            .rounded_sm(),
                    );
                    root = root.child(
                        div()
                            .absolute()
                            .left(px(from_cx + 20.0))
                            .top(px(mid_y - 6.0))
                            .text_size(px(10.))
                            .text_color(skin.muted_fg)
                            .child("◀"),
                    );
                } else {
                    for line in hline(from_cx, to_cx, mid_y, *dashed, &skin) {
                        root = root.child(line);
                    }
                    let (glyph, gx) = if to_cx > from_cx {
                        ("▶", to_cx - 8.0)
                    } else {
                        ("◀", to_cx + 1.0)
                    };
                    root = root.child(
                        div()
                            .absolute()
                            .left(px(gx))
                            .top(px(mid_y - 6.0))
                            .text_size(px(10.))
                            .text_color(skin.muted_fg)
                            .child(glyph),
                    );
                }
                if !text.is_empty() {
                    let label = truncate(text, 44);
                    let width = super::kit::measure(&label, 10.0, 24.0, 420.0);
                    let center_x = if from == to {
                        from_cx + 44.0
                    } else {
                        (from_cx + to_cx) / 2.0
                    };
                    root = root.child(
                        div()
                            .absolute()
                            .left(px((center_x - width / 2.0).max(4.0)))
                            .top(px(mid_y - 26.0))
                            .w(px(width))
                            .flex()
                            .justify_center()
                            .px_1()
                            .rounded_sm()
                            .bg(skin.panel)
                            .text_xs()
                            .text_color(skin.fg)
                            .child(SharedString::from(label)),
                    );
                }
            }
            SeqItem::Note { over, text } => {
                let first = *over.iter().min().unwrap_or(&0);
                let last = *over.iter().max().unwrap_or(&0);
                let left = (layout.cols[first].0 - layout.cols[first].1 / 2.0).max(PAD);
                let right =
                    (layout.cols[last].0 + layout.cols[last].1 / 2.0).min(layout.width - PAD);
                root = root.child(
                    div()
                        .absolute()
                        .left(px(left))
                        .top(px(y + 4.0))
                        .w(px((right - left).max(80.0)))
                        .h(px(NOTE_H - 12.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .px_2()
                        .rounded_md()
                        .bg(skin.note_bg)
                        .border_1()
                        .border_color(skin.note_border)
                        .text_xs()
                        .text_color(skin.fg)
                        .child(SharedString::from(truncate(text, 70))),
                );
            }
        }
    }

    super::kit::frame(seq.title.as_deref(), &skin, root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sequence_messages_participants_and_notes() {
        let src = "sequenceDiagram\n    participant A as 用户\n    actor B\n    A->>B: 请求\n    B-->>A: 响应\n    Note over A,B: 说明\n";
        let seq = parse_sequence(src).expect("sequence");
        assert_eq!(seq.actors, vec!["用户", "B"]);
        assert_eq!(seq.items.len(), 3);
        assert!(matches!(
            &seq.items[1],
            SeqItem::Message { dashed: true, .. }
        ));
        assert!(matches!(&seq.items[2], SeqItem::Note { .. }));
    }

    #[test]
    fn parses_zenuml_style_messages() {
        let src = "zenuml\n    A->B: hello\n    B->A: world\n";
        let seq = parse_sequence(src).expect("zenuml");
        assert_eq!(seq.actors.len(), 2);
        assert_eq!(seq.items.len(), 2);
    }
}
