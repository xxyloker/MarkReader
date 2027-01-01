//! PDF 导出：把 Markdown 排版为 A4 PDF（纯 Rust，无需外部排版工具）。
//!
//! 使用 `pulldown-cmark` 提取块结构，`ttf-parser` 度量字形宽度做换行，
//! `printpdf` 生成 PDF；优先选用系统中的中文字体以正确显示中文。

use std::io::Cursor;
use std::path::PathBuf;

use printpdf::{Color, IndirectFontRef, Line, Mm, PdfDocument, PdfLayerReference, Point, Rgb};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use ttf_parser::Face;

use crate::parse::gfm_options;

// A4 页面与页边距（毫米）
const PAGE_W_MM: f32 = 210.0;
const PAGE_H_MM: f32 = 297.0;
const MARGIN_X_MM: f32 = 20.0;
const MARGIN_TOP_MM: f32 = 22.0;
const MARGIN_BOTTOM_MM: f32 = 20.0;
const PT_PER_MM: f32 = 72.0 / 25.4;

const BODY_SIZE: f32 = 10.5;
const CODE_SIZE: f32 = 9.0;

fn mm_to_pt(mm: f32) -> f32 {
    mm * PT_PER_MM
}

fn page_height_pt() -> f32 {
    mm_to_pt(PAGE_H_MM)
}

fn content_width_pt() -> f32 {
    mm_to_pt(PAGE_W_MM - MARGIN_X_MM * 2.0)
}

fn left_pt() -> f32 {
    mm_to_pt(MARGIN_X_MM)
}

fn top_pt() -> f32 {
    mm_to_pt(MARGIN_TOP_MM)
}

fn bottom_limit_pt() -> f32 {
    page_height_pt() - mm_to_pt(MARGIN_BOTTOM_MM)
}

/// Windows 字体文件名（相对 `%WINDIR%/Fonts`）：不写死盘符，系统盘不是 C: 时也能找到。
const WINDOWS_FONT_FILES: &[&str] = &[
    "msyh.ttc",
    "msyh.ttf",
    "Deng.ttf",
    "simhei.ttf",
    "simsun.ttc",
    "arial.ttf",
];

/// 候选字体：优先同时覆盖中英文的字体（非 Windows 路径）。
const FONT_CANDIDATES: &[&str] = &[
    // Linux
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Medium.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/truetype/arphic/uming.ttc",
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
    "/usr/share/fonts/truetype/droid/DroidSansFallback.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    // macOS
    "/System/Library/Fonts/PingFang.ttc",
    "/System/Library/Fonts/STHeiti Light.ttc",
    "/System/Library/Fonts/STHeiti Medium.ttc",
    "/Library/Fonts/Arial Unicode.ttf",
];

