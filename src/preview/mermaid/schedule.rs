//! 规划 / 流程类图：gantt、journey、timeline、gitGraph、packet、kanban、block。

use std::collections::HashMap;

use gpui_kit::prelude::*;
use gpui_kit::{App, Div, FontWeight, div, px};

use super::kit::{Skin, truncate};

fn unquote(text: &str) -> String {
    let text = text.trim();
    text.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| text.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(text)
        .trim()
        .to_string()
}

/// 从 `id["label"]` / `id(label)` / 纯文本中取显示文本。
fn bracket_label(line: &str) -> String {
    for (open, close) in [("[", "]"), ("(", ")"), ("{", "}")] {
        if let Some(start) = line.find(open)
            && let Some(end) = line[start + 1..].find(close)
        {
            let text = unquote(&line[start + 1..start + 1 + end]);
            if !text.is_empty() {
                return text;
            }
        }
    }
    unquote(line)
}

/// 去掉 `@{ ... }` 元数据块。
fn strip_meta(line: &str) -> (String, Option<String>) {
    if let Some(pos) = line.find("@{") {
        let head = line[..pos].trim().to_string();
        let meta = line[pos + 2..]
            .trim_end()
            .trim_end_matches('}')
            .trim()
            .to_string();
        (head, (!meta.is_empty()).then_some(meta))
    } else {
        (line.trim().to_string(), None)
    }
}

// ---------------------------------------------------------------------------
// gantt
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct GanttTask {
    pub name: String,
    pub start: f32,
    pub duration: f32,
    pub done: bool,
    pub active: bool,
    pub crit: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GanttSection {
    pub name: String,
    pub tasks: Vec<GanttTask>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gantt {
    pub title: Option<String>,
    pub sections: Vec<GanttSection>,
}

fn days_from_civil(y: i32, m: u32, d: u32) -> f32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u32;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146097 + doe as i32 - 719468) as f32
}

fn parse_date(text: &str) -> Option<f32> {
    let parts: Vec<&str> = text.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i32 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    let d: u32 = parts[2].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

fn parse_duration(text: &str) -> Option<f32> {
    let text = text.trim();
    let unit = text.chars().last()?.to_ascii_lowercase();
    let number: f32 = text[..text.len() - unit.len_utf8()].trim().parse().ok()?;
    match unit {
        'd' => Some(number),
        'w' => Some(number * 7.0),
        'h' => Some(number / 24.0),
        'm' => Some(number / 1440.0),
        _ => None,
    }
}

/// 解析任务定义：`名称 : tags, id, start, duration`。
fn parse_gantt_task(name: String, spec: &str) -> GanttTask {
    let mut done = false;
    let mut active = false;
    let mut crit = false;
    let mut milestone = false;
    let mut duration = 1.0f32;
    let mut start_date: Option<f32> = None;
    let mut after: Option<String> = None;
    let mut id: Option<String> = None;
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        match part.to_ascii_lowercase().as_str() {
            "done" => {
                done = true;
                continue;
            }
            "active" => {
                active = true;
                continue;
            }
            "crit" => {
                crit = true;
                continue;
            }
            "milestone" => {
                milestone = true;
                continue;
            }
            _ => {}
        }
        if let Some(rest) = part.to_ascii_lowercase().strip_prefix("after ") {
            after = Some(rest.trim().to_string());
            continue;
        }
        if let Some(days) = parse_duration(part) {
            duration = days;
            continue;
        }
        if let Some(day) = parse_date(part) {
            start_date = Some(day);
            continue;
        }
        if id.is_none() {
            id = Some(part.to_string());
        }
    }
    if milestone {
        duration = 0.0;
    }
    // 简单的开始时间占位：具体计算在 parse_gantt 内完成
    let _ = (start_date, after, id);
    GanttTask {
        name,
        start: 0.0,
        duration,
        done,
        active,
        crit,
    }
}

