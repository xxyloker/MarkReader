//! 文档模型：标识、内容、脏标记、行索引、编码（UTF-8 BOM）与换行（LF / CRLF）。
//!
//! 文档模型只认「一个文档」；单文件会话与工作区会话都复用同一个模型。

use crate::parse::{Block, DocStats, Heading, doc_stats, extract_outline, parse_blocks};
use std::path::{Path, PathBuf};

/// 换行风格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
}

/// 文档在内存中的统一表示：文本总是以 `\n` 换行、不带 BOM；
/// 原始编码与换行风格在写回磁盘时恢复。
#[derive(Debug)]
pub struct Document {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    text: String,
    saved_text: String,
    bom: bool,
    line_ending: LineEnding,
    line_starts: Vec<usize>,
    outline: Vec<Heading>,
    stats: DocStats,
    blocks: Vec<Block>,
    blocks_revision: u64,
    revision: u64,
}

/// 从路径取显示标题（文件名）。
pub fn file_title(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "未命名".to_string())
}

impl Document {
    /// 从磁盘读取的原始内容创建文档（处理 BOM 与 CRLF）。
    pub fn from_loaded(id: u64, path: PathBuf, raw: &str) -> Self {
        let (bom, raw) = match raw.strip_prefix('\u{feff}') {
            Some(rest) => (true, rest),
            None => (false, raw),
        };
        let line_ending = if raw.contains("\r\n") || raw.contains('\r') {
            LineEnding::CrLf
        } else {
            LineEnding::Lf
        };
        let text = if line_ending == LineEnding::CrLf {
            raw.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            raw.to_string()
        };
        let title = file_title(&path);
        let mut doc = Self {
            id,
            path: Some(path),
            title,
            text,
            saved_text: String::new(),
            bom,
            line_ending,
            line_starts: Vec::new(),
            outline: Vec::new(),
            stats: DocStats::default(),
            blocks: Vec::new(),
            blocks_revision: 0,
            revision: 1,
        };
        doc.saved_text = doc.text.clone();
        doc.refresh_derived();
        doc
    }

    /// 新建空白（未保存）文档。
    pub fn untitled(id: u64, title: impl Into<String>) -> Self {
        let mut doc = Self {
            id,
            path: None,
            title: title.into(),
            text: String::new(),
            saved_text: String::new(),
            bom: false,
            line_ending: LineEnding::Lf,
            line_starts: vec![0],
            outline: Vec::new(),
            stats: DocStats::default(),
            blocks: Vec::new(),
            blocks_revision: 0,
            revision: 1,
        };
        doc.refresh_derived();
        doc
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn saved_text(&self) -> &str {
        &self.saved_text
    }

    /// 内容版本号，每次文本变更递增。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 是否有未保存的修改。
    pub fn is_dirty(&self) -> bool {
        self.text != self.saved_text
    }

    /// 原始文件是否带 UTF-8 BOM。
    pub fn has_bom(&self) -> bool {
        self.bom
    }

    /// 原始文件换行风格。
    pub fn line_ending(&self) -> LineEnding {
        self.line_ending
    }

    /// 编辑器内容变更：更新文本、行索引与派生数据（大纲、统计）。
    pub fn set_text(&mut self, text: &str) {
        if self.text == text {
            return;
        }
        self.text.clear();
        self.text.push_str(text);
        self.revision = self.revision.wrapping_add(1);
        self.refresh_derived();
    }

    fn refresh_derived(&mut self) {
        self.line_starts = compute_line_starts(&self.text);
        self.outline = extract_outline(&self.text);
        self.stats = doc_stats(&self.text);
    }

    /// 获取（必要时重新解析）顶层块列表；供同步滚动等使用。
    pub fn blocks(&mut self) -> &[Block] {
        if self.blocks_revision != self.revision {
            self.blocks = parse_blocks(&self.text);
            self.blocks_revision = self.revision;
        }
        &self.blocks
    }

    pub fn outline(&self) -> &[Heading] {
        &self.outline
    }

    pub fn stats(&self) -> DocStats {
        self.stats
    }

    /// 行数（空文档为 0）。
    pub fn line_count(&self) -> usize {
        self.line_starts.len().saturating_sub(1)
            + usize::from(!self.text.is_empty() && !self.text.ends_with('\n'))
    }

    /// 第 `line` 行（0 起始）在文本中的字节偏移。
    pub fn offset_of_line(&self, line: usize) -> usize {
        self.line_starts
            .get(line)
            .copied()
            .unwrap_or(self.text.len())
    }

    /// 字节偏移所在的行号（0 起始）。
    pub fn line_of_offset(&self, offset: usize) -> usize {
        let offset = offset.min(self.text.len());
        match self.line_starts.binary_search(&offset) {
            Ok(line) => line,
            Err(insert) => insert.saturating_sub(1),
        }
    }

    /// 行号与列号（0 起始行、字符列）。
    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        let offset = offset.min(self.text.len());
        let line = self.line_of_offset(offset);
        let line_start = self.offset_of_line(line);
        let column = self.text[line_start..offset].chars().count();
        (line, column)
    }