/// 查找可用字体：可用环境变量 `MARKREADER_PDF_FONT` 指定字体文件。
///
/// 优先选择 TrueType（glyf 表）且同时包含拉丁字母与中文字形的字体：
/// printpdf 嵌入 CFF 轮廓的 OpenType 字体时会丢失非 CJK 字形，需避开。
fn find_font() -> Result<(Vec<u8>, String), String> {
    if let Some(path) = std::env::var_os("MARKREADER_PDF_FONT") {
        let path = PathBuf::from(path);
        if let Ok(bytes) = std::fs::read(&path)
            && Face::parse(&bytes, 0).is_ok()
        {
            return Ok((bytes, path.display().to_string()));
        }
    }

    let mut fallback_coverage: Option<(Vec<u8>, String)> = None;
    let mut fallback_any: Option<(Vec<u8>, String)> = None;
    let windir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:/Windows"));
    let candidates = WINDOWS_FONT_FILES
        .iter()
        .map(move |name| windir.join("Fonts").join(name))
        .chain(FONT_CANDIDATES.iter().map(PathBuf::from));
    for path in candidates {
        if !path.is_file() {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(face) = Face::parse(&bytes, 0) else {
            continue;
        };
        let covers = face.glyph_index('A').is_some() && face.glyph_index('中').is_some();
        let truetype = face.tables().glyf.is_some();
        let info = (bytes, path.display().to_string());
        if covers && truetype {
            return Ok(info);
        }
        if covers && fallback_coverage.is_none() {
            fallback_coverage = Some(info);
            continue;
        }
        if fallback_any.is_none() {
            fallback_any = Some(info);
        }
    }
    if let Some(info) = fallback_coverage.or(fallback_any) {
        return Ok(info);
    }
    Err(
        "找不到可用于 PDF 导出的字体：请安装中文字体（Windows：微软雅黑 / 黑体 / 宋体，Linux：Noto Sans CJK / Droid Sans Fallback，macOS：PingFang）或设置环境变量 MARKREADER_PDF_FONT 指向 TTF 字体文件"
            .to_string(),
    )
}

// ---------------------------------------------------------------------------
// 文本换行
// ---------------------------------------------------------------------------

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

fn char_width(face: &Face<'_>, ch: char, size: f32, units_per_em: f32) -> f32 {
    let advance = face
        .glyph_index(ch)
        .and_then(|gid| face.glyph_hor_advance(gid));
    match advance {
        Some(advance) if units_per_em > 0.0 => advance as f32 / units_per_em * size,
        _ => {
            if ch == ' ' {
                size * 0.3
            } else if is_wide(ch) {
                size
            } else {
                size * 0.55
            }
        }
    }
}

fn measure_text(face: &Face<'_>, text: &str, size: f32) -> f32 {
    let units = face.units_per_em() as f32;
    text.chars()
        .map(|ch| char_width(face, ch, size, if units > 0.0 { units } else { 1000.0 }))
        .sum()
}

/// 把文本切成可换行的片段：CJK 字符逐字成段，西文按词成段，空白单独成段。
fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    let flush_word = |word: &mut String, tokens: &mut Vec<String>| {
        if !word.is_empty() {
            tokens.push(std::mem::take(word));
        }
    };
    for ch in text.chars() {
        if ch == ' ' || ch == '\t' {
            flush_word(&mut word, &mut tokens);
            tokens.push(" ".to_string());
        } else if is_wide(ch) {
            flush_word(&mut word, &mut tokens);
            tokens.push(ch.to_string());
        } else {
            word.push(ch);
        }
    }
    flush_word(&mut word, &mut tokens);
    tokens
}

/// 按宽度贪心换行，支持 CJK 逐字换行、西文按词换行以及超长词强制拆行。
pub fn wrap_text(face: &Face<'_>, text: &str, size: f32, max_width: f32) -> Vec<String> {
    let units = {
        let u = face.units_per_em() as f32;
        if u > 0.0 { u } else { 1000.0 }
    };
    let mut lines = Vec::new();
    for raw_line in text.split('\n') {
        if raw_line.trim().is_empty() {
            if !raw_line.is_empty() {
                lines.push(String::new());
            }
            continue;
        }
        let mut current = String::new();
        let mut width = 0.0f32;
        for token in tokenize(raw_line) {
            let token_width = measure_text(face, &token, size);
            if width + token_width > max_width && !current.is_empty() {
                lines.push(current.trim_end().to_string());
                current.clear();
                width = 0.0;
                if token == " " {
                    continue;
                }
            }
            if token_width > max_width {
                // 单个片段超宽：按字符拆分
                for ch in token.chars() {
                    let cw = char_width(face, ch, size, units);
                    if width + cw > max_width && !current.is_empty() {
                        lines.push(current.trim_end().to_string());
                        current.clear();
                        width = 0.0;
                    }
                    current.push(ch);
                    width += cw;
                }
            } else {
                current.push_str(&token);
                width += token_width;
            }
        }
        if !current.trim().is_empty() {
            lines.push(current.trim_end().to_string());
        }
    }
    lines
}

// ---------------------------------------------------------------------------
// Markdown → 块
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum PdfBlock {
    Heading(u8, String),
    Paragraph {
        text: String,
        quote: bool,
    },
    ListItem {
        marker: String,
        text: String,
        indent: usize,
    },
    Code {
        text: String,
        mermaid: bool,
    },
    Table(Vec<Vec<String>>),
    Rule,
    Toc(Vec<(u8, String)>),
}

#[derive(Clone, Debug, PartialEq)]
enum ListKind {
    Bullet,
    Ordered(u64),
}