pub fn parse_gantt(source: &str) -> Option<Gantt> {
    let mut title = None;
    let mut sections: Vec<GanttSection> = Vec::new();
    let mut pending: Vec<(String, String, usize)> = Vec::new(); // (name, spec, section_ix)
    let mut saw_header = false;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("gantt") {
                saw_header = true;
            }
            continue;
        }
        if lower.starts_with("title ") {
            title = Some(line["title ".len()..].trim().to_string());
            continue;
        }
        if lower.starts_with("section ") {
            sections.push(GanttSection {
                name: line["section ".len()..].trim().to_string(),
                tasks: Vec::new(),
            });
            continue;
        }
        if lower.starts_with("dateformat")
            || lower.starts_with("axisformat")
            || lower.starts_with("excludes")
            || lower.starts_with("todaymarker")
            || lower.starts_with("tickinterval")
            || lower.starts_with("displaymode")
            || lower.starts_with("weekday")
            || lower.starts_with("acc")
        {
            continue;
        }
        if let Some((name, spec)) = line.split_once(':') {
            let name = name.trim().to_string();
            let spec = spec.trim().to_string();
            let section_ix = if sections.is_empty() {
                sections.push(GanttSection {
                    name: String::new(),
                    tasks: Vec::new(),
                });
                0
            } else {
                sections.len() - 1
            };
            pending.push((name, spec, section_ix));
        }
    }
    if pending.is_empty() {
        return None;
    }
    // 计算开始时间：支持日期、after id，否则接在前一任务之后
    let mut ends: HashMap<String, f32> = HashMap::new();
    let mut last_end = 0.0f32;
    let mut section_last: Vec<f32> = vec![0.0; sections.len()];
    for (name, spec, section_ix) in pending {
        let mut task = parse_gantt_task(name, &spec);
        // 重新提取开始条件
        let mut start = section_last[section_ix];
        for part in spec.split(',') {
            let part = part.trim();
            let lower = part.to_ascii_lowercase();
            if let Some(rest) = lower.strip_prefix("after ") {
                if let Some(&end) = ends.get(rest.trim()) {
                    start = end;
                }
            } else if let Some(day) = parse_date(part) {
                start = day;
            } else if !part.is_empty() {
                let _ = part;
            }
        }
        // id 记录（首个非状态 / 非日期 / 非时长字段）
        let mut id: Option<String> = None;
        for part in spec.split(',') {
            let part = part.trim();
            let lower = part.to_ascii_lowercase();
            if part.is_empty()
                || matches!(lower.as_str(), "done" | "active" | "crit" | "milestone")
                || lower.starts_with("after ")
                || parse_duration(part).is_some()
                || parse_date(part).is_some()
            {
                continue;
            }
            if id.is_none() {
                id = Some(part.to_string());
            }
        }
        if task.duration == 0.0 {
            task.start = start;
            if let Some(id) = &id {
                ends.insert(id.clone(), start);
            }
        } else {
            task.start = start;
            let end = start + task.duration;
            last_end = last_end.max(end);
            section_last[section_ix] = end;
            if let Some(id) = &id {
                ends.insert(id.clone(), end);
            }
        }
        let _ = last_end;
        sections[section_ix].tasks.push(task);
    }
    Some(Gantt { title, sections })
}

fn render_gantt(gantt: &Gantt, skin: &Skin) -> Div {
    let min = gantt
        .sections
        .iter()
        .flat_map(|section| section.tasks.iter())
        .map(|task| task.start)
        .fold(f32::INFINITY, f32::min);
    let max = gantt
        .sections
        .iter()
        .flat_map(|section| section.tasks.iter())
        .map(|task| task.start + task.duration.max(0.5))
        .fold(f32::NEG_INFINITY, f32::max);
    let min = if min.is_finite() { min } else { 0.0 };
    let max = if max.is_finite() { max } else { 1.0 };
    let span = (max - min).max(1.0);
    const TRACK: f32 = 480.0;

    let mut body = div().flex().flex_col().gap_1().w(px(680.));
    for section in &gantt.sections {
        if !section.name.is_empty() {
            body = body.child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.fg)
                    .pt_1()
                    .child(section.name.clone()),
            );
        }
        for task in &section.tasks {
            let x = ((task.start - min) / span * TRACK).max(0.0);
            let width = (task.duration / span * TRACK).max(4.0);
            let (fill, stroke) = if task.done {
                (skin.task_done, skin.task_done_border)
            } else if task.active {
                (skin.task_active, skin.task_border)
            } else if task.crit {
                (skin.danger, skin.task_crit_border)
            } else {
                (skin.task_bg, skin.task_border)
            };
            let bar = div()
                .w(px(TRACK))
                .h(px(18.))
                .relative()
                .rounded_sm()
                .bg(skin.track)
                .child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(2.))
                        .w(px(width))
                        .h(px(14.))
                        .rounded_sm()
                        .bg(fill)
                        .border_1()
                        .border_color(stroke),
                )
                .child(
                    div()
                        .absolute()
                        .left(px((x + width + 6.0).min(TRACK - 42.0)))
                        .top(px(1.))
                        .text_xs()
                        .text_color(skin.muted_fg)
                        .child(format!("{}d", task.duration.round() as i32)),
                );
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(160.))
                            .text_xs()
                            .text_color(skin.fg)
                            .child(truncate(&task.name, 20)),
                    )
                    .child(bar),
            );
        }
    }
    super::kit::frame(gantt.title.as_deref(), skin, body)
}

