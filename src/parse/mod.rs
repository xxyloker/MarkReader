//! Markdown 解析工具：GFM 解析选项、标题大纲、字数统计、块级列表（源行范围）。
//!
//! 编辑态由 gpui-kit `Editor`（tree-sitter）负责高亮；预览态由 `TextView` 渲染；
//! 这里维护与具体渲染无关的解析结果，供大纲、状态栏、同步滚动与导出共用。

use pulldown_cmark::{Event, Options, Parser, Tag};

/// 导出与块解析共用的 GFM 选项。
pub fn gfm_options() -> Options {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    options
}

// ---------------------------------------------------------------------------
// 大纲
// ---------------------------------------------------------------------------

/// 文档大纲中的一个标题。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    /// 1..=6
    pub level: u8,
    /// 去掉行内标记后的标题文字
    pub title: String,
    /// 在源文本中的行号（0 起始）
    pub line: usize,
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3040..=0x30FF        // 平假名 / 片假名
            | 0x3400..=0x4DBF  // CJK 扩展 A
            | 0x4E00..=0x9FFF  // CJK 基本区
            | 0xAC00..=0xD7AF  // 谚文
            | 0xF900..=0xFAFF  // CJK 兼容表意文字
            | 0x20000..=0x2A6DF // CJK 扩展 B
    )
}

/// 去掉标题里的行内 Markdown 标记，保留可读文字。
fn strip_inline(title: &str) -> String {
    let chars: Vec<char> = title.chars().collect();
    let mut out = String::with_capacity(title.len());
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        match ch {
            '\\' if index + 1 < chars.len() => {
                out.push(chars[index + 1]);
                index += 2;
            }
            '`' => {
                let mut end = index + 1;
                while end < chars.len() && chars[end] != '`' {
                    out.push(chars[end]);
                    end += 1;
                }
                index = (end + 1).min(chars.len());
            }
            '*' | '_' | '~' => {
                // 成对标记丢弃；单个字符保留（如 a_b）
                if index + 1 < chars.len() && chars[index + 1] == ch {
                    index += 2;
                } else {
                    index += 1;
                }
            }
            '!' if index + 1 < chars.len() && chars[index + 1] == '[' => {
                index += 1;
            }
            '[' => {
                index += 1;
            }
            ']' => {
                index += 1;
                // 跳过紧随其后的 (url)
                if index < chars.len() && chars[index] == '(' {
                    let mut depth = 0usize;
                    while index < chars.len() {
                        match chars[index] {
                            '(' => depth += 1,
                            ')' => {
                                depth = depth.saturating_sub(1);
                                index += 1;
                                if depth == 0 {
                                    break;
                                }
                                continue;
                            }
                            _ => {}
                        }
                        index += 1;
                    }
                }
            }
            _ => {
                out.push(ch);
                index += 1;
            }
        }
    }
    out.trim().to_string()
}

/// 去掉 ATX 标题末尾的闭合 `#`（仅当 `#` 前是空白，或整段都是 `#` 时）。
fn strip_closing_hashes(rest: &str) -> &str {
    let trimmed = rest.trim_end();
    if trimmed.is_empty() || !trimmed.ends_with('#') {
        return trimmed;
    }
    let without = trimmed.trim_end_matches('#');
    if without.is_empty() || without.ends_with(' ') || without.ends_with('\t') {
        without.trim_end()
    } else {
        trimmed
    }
}

/// 提取 Markdown 文档的标题大纲（ATX 标题；忽略围栏代码块与 YAML front matter）。
pub fn extract_outline(text: &str) -> Vec<Heading> {
    let mut headings = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut fence: Option<(char, usize)> = None;

    // 跳过 YAML front matter（文档开头的 --- 包裹区域）
    let mut start_line = 0;
    if lines.first().is_some_and(|line| line.trim_end() == "---")
        && let Some(end) = (1..lines.len()).find(|&index| {
            let trimmed = lines[index].trim_end();
            trimmed == "---" || trimmed == "..."
        })
    {
        start_line = end + 1;
    }

    for (line_no, raw) in lines.iter().enumerate().skip(start_line) {
        let trimmed = raw.trim_start();
        if let Some((ch, len)) = fence {
            let count = trimmed.chars().take_while(|c| *c == ch).count();
            if count >= len && trimmed[count..].trim().is_empty() {
                fence = None;
            }
            continue;
        }
        if let Some(ch @ ('`' | '~')) = trimmed.chars().next() {
            let count = trimmed.chars().take_while(|c| *c == ch).count();
            if count >= 3 {
                fence = Some((ch, count));
                continue;
            }
        }

        let indent = raw.chars().take_while(|c| *c == ' ' || *c == '\t').count();
        if indent > 3 {
            continue;
        }
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if !(1..=6).contains(&hashes) {
            continue;
        }
        let rest = &trimmed[hashes..];
        if !rest.is_empty() && !rest.starts_with(' ') && !rest.starts_with('\t') {
            continue;
        }
        headings.push(Heading {
            level: hashes as u8,
            title: strip_inline(strip_closing_hashes(rest)),
            line: line_no,
        });
    }

    headings
}