    /// 将当前文本标记为已保存。
    pub fn mark_saved_current(&mut self) {
        self.saved_text.clear();
        self.saved_text.push_str(&self.text);
    }

    /// 把给定的文本（刚写入磁盘的内容）标记为已保存；
    /// 用于自动保存等异步场景，避免覆盖保存期间的新输入。
    pub fn mark_saved_text(&mut self, text: &str) {
        self.saved_text.clear();
        self.saved_text.push_str(text);
    }

    /// 保存到新路径后更新路径与显示标题。
    pub fn set_path(&mut self, path: PathBuf) {
        self.title = file_title(&path);
        self.path = Some(path);
    }

    /// 写回磁盘时的内容：恢复 BOM 与原始换行风格。
    pub fn content_for_disk(&self) -> String {
        let newline = match self.line_ending {
            LineEnding::Lf => "\n",
            LineEnding::CrLf => "\r\n",
        };
        let body = if self.line_ending == LineEnding::CrLf {
            self.text.replace('\n', newline)
        } else {
            self.text.clone()
        };
        if self.bom {
            format!("\u{feff}{body}")
        } else {
            body
        }
    }
}

/// 计算每一行起始字节偏移；空文本也包含第 0 行起点。
fn compute_line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(index + 1);
        }
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loaded_document_tracks_bom_and_crlf_and_restores_them() {
        let raw = "\u{feff}# 标题\r\n\r\n正文\r\n";
        let doc = Document::from_loaded(1, PathBuf::from("/tmp/笔记.md"), raw);
        assert!(doc.has_bom());
        assert_eq!(doc.line_ending(), LineEnding::CrLf);
        assert_eq!(doc.text(), "# 标题\n\n正文\n");
        assert!(!doc.is_dirty());
        assert_eq!(doc.title, "笔记.md");
        assert_eq!(doc.content_for_disk(), raw);
    }

    #[test]
    fn dirty_flag_tracks_edits_and_mark_saved() {
        let mut doc = Document::untitled(2, "未命名.md");
        assert!(!doc.is_dirty());
        doc.set_text("hello");
        assert!(doc.is_dirty());
        doc.mark_saved_current();
        assert!(!doc.is_dirty());
        doc.set_text("hello world");
        assert!(doc.is_dirty());
        doc.set_path(PathBuf::from("/tmp/a/b.md"));
        assert_eq!(doc.title, "b.md");
        assert_eq!(doc.path.as_deref(), Some(Path::new("/tmp/a/b.md")));
    }

    #[test]
    fn line_index_maps_between_offsets_and_lines() {
        let mut doc = Document::untitled(3, "x.md");
        doc.set_text("第一行\nsecond\n\nlast");
        assert_eq!(doc.line_count(), 4);
        assert_eq!(doc.offset_of_line(0), 0);
        assert_eq!(doc.offset_of_line(1), "第一行\n".len());
        assert_eq!(doc.line_of_offset("第一行\nsec".len()), 1);
        let (line, col) = doc.line_col("第一行\nsecond".len());
        assert_eq!((line, col), (1, 6));
        let outline = doc.outline();
        assert!(outline.is_empty());
        doc.set_text("# T\n\ncontent");
        assert_eq!(doc.outline()[0].title, "T");
        assert_eq!(doc.stats().lines, 3);
        assert!(!doc.blocks().is_empty());
    }
}