// ---------------------------------------------------------------------------
// journey
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JourneyTask {
    pub name: String,
    pub score: u8,
    pub actors: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JourneySection {
    pub name: String,
    pub tasks: Vec<JourneyTask>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Journey {
    pub title: Option<String>,
    pub sections: Vec<JourneySection>,
}

pub fn parse_journey(source: &str) -> Option<Journey> {
    let mut title = None;
    let mut sections: Vec<JourneySection> = Vec::new();
    let mut saw_header = false;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("journey") {
                saw_header = true;
            }
            continue;
        }
        if lower.starts_with("title ") {
            title = Some(line["title ".len()..].trim().to_string());
            continue;
        }
        if lower.starts_with("section ") {
            sections.push(JourneySection {
                name: line["section ".len()..].trim().to_string(),
                tasks: Vec::new(),
            });
            continue;
        }
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() >= 2 {
            let name = parts[0].trim().to_string();
            let score = parts[1].trim().parse::<u8>().unwrap_or(3).clamp(1, 5);
            let actors = parts
                .get(2)
                .map(|rest| {
                    rest.split(',')
                        .map(|actor| actor.trim().to_string())
                        .filter(|actor| !actor.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            if sections.is_empty() {
                sections.push(JourneySection {
                    name: String::new(),
                    tasks: Vec::new(),
                });
            }
            if let Some(section) = sections.last_mut() {
                section.tasks.push(JourneyTask {
                    name,
                    score,
                    actors,
                });
            }
        }
    }
    if sections.iter().all(|section| section.tasks.is_empty()) {
        return None;
    }
    Some(Journey { title, sections })
}

fn render_journey(journey: &Journey, skin: &Skin) -> Div {
    let mut body = div().flex().flex_col().gap_2().w(px(680.));
    for (section_ix, section) in journey.sections.iter().enumerate() {
        if !section.name.is_empty() {
            body = body.child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.fg)
                    .child(section.name.clone()),
            );
        }
        let mut row = div().flex().flex_wrap().gap_2();
        for task in &section.tasks {
            let mut dots = div().flex().items_center().gap_0p5();
            for i in 1..=5u8 {
                let color = if i <= task.score {
                    skin.fg
                } else {
                    skin.frame_border
                };
                dots = dots.child(div().w(px(8.)).h(px(8.)).rounded_full().bg(color));
            }
            let mut card = div()
                .flex()
                .flex_col()
                .gap_1()
                .w(px(150.))
                .p_2()
                .rounded_md()
                .bg(skin.journey_color(section_ix))
                .border_1()
                .border_color(skin.frame_border)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(skin.fg)
                        .child(truncate(&task.name, 18)),
                )
                .child(dots);
            if !task.actors.is_empty() {
                card = card.child(
                    div()
                        .text_xs()
                        .text_color(skin.muted_fg)
                        .child(truncate(&task.actors.join("、"), 20)),
                );
            }
            row = row.child(card);
        }
        body = body.child(row);
    }
    super::kit::frame(journey.title.as_deref(), skin, body)
}

// ---------------------------------------------------------------------------
// timeline
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineEntry {
    pub section: Option<String>,
    pub period: String,
    pub events: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timeline {
    pub title: Option<String>,
    pub entries: Vec<TimelineEntry>,
}

pub fn parse_timeline(source: &str) -> Option<Timeline> {
    let mut title = None;
    let mut entries: Vec<TimelineEntry> = Vec::new();
    let mut section: Option<String> = None;
    let mut saw_header = false;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("timeline") {
                saw_header = true;
            }
            continue;
        }
        if lower.starts_with("title ") {
            title = Some(line["title ".len()..].trim().to_string());
            continue;
        }
        if lower.starts_with("section ") {
            section = Some(line["section ".len()..].trim().to_string());
            continue;
        }
        if let Some((period, rest)) = line.split_once(':') {
            let events: Vec<String> = rest
                .split(':')
                .map(|event| event.trim().to_string())
                .filter(|event| !event.is_empty())
                .collect();
            entries.push(TimelineEntry {
                section: section.clone(),
                period: period.trim().to_string(),
                events,
            });
        } else if let Some(last) = entries.last_mut() {
            last.events.push(line.to_string());
        }
    }
    if entries.is_empty() {
        return None;
    }
    Some(Timeline { title, entries })
}