// ---------------------------------------------------------------------------
// 字数统计
// ---------------------------------------------------------------------------

/// 文档统计信息。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DocStats {
    /// 字符数（按 Unicode 标量计）
    pub chars: usize,
    /// 词数：中日韩字符按字计，西文按连续字母数字串计
    pub words: usize,
    /// 行数
    pub lines: usize,
    /// 预计阅读时间（分钟，按 300 字/分钟估算）
    pub reading_minutes: usize,
}

/// 统计字符数、词数、行数与预计阅读时间。
pub fn doc_stats(text: &str) -> DocStats {
    let chars = text.chars().count();
    let mut words = 0usize;
    let mut in_word = false;
    for ch in text.chars() {
        if is_cjk(ch) {
            words += 1;
            in_word = false;
        } else if ch.is_alphanumeric() || ch == '\'' || ch == '_' {
            if !in_word {
                words += 1;
                in_word = true;
            }
        } else {
            in_word = false;
        }
    }
    let lines = if text.is_empty() {
        0
    } else {
        text.lines().count().max(1)
    };
    let reading_minutes = if words == 0 { 0 } else { words.div_ceil(300) };
    DocStats {
        chars,
        words,
        lines,
        reading_minutes,
    }
}

// ---------------------------------------------------------------------------
// 块级列表（源行范围）
// ---------------------------------------------------------------------------

/// 顶层块类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Heading(u8),
    Paragraph,
    CodeBlock,
    BlockQuote,
    List,
    Table,
    Html,
    Footnote,
    Rule,
    FrontMatter,
}

/// 一个顶层块及其在源文本中的行范围（0 起始，闭区间）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    pub start_line: usize,
    pub end_line: usize,
}

fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(index + 1);
        }
    }
    starts
}

fn line_of_offset(starts: &[usize], offset: usize) -> usize {
    match starts.binary_search(&offset) {
        Ok(line) => line,
        Err(insert) => insert.saturating_sub(1),
    }
}

/// 块事件的范围有时会包住结尾的空行；把结束行退回到最后一个非空行。
fn trim_blank_end(text: &str, starts: &[usize], start_line: usize, mut end_line: usize) -> usize {
    while end_line > start_line {
        let from = starts[end_line];
        let to = starts.get(end_line + 1).copied().unwrap_or(text.len());
        if text[from..to].trim().is_empty() {
            end_line -= 1;
        } else {
            break;
        }
    }
    end_line
}

fn kind_of_tag(tag: &Tag<'_>) -> BlockKind {
    match tag {
        Tag::Heading { level, .. } => {
            let level = match level {
                pulldown_cmark::HeadingLevel::H1 => 1,
                pulldown_cmark::HeadingLevel::H2 => 2,
                pulldown_cmark::HeadingLevel::H3 => 3,
                pulldown_cmark::HeadingLevel::H4 => 4,
                pulldown_cmark::HeadingLevel::H5 => 5,
                pulldown_cmark::HeadingLevel::H6 => 6,
            };
            BlockKind::Heading(level)
        }
        Tag::Paragraph => BlockKind::Paragraph,
        Tag::CodeBlock(_) => BlockKind::CodeBlock,
        Tag::BlockQuote(_) => BlockKind::BlockQuote,
        Tag::List(_) => BlockKind::List,
        Tag::Table(_) => BlockKind::Table,
        Tag::HtmlBlock => BlockKind::Html,
        Tag::FootnoteDefinition(_) => BlockKind::Footnote,
        _ => BlockKind::Paragraph,
    }
}