/// 拆分文件开头的 YAML front matter，返回键值列表与剩余正文。
fn split_front_matter(markdown: &str) -> Option<(Vec<(String, String)>, &str)> {
    let mut entries = Vec::new();
    let mut offset = 0usize;
    let mut closed = false;
    for (index, line) in markdown.split_inclusive('\n').enumerate() {
        let content = line.trim_end_matches(['\r', '\n']);
        let trimmed = content.trim_end();
        if index == 0 {
            if trimmed != "---" {
                return None;
            }
            offset += line.len();
            continue;
        }
        if trimmed == "---" || trimmed == "..." {
            offset += line.len();
            closed = true;
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            let key = key.trim();
            if !key.is_empty() {
                entries.push((key.to_string(), value.trim().to_string()));
            }
        }
        offset += line.len();
    }
    if !closed {
        return None;
    }
    Some((entries, markdown.get(offset..).unwrap_or("")))
}

fn heading_level_size(level: u8) -> f32 {
    match level {
        1 => 20.0,
        2 => 16.0,
        3 => 13.5,
        4 => 11.8,
        5 => 10.8,
        _ => 10.2,
    }
}

/// 把 Markdown 正文转换成 PDF 块列表（纯文本，保留标题/列表/代码/表格结构）。
#[allow(clippy::too_many_lines, clippy::cognitive_complexity)]
fn markdown_blocks(markdown: &str) -> Vec<PdfBlock> {
    let mut options = gfm_options();
    options.insert(Options::ENABLE_MATH);

    let mut blocks = Vec::new();
    let mut text = String::new();
    let mut heading: Option<u8> = None;
    let mut quote_depth = 0usize;
    let mut lists: Vec<ListKind> = Vec::new();
    let mut item: Option<(String, usize)> = None;
    let mut item_parents: Vec<(String, usize, String)> = Vec::new();
    let mut code: Option<(String, String)> = None;
    let mut table: Option<Vec<Vec<String>>> = None;
    let mut row: Vec<String> = Vec::new();
    let mut cell: Option<String> = None;
    let mut in_item = 0usize;

    let flush_paragraph = |text: &mut String, blocks: &mut Vec<PdfBlock>, quote_depth: usize| {
        let content = text.trim().to_string();
        text.clear();
        if !content.is_empty() {
            blocks.push(PdfBlock::Paragraph {
                text: content,
                quote: quote_depth > 0,
            });
        }
    };

    for event in Parser::new_ext(markdown, options) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    heading = Some(match level {
                        pulldown_cmark::HeadingLevel::H1 => 1,
                        pulldown_cmark::HeadingLevel::H2 => 2,
                        pulldown_cmark::HeadingLevel::H3 => 3,
                        pulldown_cmark::HeadingLevel::H4 => 4,
                        pulldown_cmark::HeadingLevel::H5 => 5,
                        pulldown_cmark::HeadingLevel::H6 => 6,
                    });
                    text.clear();
                }
                Tag::Paragraph => {
                    if in_item == 0 && item.is_none() {
                        text.clear();
                    } else if item.is_some() && !text.trim().is_empty() {
                        text.push('\n');
                    }
                }
                Tag::BlockQuote(_) => quote_depth += 1,
                Tag::CodeBlock(kind) => {
                    let info = match kind {
                        CodeBlockKind::Fenced(info) => info.to_string(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    code = Some((info, String::new()));
                }
                Tag::List(start) => {
                    lists.push(match start {
                        Some(number) => ListKind::Ordered(number),
                        None => ListKind::Bullet,
                    });
                }
                Tag::Item => {
                    in_item += 1;
                    if let Some(parent) = item.take() {
                        item_parents.push((parent.0, parent.1, std::mem::take(&mut text)));
                    }
                    let indent = lists.len().saturating_sub(1);
                    let marker = match lists.last_mut() {
                        Some(ListKind::Ordered(number)) => {
                            let marker = format!("{number}. ");
                            *number += 1;
                            marker
                        }
                        _ => "• ".to_string(),
                    };
                    item = Some((marker, indent));
                    text.clear();
                }
                Tag::Table(_) => table = Some(Vec::new()),
                Tag::TableHead | Tag::TableRow => row.clear(),
                Tag::TableCell => cell = Some(String::new()),
                _ => {}
            },
            Event::End(tag_end) => match tag_end {
                TagEnd::Heading(_) => {
                    if let Some(level) = heading.take() {
                        let content = text.trim().to_string();
                        text.clear();
                        if !content.is_empty() {
                            blocks.push(PdfBlock::Heading(level, content));
                        }
                    }
                }
                TagEnd::Paragraph => {
                    if item.is_none() {
                        flush_paragraph(&mut text, &mut blocks, quote_depth);
                    }
                }
                TagEnd::BlockQuote(_) => quote_depth = quote_depth.saturating_sub(1),
                TagEnd::CodeBlock => {
                    if let Some((info, body)) = code.take() {
                        let mermaid = info.trim().to_ascii_lowercase().starts_with("mermaid");
                        blocks.push(PdfBlock::Code {
                            text: body,
                            mermaid,
                        });
                    }
                }
                TagEnd::List(_) => {
                    lists.pop();
                }
                TagEnd::Item => {
                    in_item = in_item.saturating_sub(1);
                    if let Some((marker, indent)) = item.take() {
                        let content = text.trim().to_string();
                        text.clear();
                        if !content.is_empty() {
                            blocks.push(PdfBlock::ListItem {
                                marker,
                                text: content,
                                indent,
                            });
                        }
                    }
                    if let Some((marker, indent, parent_text)) = item_parents.pop() {
                        item = Some((marker, indent));
                        text = parent_text;
                    }
                }
                TagEnd::Table => {
                    if let Some(rows) = table.take()
                        && !rows.is_empty()
                    {
                        blocks.push(PdfBlock::Table(rows));
                    }
                }
                TagEnd::TableHead | TagEnd::TableRow => {
                    if let Some(rows) = table.as_mut() {
                        rows.push(std::mem::take(&mut row));
                    }
                }
                TagEnd::TableCell => {
                    if let Some(content) = cell.take() {
                        row.push(content.trim().to_string());
                    }
                }
                _ => {}
            },
            Event::Text(value) => {
                if let Some((_, body)) = code.as_mut() {
                    body.push_str(&value);
                } else if let Some(active_cell) = cell.as_mut() {
                    active_cell.push_str(&value);
                } else {
                    text.push_str(&value);
                }
            }
            Event::Code(value) => {
                if let Some(active_cell) = cell.as_mut() {
                    active_cell.push_str(&value);
                } else {
                    text.push_str(&value);
                }
            }
            Event::SoftBreak => text.push(' '),
            Event::HardBreak => text.push('\n'),
            Event::InlineMath(tex) => {
                text.push_str(&crate::preview::math::prettify_tex(&tex));
            }
            Event::DisplayMath(tex) => {
                let pretty = crate::preview::math::prettify_tex(&tex);
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&pretty);
                text.push('\n');
            }
            Event::TaskListMarker(checked) => {
                text.push_str(if checked { "[x] " } else { "[ ] " });
            }
            Event::FootnoteReference(name) => {
                text.push_str(&format!("[{name}]"));
            }
            Event::Rule => {
                flush_paragraph(&mut text, &mut blocks, quote_depth);
                blocks.push(PdfBlock::Rule);
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                if let Some((_, body)) = code.as_mut() {
                    body.push_str(&html);
                } else {
                    text.push_str(&html);
                }
            }
        }
    }
    flush_paragraph(&mut text, &mut blocks, quote_depth);
    let headings: Vec<(u8, String)> = blocks
        .iter()
        .filter_map(|block| match block {
            PdfBlock::Heading(level, text) => Some((*level, text.clone())),
            _ => None,
        })
        .collect();
    for block in blocks.iter_mut() {
        if let PdfBlock::Paragraph { text, quote: false } = block
            && text.trim().eq_ignore_ascii_case("[toc]")
        {
            *block = PdfBlock::Toc(headings.clone());
        }
    }
    blocks
}