fn render_timeline(timeline: &Timeline, skin: &Skin) -> Div {
    let mut body = div().flex().flex_col().gap_2().w(px(680.));
    let mut current_section: Option<String> = None;
    let mut section_ix = 0usize;
    for entry in &timeline.entries {
        if entry.section != current_section {
            if current_section.is_some() {
                section_ix += 1;
            }
            current_section = entry.section.clone();
            if let Some(section) = &current_section {
                body = body.child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(skin.fg)
                        .child(section.clone()),
                );
            }
        }
        let mut events = div().flex().flex_wrap().gap_1();
        for event in &entry.events {
            events = events.child(
                div()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(skin.panel)
                    .border_1()
                    .border_color(skin.frame_border)
                    .text_xs()
                    .text_color(skin.fg)
                    .child(truncate(event, 30)),
            );
        }
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(110.))
                        .flex_shrink_0()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(skin.fill(section_ix))
                        .border_1()
                        .border_color(skin.frame_border)
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(skin.fg)
                        .child(truncate(&entry.period, 14)),
                )
                .child(events),
        );
    }
    super::kit::frame(timeline.title.as_deref(), skin, body)
}

// ---------------------------------------------------------------------------
// gitGraph
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitCommit {
    pub id: String,
    pub msg: String,
    pub branch: usize,
    pub parents: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitGraph {
    pub branches: Vec<String>,
    pub commits: Vec<GitCommit>,
}

fn git_option(spec: &str, key: &str) -> Option<String> {
    let lower = spec.to_ascii_lowercase();
    let pos = lower.find(key)?;
    let rest = spec[pos + key.len()..].trim_start();
    let rest = rest.strip_prefix(':').unwrap_or(rest).trim_start();
    if let Some(stripped) = rest.strip_prefix('"') {
        let end = stripped.find('"').unwrap_or(stripped.len());
        Some(stripped[..end].to_string())
    } else {
        Some(rest.split_whitespace().next().unwrap_or("").to_string())
    }
}

fn git_commit(
    commits: &mut Vec<GitCommit>,
    spec: &str,
    branch: usize,
    parents: Vec<usize>,
    fallback_msg: &str,
) {
    let id = git_option(spec, "id")
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| format!("c{}", commits.len() + 1));
    let msg = git_option(spec, "msg")
        .or_else(|| git_option(spec, "tag"))
        .filter(|msg| !msg.is_empty())
        .unwrap_or_else(|| fallback_msg.to_string());
    commits.push(GitCommit {
        id,
        msg,
        branch,
        parents,
    });
}

pub fn parse_gitgraph(source: &str) -> Option<GitGraph> {
    let mut branches: Vec<String> = Vec::new();
    let mut branch_index: HashMap<String, usize> = HashMap::new();
    let mut heads: Vec<Option<usize>> = Vec::new();
    let mut commits: Vec<GitCommit> = Vec::new();
    let mut current: usize = 0;
    let mut saw_header = false;

    let ensure_branch = |name: &str,
                         branches: &mut Vec<String>,
                         branch_index: &mut HashMap<String, usize>,
                         heads: &mut Vec<Option<usize>>|
     -> usize {
        if let Some(&ix) = branch_index.get(name) {
            return ix;
        }
        let ix = branches.len();
        branches.push(name.to_string());
        branch_index.insert(name.to_string(), ix);
        heads.push(None);
        ix
    };

    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("gitgraph") {
                saw_header = true;
                if branches.is_empty() {
                    ensure_branch("main", &mut branches, &mut branch_index, &mut heads);
                }
            }
            continue;
        }
        if lower.starts_with("acc")
            || lower.starts_with("title ")
            || lower.starts_with("options")
            || lower.starts_with("config")
        {
            continue;
        }
        if let Some(rest) = line.strip_prefix("branch ") {
            let name = rest.split_whitespace().next().unwrap_or("").to_string();
            if !name.is_empty() {
                let ix = ensure_branch(&name, &mut branches, &mut branch_index, &mut heads);
                if heads[ix].is_none() {
                    heads[ix] = heads.get(current).copied().flatten();
                }
            }
            continue;
        }
        if lower.starts_with("checkout ") || lower.starts_with("switch ") {
            let name = line.split_whitespace().nth(1).unwrap_or("");
            if let Some(&ix) = branch_index.get(name) {
                current = ix;
            }
            continue;
        }
        if let Some(spec) = line.strip_prefix("commit") {
            let parents = heads[current].into_iter().collect();
            let ix = commits.len();
            git_commit(&mut commits, spec, current, parents, "");
            heads[current] = Some(ix);
            continue;
        }
        if let Some(spec) = line.strip_prefix("merge ") {
            let name = spec.split_whitespace().next().unwrap_or("");
            let other = branch_index.get(name).copied();
            let mut parents: Vec<usize> = heads[current].into_iter().collect();
            if let Some(other) = other
                && let Some(&head) = heads.get(other)
                && let Some(head) = head
                && !parents.contains(&head)
            {
                parents.push(head);
            }
            let ix = commits.len();
            git_commit(
                &mut commits,
                spec,
                current,
                parents,
                &format!("merge {name}"),
            );
            heads[current] = Some(ix);
            continue;
        }
        if let Some(spec) = line.strip_prefix("cherry-pick ") {
            let id = git_option(spec, "id").unwrap_or_default();
            let msg = commits
                .iter()
                .find(|commit| commit.id == id)
                .map(|commit| commit.msg.clone())
                .unwrap_or_default();
            let parents = heads[current].into_iter().collect();
            let ix = commits.len();
            git_commit(&mut commits, spec, current, parents, &msg);
            heads[current] = Some(ix);
        }
    }
    if commits.is_empty() {
        return None;
    }
    Some(GitGraph { branches, commits })
}