/// 解析顶层块及其源行范围，用于同步滚动锚点与后续增量解析。
pub fn parse_blocks(text: &str) -> Vec<Block> {
    let starts = line_starts(text);
    let mut blocks = Vec::new();
    let lines: Vec<&str> = text.lines().collect();

    // YAML front matter 作为一个整体块（预览端由 FrontmatterPlugin 渲染）
    let mut body_start_line = 0usize;
    let mut body_start_offset = 0usize;
    if lines.first().is_some_and(|line| line.trim_end() == "---")
        && let Some(end) = (1..lines.len()).find(|&index| {
            let trimmed = lines[index].trim_end();
            trimmed == "---" || trimmed == "..."
        })
    {
        blocks.push(Block {
            kind: BlockKind::FrontMatter,
            start_line: 0,
            end_line: end,
        });
        body_start_line = end + 1;
        body_start_offset = starts.get(end + 1).copied().unwrap_or(text.len());
    }

    let body = &text[body_start_offset..];
    let body_starts = line_starts(body);
    let line_offset = body_start_line;
    let mut depth = 0usize;
    let mut open: Option<(BlockKind, usize)> = None;

    for (event, range) in Parser::new_ext(body, gfm_options()).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                if depth == 0 {
                    let kind = kind_of_tag(&tag);
                    open = Some((
                        kind,
                        line_of_offset(&body_starts, range.start) + line_offset,
                    ));
                }
                depth += 1;
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if depth == 0
                    && let Some((kind, start_line)) = open.take()
                {
                    let end_line =
                        line_of_offset(&body_starts, range.end.saturating_sub(1)) + line_offset;
                    let end_line = trim_blank_end(
                        body,
                        &body_starts,
                        start_line - line_offset,
                        end_line - line_offset,
                    ) + line_offset;
                    blocks.push(Block {
                        kind,
                        start_line,
                        end_line: end_line.max(start_line),
                    });
                }
            }
            Event::Rule => {
                if depth == 0 {
                    let line = line_of_offset(&body_starts, range.start) + line_offset;
                    blocks.push(Block {
                        kind: BlockKind::Rule,
                        start_line: line,
                        end_line: line,
                    });
                }
            }
            Event::Html(_) | Event::InlineHtml(_) => {
                // HTML 块直接以事件形式出现（没有 Start/End 包裹）
                if depth == 0 {
                    let start_line = line_of_offset(&body_starts, range.start) + line_offset;
                    let local_start = start_line - line_offset;
                    let local_end = line_of_offset(&body_starts, range.end.saturating_sub(1));
                    let local_end =
                        trim_blank_end(body, &body_starts, local_start, local_end.max(local_start));
                    let end_line = local_end + line_offset;
                    if blocks.last().is_none_or(|last| last.end_line < start_line) {
                        blocks.push(Block {
                            kind: BlockKind::Html,
                            start_line,
                            end_line,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    debug_assert!(depth == 0, "pulldown-cmark 事件应当成对出现");
    blocks.sort_by_key(|block| block.start_line);
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_ignores_fenced_code_and_extracts_levels() {
        let text = "# 标题一\n\n正文\n\n```rust\n// # 不是标题\nfn main() {}\n```\n\n## 二级 **加粗** 标题 ##\n\n### `代码` 与 [链接](https://example.com)\n";
        let outline = extract_outline(text);
        assert_eq!(
            outline,
            vec![
                Heading {
                    level: 1,
                    title: "标题一".into(),
                    line: 0
                },
                Heading {
                    level: 2,
                    title: "二级 加粗 标题".into(),
                    line: 9
                },
                Heading {
                    level: 3,
                    title: "代码 与 链接".into(),
                    line: 11
                },
            ]
        );
    }

    #[test]
    fn outline_skips_front_matter_and_keeps_csharp_heading() {
        let text =
            "---\ntitle: 示例\n# yaml 注释不是标题\n---\n# C# 入门\n####### 太深了\n#没有空格\n";
        let outline = extract_outline(text);
        assert_eq!(
            outline,
            vec![Heading {
                level: 1,
                title: "C# 入门".into(),
                line: 4
            }]
        );
    }

    #[test]
    fn doc_stats_counts_cjk_and_latin_words() {
        let text = "你好世界 hello world 123\n第二行";
        let stats = doc_stats(text);
        assert_eq!(stats.words, 4 + 3 + 3);
        assert_eq!(stats.lines, 2);
        assert_eq!(stats.chars, text.chars().count());
        assert_eq!(stats.reading_minutes, 1);
        assert_eq!(doc_stats(""), DocStats::default());
    }

    #[test]
    fn blocks_treat_front_matter_as_single_block() {
        let text = "---\ntitle: 示例\n# yaml 注释\n---\n# 正文\n\n段落\n";
        let blocks = parse_blocks(text);
        let summary: Vec<(BlockKind, usize, usize)> = blocks
            .iter()
            .map(|b| (b.kind, b.start_line, b.end_line))
            .collect();
        assert_eq!(
            summary,
            vec![
                (BlockKind::FrontMatter, 0, 3),
                (BlockKind::Heading(1), 4, 4),
                (BlockKind::Paragraph, 6, 6),
            ]
        );
    }

    #[test]
    fn blocks_cover_top_level_elements_with_source_lines() {
        let text = "# 标题\n\n段落一\n继续\n\n```rust\nfn main() {}\n```\n\n> 引用\n\n- a\n- b\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n---\n";
        let blocks = parse_blocks(text);
        let summary: Vec<(BlockKind, usize, usize)> = blocks
            .iter()
            .map(|b| (b.kind, b.start_line, b.end_line))
            .collect();
        assert_eq!(
            summary,
            vec![
                (BlockKind::Heading(1), 0, 0),
                (BlockKind::Paragraph, 2, 3),
                (BlockKind::CodeBlock, 5, 7),
                (BlockKind::BlockQuote, 9, 9),
                (BlockKind::List, 11, 12),
                (BlockKind::Table, 14, 16),
                (BlockKind::Rule, 18, 18),
            ]
        );
    }
}