fn mermaid_text_lines(source: &str) -> Option<Vec<String>> {
    use crate::preview::mermaid::{Diagram, parse_mermaid};
    match parse_mermaid(source) {
        Diagram::Flowchart(flow) => {
            let mut lines = vec!["Mermaid 流程图".to_string()];
            if flow.edges.is_empty() {
                for node in &flow.nodes {
                    lines.push(format!("• {}", node.label));
                }
            } else {
                for edge in &flow.edges {
                    let from = &flow.nodes[edge.from].label;
                    let to = &flow.nodes[edge.to].label;
                    let label = edge
                        .label
                        .as_ref()
                        .map(|label| format!("（{label}）"))
                        .unwrap_or_default();
                    lines.push(format!("{from} → {to}{label}"));
                }
            }
            Some(lines)
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// PDF 输出
// ---------------------------------------------------------------------------

struct PageWriter<'a> {
    doc: printpdf::PdfDocumentReference,
    layer: PdfLayerReference,
    font: IndirectFontRef,
    face: Face<'a>,
    y_pt: f32,
}

impl<'a> PageWriter<'a> {
    fn new_page(&mut self) -> Result<(), String> {
        let (page, layer_index) = self.doc.add_page(Mm(PAGE_W_MM), Mm(PAGE_H_MM), "Page");
        self.layer = self.doc.get_page(page).get_layer(layer_index);
        self.y_pt = top_pt();
        Ok(())
    }

    fn ensure_space(&mut self, height: f32) -> Result<(), String> {
        if self.y_pt + height > bottom_limit_pt() {
            self.new_page()?;
        }
        Ok(())
    }

    fn write_line(
        &mut self,
        text: &str,
        size: f32,
        indent_pt: f32,
        color: (f32, f32, f32),
    ) -> Result<(), String> {
        let line_height = size * 1.55;
        self.ensure_space(line_height)?;
        // 基线位置：从顶部向下留出约 1.08 倍字号
        let baseline_pt = self.y_pt + size * 1.08;
        let y_mm = (page_height_pt() - baseline_pt) / PT_PER_MM;
        let x_mm = (left_pt() + indent_pt) / PT_PER_MM;
        self.layer
            .set_fill_color(Color::Rgb(Rgb::new(color.0, color.1, color.2, None)));
        self.layer
            .use_text(text.to_string(), size, Mm(x_mm), Mm(y_mm), &self.font);
        self.y_pt += line_height;
        Ok(())
    }

    fn write_wrapped(
        &mut self,
        text: &str,
        size: f32,
        indent_pt: f32,
        color: (f32, f32, f32),
        first_prefix: &str,
        continuation_indent_pt: f32,
    ) -> Result<(), String> {
        let max_width = content_width_pt() - indent_pt - continuation_indent_pt;
        let lines = wrap_text(&self.face, text, size, max_width.max(40.0));
        if lines.is_empty() {
            return Ok(());
        }
        for (index, line) in lines.iter().enumerate() {
            if index == 0 {
                let content = if first_prefix.is_empty() {
                    line.clone()
                } else {
                    format!("{first_prefix}{line}")
                };
                self.write_line(&content, size, indent_pt, color)?;
            } else {
                self.write_line(line, size, indent_pt + continuation_indent_pt, color)?;
            }
        }
        Ok(())
    }

    fn add_rule(&mut self) -> Result<(), String> {
        self.ensure_space(12.0)?;
        let y = (page_height_pt() - self.y_pt) / PT_PER_MM;
        let x1 = left_pt() / PT_PER_MM;
        let x2 = (left_pt() + content_width_pt()) / PT_PER_MM;
        self.layer
            .set_outline_color(Color::Rgb(Rgb::new(0.75, 0.77, 0.8, None)));
        self.layer.set_outline_thickness(0.6);
        self.layer.add_line(Line {
            points: vec![
                (Point::new(Mm(x1), Mm(y)), false),
                (Point::new(Mm(x2), Mm(y)), false),
            ],
            is_closed: false,
        });
        self.y_pt += 12.0;
        Ok(())
    }
}

/// 把 Markdown 导出为 PDF 字节。
#[allow(clippy::too_many_lines)]
pub fn export_pdf(title: &str, markdown: &str) -> Result<Vec<u8>, String> {
    let (font_bytes, _font_path) = find_font()?;
    let face = Face::parse(&font_bytes, 0).map_err(|err| format!("无法解析字体：{err}"))?;

    let doc_title = if title.trim().is_empty() {
        "MarkReader"
    } else {
        title
    };
    let (doc, first_page, first_layer) =
        PdfDocument::new(doc_title, Mm(PAGE_W_MM), Mm(PAGE_H_MM), "Page");
    let font = doc
        .add_external_font_with_subsetting(Cursor::new(font_bytes.clone()), true)
        .map_err(|err| format!("无法加载 PDF 字体：{err}"))?;
    let layer = doc.get_page(first_page).get_layer(first_layer);
    let mut writer = PageWriter {
        doc,
        layer,
        font,
        face,
        y_pt: top_pt(),
    };

    let body = if let Some((entries, rest)) = split_front_matter(markdown) {
        let had_entries = !entries.is_empty();
        for (key, value) in entries {
            let line = format!("{key}: {value}");
            writer.write_wrapped(&line, 9.5, 0.0, (0.35, 0.38, 0.42), "", 0.0)?;
        }
        if had_entries {
            writer.y_pt += 6.0;
        }
        rest
    } else {
        markdown
    };

    for block in markdown_blocks(body) {
        match block {
            PdfBlock::Heading(level, text) => {
                writer.y_pt += if level <= 2 { 10.0 } else { 6.0 };
                let size = heading_level_size(level);
                writer.write_wrapped(&text, size, 0.0, (0.09, 0.10, 0.12), "", 0.0)?;
                if level <= 2 {
                    writer.add_rule()?;
                } else {
                    writer.y_pt += 2.0;
                }
            }
            PdfBlock::Paragraph { text, quote } => {
                if quote {
                    writer.write_wrapped(&text, BODY_SIZE, 14.0, (0.35, 0.38, 0.42), "▎ ", 0.0)?;
                } else {
                    writer.write_wrapped(&text, BODY_SIZE, 0.0, (0.12, 0.13, 0.15), "", 0.0)?;
                }
                writer.y_pt += 4.0;
            }
            PdfBlock::ListItem {
                marker,
                text,
                indent,
            } => {
                let indent_pt = 12.0 + indent as f32 * 14.0;
                let prefix_width = measure_text(&writer.face, &marker, BODY_SIZE);
                writer.write_wrapped(
                    &text,
                    BODY_SIZE,
                    indent_pt,
                    (0.12, 0.13, 0.15),
                    &marker,
                    prefix_width,
                )?;
                writer.y_pt += 1.5;
            }
            PdfBlock::Code { text, mermaid } => {
                if mermaid && let Some(lines) = mermaid_text_lines(&text) {
                    for line in lines.iter() {
                        writer.write_wrapped(line, 9.5, 12.0, (0.20, 0.22, 0.26), "", 0.0)?;
                    }
                    writer.y_pt += 5.0;
                    continue;
                }
                for line in text.trim_end_matches('\n').split('\n') {
                    let content = if line.is_empty() { " " } else { line };
                    writer.write_wrapped(content, CODE_SIZE, 12.0, (0.25, 0.27, 0.30), "", 0.0)?;
                }
                writer.y_pt += 5.0;
            }
            PdfBlock::Table(rows) => {
                for (row_index, cells) in rows.iter().enumerate() {
                    let cell_size = if row_index == 0 {
                        Some(BODY_SIZE * 0.95)
                    } else {
                        None
                    };
                    let size = cell_size.unwrap_or(BODY_SIZE * 0.95);
                    let line = cells.join("  │  ");
                    let color = if row_index == 0 {
                        (0.10, 0.11, 0.13)
                    } else {
                        (0.20, 0.22, 0.25)
                    };
                    writer.write_wrapped(&line, size, 8.0, color, "", 0.0)?;
                    if row_index == 0 {
                        let y = (page_height_pt() - writer.y_pt - 1.0) / PT_PER_MM;
                        let x1 = (left_pt() + 8.0) / PT_PER_MM;
                        let x2 = (left_pt() + content_width_pt()) / PT_PER_MM;
                        writer
                            .layer
                            .set_outline_color(Color::Rgb(Rgb::new(0.8, 0.82, 0.85, None)));
                        writer.layer.set_outline_thickness(0.5);
                        writer.layer.add_line(Line {
                            points: vec![
                                (Point::new(Mm(x1), Mm(y)), false),
                                (Point::new(Mm(x2), Mm(y)), false),
                            ],
                            is_closed: false,
                        });
                    }
                }
                writer.y_pt += 5.0;
            }
            PdfBlock::Rule => {
                writer.add_rule()?;
            }
            PdfBlock::Toc(entries) => {
                if entries.is_empty() {
                    writer.write_wrapped(
                        "（文档没有标题）",
                        9.5,
                        0.0,
                        (0.45, 0.48, 0.52),
                        "",
                        0.0,
                    )?;
                } else {
                    for (level, title) in entries {
                        let indent_pt = (level.saturating_sub(1)) as f32 * 14.0;
                        let color = if level <= 1 {
                            (0.12, 0.13, 0.15)
                        } else {
                            (0.30, 0.33, 0.37)
                        };
                        writer.write_wrapped(&title, 10.0, indent_pt, color, "", 0.0)?;
                    }
                }
                writer.y_pt += 5.0;
            }
        }
    }

    writer
        .doc
        .save_to_bytes()
        .map_err(|err| format!("无法生成 PDF：{err}"))
}

/// 导出文件名：把当前文件名（或标题）的扩展名替换为 `.pdf`。
pub fn suggested_pdf_name(title: &str) -> String {
    let title = title.trim();
    let stem = std::path::Path::new(if title.is_empty() { "未命名" } else { title })
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "未命名".to_string());
    format!("{stem}.pdf")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggested_pdf_name_replaces_extension() {
        assert_eq!(suggested_pdf_name("笔记.md"), "笔记.pdf");
        assert_eq!(suggested_pdf_name("README.markdown"), "README.pdf");
        assert_eq!(suggested_pdf_name("无扩展名"), "无扩展名.pdf");
        assert_eq!(suggested_pdf_name("  "), "未命名.pdf");
    }

    #[test]
    fn front_matter_is_split_from_body() {
        let markdown = "---\ntitle: 示例\nauthor: MarkReader\n---\n# 正文\n\n段落\n";
        let (entries, rest) = split_front_matter(markdown).expect("front matter");
        assert_eq!(
            entries,
            vec![
                ("title".to_string(), "示例".to_string()),
                ("author".to_string(), "MarkReader".to_string()),
            ]
        );
        assert_eq!(rest, "# 正文\n\n段落\n");
        assert!(split_front_matter("# 无 front matter").is_none());
    }

    #[test]
    fn blocks_extract_headings_lists_code_and_tables() {
        let markdown = "# 标题\n\n段落一\n继续\n\n- 项一\n- [x] 项二\n\n```rust\nfn main() {}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n";
        let blocks = markdown_blocks(markdown);
        assert!(
            blocks
                .iter()
                .any(|b| matches!(b, PdfBlock::Heading(1, t) if t == "标题"))
        );
        assert!(
            blocks
                .iter()
                .any(|b| matches!(b, PdfBlock::Paragraph { text, .. } if text.contains("段落一")))
        );
        let items: Vec<_> = blocks
            .iter()
            .filter_map(|b| match b {
                PdfBlock::ListItem { marker, text, .. } => Some((marker.as_str(), text.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0], ("• ", "项一"));
        assert_eq!(items[1].1, "[x] 项二");
        assert!(
            blocks
                .iter()
                .any(|b| matches!(b, PdfBlock::Code { text, .. } if text.contains("fn main")))
        );
        assert!(
            blocks
                .iter()
                .any(|b| matches!(b, PdfBlock::Table(rows) if rows.len() == 2))
        );
    }

    #[test]
    fn wraps_cjk_and_latin_text() {
        let Ok((bytes, _)) = find_font() else {
            eprintln!("跳过 PDF 换行测试：系统没有可用字体");
            return;
        };
        let face = Face::parse(&bytes, 0).unwrap();
        let lines = wrap_text(
            &face,
            "这是一个很长的中文段落需要按宽度自动换行",
            10.5,
            80.0,
        );
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|line| !line.is_empty()));
        let lines = wrap_text(
            &face,
            "hello world this is a long english sentence",
            10.5,
            80.0,
        );
        assert!(lines.len() > 1);
    }

    #[test]
    fn dump_pdf_when_requested() {
        let Ok(dump) = std::env::var("MARKREADER_PDF_DUMP") else {
            return;
        };
        let source = std::env::var("MARKREADER_PDF_SOURCE")
            .ok()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_else(|| "# 标题\n\n段落\n".to_string());
        let bytes = export_pdf("MarkReader", &source).expect("PDF 导出");
        std::fs::write(dump, bytes).expect("写入 PDF");
    }

    #[test]
    fn exports_valid_pdf_bytes() {
        let markdown = "# 标题\n\n这是正文，包含 **加粗** 与中文。\n\n- 项目一\n- 项目二\n\n```rust\nfn main() {}\n```\n\n$$\n\\frac{a}{b}\n$$\n";
        match export_pdf("导出测试", markdown) {
            Ok(bytes) => {
                assert!(bytes.starts_with(b"%PDF-"));
                assert!(bytes.len() > 1000);
            }
            Err(err) if err.contains("找不到可用于 PDF 导出的字体") => {
                eprintln!("跳过 PDF 导出测试：{err}");
            }
            Err(err) => panic!("PDF 导出失败：{err}"),
        }
    }
}