fn render_gitgraph(graph: &GitGraph, skin: &Skin) -> Div {
    const LANE: f32 = 64.0;
    const ROW: f32 = 30.0;
    const TOP: f32 = 28.0;
    let lanes_width = 24.0 + graph.branches.len() as f32 * LANE;
    let max_msg = graph
        .commits
        .iter()
        .map(|commit| format!("{} {}", commit.id, commit.msg))
        .map(|text| text.chars().count())
        .max()
        .unwrap_or(8);
    let label_width = (max_msg as f32 * 7.5).clamp(120.0, 260.0);
    let width = lanes_width + label_width + 16.0;
    let height = TOP + graph.commits.len() as f32 * ROW + 10.0;
    let lane_x = |branch: usize| 24.0 + branch as f32 * LANE;
    let row_y = |commit: usize| TOP + commit as f32 * ROW;

    let mut root = div()
        .relative()
        .w(px(width))
        .h(px(height))
        .rounded_md()
        .bg(skin.panel)
        .border_1()
        .border_color(skin.frame_border);

    // 分支名
    for (ix, branch) in graph.branches.iter().enumerate() {
        root = root.child(
            div()
                .absolute()
                .left(px(lane_x(ix) - 16.0))
                .top(px(6.))
                .w(px(52.))
                .flex()
                .justify_center()
                .text_xs()
                .text_color(skin.git_color(ix))
                .child(truncate(branch, 8)),
        );
    }

    // 连线
    for (ix, commit) in graph.commits.iter().enumerate() {
        let cx = lane_x(commit.branch);
        let cy = row_y(ix);
        for &parent in &commit.parents {
            let Some(parent_commit) = graph.commits.get(parent) else {
                continue;
            };
            let parent_x = lane_x(parent_commit.branch);
            let py = row_y(parent);
            let color = skin.git_color(parent_commit.branch);
            if parent_commit.branch == commit.branch {
                root = root.child(
                    div()
                        .absolute()
                        .left(px(cx - 0.75))
                        .top(px(py))
                        .w(px(1.5))
                        .h(px((cy - py).max(1.0)))
                        .bg(color),
                );
            } else {
                // 分支分叉：从父提交的列垂直到当前提交行，再横向接入
                root = root.child(
                    div()
                        .absolute()
                        .left(px(parent_x - 0.75))
                        .top(px(py))
                        .w(px(1.5))
                        .h(px((cy - py).max(1.0)))
                        .bg(color),
                );
                let left = parent_x.min(cx);
                root = root.child(
                    div()
                        .absolute()
                        .left(px(left))
                        .top(px(cy - 0.75))
                        .w(px((parent_x - cx).abs().max(1.0)))
                        .h(px(1.5))
                        .bg(color),
                );
            }
        }
    }

    // 提交点与标签
    for (ix, commit) in graph.commits.iter().enumerate() {
        let cx = lane_x(commit.branch);
        let cy = row_y(ix);
        root = root.child(
            div()
                .absolute()
                .left(px(cx - 5.0))
                .top(px(cy - 5.0))
                .w(px(10.))
                .h(px(10.))
                .rounded_full()
                .bg(skin.git_color(commit.branch))
                .border_1()
                .border_color(skin.frame_border),
        );
        let label = if commit.msg.is_empty() {
            commit.id.clone()
        } else {
            format!("{} {}", commit.id, commit.msg)
        };
        root = root.child(
            div()
                .absolute()
                .left(px(lanes_width + 4.0))
                .top(px(cy - 8.0))
                .text_xs()
                .text_color(skin.muted_fg)
                .child(truncate(&label, 34)),
        );
    }
    div().w_full().flex().justify_center().child(root)
}

// ---------------------------------------------------------------------------
// packet-beta
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PacketField {
    pub start: u32,
    pub end: u32,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub title: Option<String>,
    pub fields: Vec<PacketField>,
}

pub fn parse_packet(source: &str) -> Option<Packet> {
    let mut title = None;
    let mut fields = Vec::new();
    let mut saw_header = false;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("packet") {
                saw_header = true;
            }
            continue;
        }
        if lower.starts_with("title ") {
            title = Some(line["title ".len()..].trim().to_string());
            continue;
        }
        if lower.starts_with("acc") {
            continue;
        }
        let Some((range, label)) = line.split_once(':') else {
            continue;
        };
        let range = range.trim();
        let parsed = match range.split_once('-') {
            Some((a, b)) => a
                .trim()
                .parse::<u32>()
                .ok()
                .zip(b.trim().parse::<u32>().ok()),
            None => range
                .trim()
                .trim_start_matches('+')
                .parse::<u32>()
                .ok()
                .map(|bit| (bit, bit)),
        };
        let Some((start, end)) = parsed else {
            continue;
        };
        let label = unquote(label);
        fields.push(PacketField { start, end, label });
    }
    if fields.is_empty() {
        return None;
    }
    Some(Packet { title, fields })
}

fn render_packet(packet: &Packet, skin: &Skin) -> Div {
    const CELL: f32 = 20.0;
    const COLS: u32 = 32;
    let max_bit = packet
        .fields
        .iter()
        .map(|field| field.end + 1)
        .max()
        .unwrap_or(COLS)
        .max(1);
    let rows = max_bit.div_ceil(COLS);
    let mut grid = div().flex().flex_col().gap_1();
    for row in 0..rows {
        let row_start = row * COLS;
        let row_end = row_start + COLS;
        let mut row_el = div().relative().w(px(COLS as f32 * CELL)).h(px(42.));
        for (ix, field) in packet.fields.iter().enumerate() {
            let start = field.start.max(row_start);
            let end = (field.end + 1).min(row_end);
            if start >= end {
                continue;
            }
            let left = (start - row_start) as f32 * CELL;
            let width = (end - start) as f32 * CELL;
            let color = skin.fill(ix);
            let label = if width >= 34.0 {
                truncate(&field.label, ((width - 6.0) / 8.0) as usize)
            } else {
                String::new()
            };
            let mut cell = div()
                .absolute()
                .left(px(left))
                .top(px(0.))
                .w(px(width))
                .h(px(42.))
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(skin.frame_border)
                .bg(color);
            if !label.is_empty() {
                cell = cell.child(div().text_xs().text_color(skin.fg).child(label));
            }
            row_el = row_el.child(cell);
        }
        grid = grid.child(row_el);
    }
    let mut legend = div().flex().flex_wrap().gap_1().pt_1();
    for field in &packet.fields {
        let range = if field.start == field.end {
            format!("{}", field.start)
        } else {
            format!("{}-{}", field.start, field.end)
        };
        legend = legend.child(super::kit::chip(format!("{range} {}", field.label), skin));
    }
    super::kit::frame(
        packet.title.as_deref(),
        skin,
        div().flex().flex_col().child(grid).child(legend),
    )
}

// ---------------------------------------------------------------------------
// kanban
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KanbanCard {
    pub text: String,
    pub meta: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KanbanColumn {
    pub title: String,
    pub cards: Vec<KanbanCard>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kanban {
    pub columns: Vec<KanbanColumn>,
}

pub fn parse_kanban(source: &str) -> Option<Kanban> {
    let mut columns: Vec<KanbanColumn> = Vec::new();
    let mut saw_header = false;
    let mut column_indent: Option<usize> = None;
    for raw in source.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("kanban") {
                saw_header = true;
            }
            continue;
        }
        if lower.starts_with("acc") {
            continue;
        }
        let indent = raw.chars().take_while(|c| c.is_whitespace()).count();
        let (head, meta) = strip_meta(trimmed);
        let label = bracket_label(&head);
        if label.is_empty() {
            continue;
        }
        match column_indent {
            None => {
                column_indent = Some(indent);
                columns.push(KanbanColumn {
                    title: label,
                    cards: Vec::new(),
                });
            }
            Some(c) if indent <= c => {
                columns.push(KanbanColumn {
                    title: label,
                    cards: Vec::new(),
                });
            }
            Some(_) => {
                if let Some(column) = columns.last_mut() {
                    column.cards.push(KanbanCard { text: label, meta });
                }
            }
        }
    }
    if columns.is_empty() {
        return None;
    }
    Some(Kanban { columns })
}

fn render_kanban(kanban: &Kanban, skin: &Skin) -> Div {
    let mut row = div().flex().items_start().gap_3();
    for column in &kanban.columns {
        let mut col = div()
            .flex()
            .flex_col()
            .gap_2()
            .w(px(200.))
            .p_2()
            .rounded_md()
            .bg(skin.panel)
            .border_1()
            .border_color(skin.frame_border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(skin.fg)
                            .child(truncate(&column.title, 18)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(skin.muted_fg)
                            .child(format!("{}", column.cards.len())),
                    ),
            );
        for card in &column.cards {
            let mut card_el = div()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .rounded_md()
                .bg(skin.card)
                .border_1()
                .border_color(skin.border)
                .text_xs()
                .text_color(skin.fg)
                .child(truncate(&card.text, 24));
            if let Some(meta) = &card.meta {
                card_el = card_el.child(
                    div()
                        .text_xs()
                        .text_color(skin.muted_fg)
                        .child(truncate(meta, 24)),
                );
            }
            col = col.child(card_el);
        }
        row = row.child(col);
    }
    div().w_full().flex().justify_center().child(row)
}

// ---------------------------------------------------------------------------
// block-beta
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockItem {
    pub label: String,
    pub empty: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub columns: usize,
    pub items: Vec<BlockItem>,
    pub edges: Vec<(String, String)>,
}

/// 拆分同一行里的多个块定义（括号 / 引号内的空白不拆）。
fn split_block_defs(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    for ch in line.chars() {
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
                '(' | '[' | '{' => {
                    depth += 1;
                    current.push(ch);
                }
                ')' | ']' | '}' => {
                    depth = depth.saturating_sub(1);
                    current.push(ch);
                }
                c if c.is_whitespace() && depth == 0 => {
                    if !current.trim().is_empty() {
                        out.push(current.trim().to_string());
                    }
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

pub fn parse_block(source: &str) -> Option<Block> {
    let mut columns = 0usize;
    let mut items = Vec::new();
    let mut edges = Vec::new();
    let mut saw_header = false;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !saw_header {
            if lower.starts_with("block") {
                saw_header = true;
            }
            continue;
        }
        if lower.starts_with("columns ") {
            if let Some(count) = lower
                .split_whitespace()
                .nth(1)
                .and_then(|n| n.parse::<usize>().ok())
            {
                columns = count.max(1);
            }
            continue;
        }
        if lower.starts_with("block:")
            || lower == "end"
            || lower.starts_with("classdef")
            || lower.starts_with("class ")
            || lower.starts_with("style ")
            || lower.starts_with("acc")
        {
            continue;
        }
        if lower == "space" || lower.starts_with("space:") || lower.starts_with("space ") {
            items.push(BlockItem {
                label: String::new(),
                empty: true,
            });
            continue;
        }
        // 连线：`A --> B` 或 `A -- "label" --> B`
        if let Some(pos) = line.find("-->") {
            let from = line[..pos]
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            let to = line[pos + 3..]
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !from.is_empty() && !to.is_empty() {
                edges.push((from, to));
            }
            continue;
        }
        let (head, _) = strip_meta(line);
        let head = head.split(':').next().unwrap_or(&head).trim();
        for def in split_block_defs(head) {
            if def.is_empty() {
                continue;
            }
            // `id["label"]` / `id("label")` / `id`
            let label = if def.contains('[') || def.contains('(') {
                bracket_label(&def)
            } else {
                unquote(&def)
            };
            items.push(BlockItem {
                label,
                empty: false,
            });
        }
    }
    if items.is_empty() {
        return None;
    }
    let col_count = if columns == 0 { 4 } else { columns };
    Some(Block {
        columns: col_count,
        items,
        edges,
    })
}

fn render_block(block: &Block, skin: &Skin) -> Div {
    let mut grid = div().flex().flex_col().gap_2().w(px(680.));
    for (chunk_ix, chunk) in block.items.chunks(block.columns).enumerate() {
        let mut row = div().flex().gap_2();
        for (ix, item) in chunk.iter().enumerate() {
            if item.empty {
                row = row.child(div().flex_1().h(px(40.)));
            } else {
                let color = skin.fill(chunk_ix * block.columns + ix);
                row = row.child(
                    div()
                        .flex_1()
                        .h(px(40.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .px_2()
                        .rounded_md()
                        .bg(color)
                        .border_1()
                        .border_color(skin.frame_border)
                        .text_xs()
                        .text_color(skin.fg)
                        .child(truncate(&item.label, 16)),
                );
            }
        }
        // 用占位补齐最后一行，保持列宽一致
        for _ in chunk.len()..block.columns {
            row = row.child(div().flex_1().h(px(40.)));
        }
        grid = grid.child(row);
    }
    if !block.edges.is_empty() {
        let mut rel = div().flex().flex_wrap().gap_1().pt_1();
        for (from, to) in &block.edges {
            rel = rel.child(super::kit::chip(format!("{from} → {to}"), skin));
        }
        grid = grid.child(rel);
    }
    div().w_full().flex().justify_center().child(grid)
}

pub fn render_gantt_graph(gantt: &Gantt, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_gantt(gantt, &skin)
}

pub fn render_journey_graph(journey: &Journey, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_journey(journey, &skin)
}

pub fn render_timeline_graph(timeline: &Timeline, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_timeline(timeline, &skin)
}

pub fn render_gitgraph_graph(graph: &GitGraph, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_gitgraph(graph, &skin)
}

pub fn render_packet_graph(packet: &Packet, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_packet(packet, &skin)
}

pub fn render_kanban_graph(kanban: &Kanban, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_kanban(kanban, &skin)
}

pub fn render_block_graph(block: &Block, cx: &App) -> Div {
    let skin = Skin::new(cx);
    render_block(block, &skin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gantt_sections_and_tasks() {
        let src = "gantt\n    title 计划\n    dateFormat YYYY-MM-DD\n    section 阶段一\n    设计 :done, des1, 2024-01-01, 3d\n    开发 :active, dev1, after des1, 5d\n    section 阶段二\n    上线 :crit, 2024-01-20, 1d\n";
        let gantt = parse_gantt(src).expect("gantt");
        assert_eq!(gantt.title.as_deref(), Some("计划"));
        assert_eq!(gantt.sections.len(), 2);
        let dev = &gantt.sections[0].tasks[1];
        assert!(dev.active);
        assert_eq!(dev.duration, 5.0);
        assert_eq!(dev.start, gantt.sections[0].tasks[0].start + 3.0);
        assert!(gantt.sections[1].tasks[0].crit);
    }

    #[test]
    fn parses_journey_and_timeline() {
        let journey = parse_journey(
            "journey\n    title 我的旅程\n    section 上班\n      起床: 3: 我\n      通勤: 2: 我, 公交\n",
        )
        .expect("journey");
        assert_eq!(journey.sections.len(), 1);
        assert_eq!(journey.sections[0].tasks[0].score, 3);
        assert_eq!(journey.sections[0].tasks[1].actors.len(), 2);

        let timeline = parse_timeline(
            "timeline\n    title 历史\n    section 早期\n    2002 : 成立 : 发布\n    2004 : 扩张\n",
        )
        .expect("timeline");
        assert_eq!(timeline.entries.len(), 2);
        assert_eq!(timeline.entries[0].events.len(), 2);
    }

    #[test]
    fn parses_gitgraph_branches_and_merges() {
        let src = "gitGraph\n    commit\n    branch dev\n    checkout dev\n    commit msg: \"功能\"\n    checkout main\n    merge dev\n";
        let graph = parse_gitgraph(src).expect("gitgraph");
        assert_eq!(graph.branches, vec!["main", "dev"]);
        assert_eq!(graph.commits.len(), 3);
        assert_eq!(graph.commits[1].msg, "功能");
        assert_eq!(graph.commits[2].parents.len(), 2);
    }

    #[test]
    fn parses_packet_kanban_and_block() {
        let packet = parse_packet(
            "packet-beta\n    title TCP\n    0-15: \"Source Port\"\n    16-31: \"Dest Port\"\n",
        )
        .expect("packet");
        assert_eq!(packet.fields.len(), 2);
        assert_eq!(packet.fields[1].label, "Dest Port");

        let kanban = parse_kanban(
            "kanban\n    todo[待办]\n        t1[\"写文档\"]\n    done[完成]\n        d1[\"上线\"]\n",
        )
        .expect("kanban");
        assert_eq!(kanban.columns.len(), 2);
        assert_eq!(kanban.columns[0].cards[0].text, "写文档");

        let block =
            parse_block("block-beta\n    columns 3\n    A[\"甲\"] B[\"乙\"]\n    A --> B\n")
                .expect("block");
        assert_eq!(block.columns, 3);
        assert_eq!(block.items.len(), 2);
        assert_eq!(block.edges.len(), 1);
    }
}
