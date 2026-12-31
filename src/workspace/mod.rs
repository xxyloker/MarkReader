//! 会话层：文档集合（单文件 / 多文档共用）、工作区文件树、最近文件。

pub mod tree;

use crate::config;
use crate::document::Document;
use std::path::{Path, PathBuf};

pub use tree::FileEntry;

/// 侧栏当前显示的内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarTab {
    Files,
    Outline,
}

/// 会话数据：打开的文档、当前激活文档、工作区文件夹与文件树、最近文件。
pub struct Workspace {
    pub docs: Vec<Document>,
    pub active: Option<usize>,
    pub folder: Option<PathBuf>,
    pub tree: Vec<FileEntry>,
    pub recent: Vec<PathBuf>,
    pub sidebar_tab: SidebarTab,
    next_id: u64,
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspace {
    pub fn new() -> Self {
        Self {
            docs: Vec::new(),
            active: None,
            folder: None,
            tree: Vec::new(),
            recent: Vec::new(),
            sidebar_tab: SidebarTab::Files,
            next_id: 1,
        }
    }

    /// 分配文档标识。
    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// 添加文档并返回其索引（不自动激活）。
    pub fn add_document(&mut self, doc: Document) -> usize {
        self.docs.push(doc);
        self.docs.len() - 1
    }

    pub fn index_of_id(&self, id: u64) -> Option<usize> {
        self.docs.iter().position(|doc| doc.id == id)
    }

    pub fn index_of_path(&self, path: &Path) -> Option<usize> {
        self.docs
            .iter()
            .position(|doc| doc.path.as_deref() == Some(path))
    }

    pub fn active_index(&self) -> Option<usize> {
        self.active.filter(|&index| index < self.docs.len())
    }

    pub fn active_doc(&self) -> Option<&Document> {
        self.active_index().map(|index| &self.docs[index])
    }

    pub fn active_doc_mut(&mut self) -> Option<&mut Document> {
        self.active_index().map(move |index| &mut self.docs[index])
    }

    pub fn active_id(&self) -> Option<u64> {
        self.active_doc().map(|doc| doc.id)
    }

    /// 是否存在未保存的文档。
    pub fn has_dirty(&self) -> bool {
        self.docs.iter().any(Document::is_dirty)
    }

    /// 尚未保存的文档标题列表。
    pub fn dirty_untitled_titles(&self) -> Vec<String> {
        self.docs
            .iter()
            .filter(|doc| doc.is_dirty() && doc.path.is_none())
            .map(|doc| doc.title.clone())
            .collect()
    }

    /// 关闭指定索引的文档，并把激活位置调整到相邻文档。
    pub fn close(&mut self, index: usize) {
        if index >= self.docs.len() {
            return;
        }
        self.docs.remove(index);
        if self.docs.is_empty() {
            self.active = None;
        } else {
            let active = self.active.unwrap_or(0);
            self.active = Some(if index < active {
                active - 1
            } else {
                active.min(self.docs.len() - 1)
            });
        }
    }

    /// 设置工作区文件夹并加载文件树（`None` 表示关闭工作区）。
    pub fn set_folder(&mut self, folder: Option<PathBuf>) {
        self.folder = folder;
        self.refresh_tree();
    }

    /// 重新扫描工作区文件树，保留已展开的目录状态。
    pub fn refresh_tree(&mut self) {
        let Some(folder) = &self.folder else {
            self.tree = Vec::new();
            return;
        };
        let previous = std::mem::take(&mut self.tree);
        let mut tree = tree::load_tree(folder);
        restore_expanded(&mut tree, &previous);
        self.tree = tree;
    }

    /// 切换目录展开状态。
    pub fn toggle_dir(&mut self, path: &Path) -> bool {
        tree::toggle_expanded(&mut self.tree, path)
    }

    /// 展开某个文件的所有上级目录。
    pub fn expand_to(&mut self, path: &Path) {
        tree::expand_to(&mut self.tree, path);
    }

    /// 收起全部目录。
    pub fn collapse_dirs(&mut self) {
        tree::collapse_all(&mut self.tree);
    }

    /// 把路径放到最近文件列表最前面。
    pub fn push_recent(&mut self, path: &Path) {
        config::push_recent(&mut self.recent, path);
    }

    /// 为新建的未命名文档生成不重复的标题：`未命名.md`、`未命名 2.md`……
    pub fn next_untitled_title(&self) -> String {
        let titles: Vec<&str> = self
            .docs
            .iter()
            .filter(|doc| doc.path.is_none())
            .map(|doc| doc.title.as_str())
            .collect();
        if !titles.contains(&crate::i18n::UNTITLED) {
            return crate::i18n::UNTITLED.to_string();
        }
        let mut index = 2usize;
        loop {
            let candidate = format!("未命名 {index}.md");
            if !titles.contains(&candidate.as_str()) {
                return candidate;
            }
            index += 1;
        }
    }
}

/// 目录展开状态按路径恢复，刷新文件树时不丢展开项。
fn restore_expanded(new_tree: &mut [FileEntry], old_tree: &[FileEntry]) {
    for entry in new_tree.iter_mut() {
        if !entry.is_dir {
            continue;
        }
        if let Some(old) = old_tree
            .iter()
            .find(|old| old.path == entry.path && old.is_dir)
        {
            entry.expanded = old.expanded;
            restore_expanded(&mut entry.children, &old.children);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    fn untitled(ws: &mut Workspace, title: &str) -> u64 {
        let id = ws.alloc_id();
        ws.add_document(Document::untitled(id, title));
        id
    }

    #[test]
    fn close_adjusts_active_index_and_empty_state() {
        let mut ws = Workspace::new();
        let a = untitled(&mut ws, "a.md");
        untitled(&mut ws, "b.md");
        untitled(&mut ws, "c.md");
        assert_eq!(ws.active_id(), None);

        ws.active = Some(2);
        ws.close(0);
        assert_eq!(ws.docs.len(), 2);
        assert_eq!(ws.active, Some(1), "激活项随删除前移");
        assert!(ws.index_of_id(a).is_none());

        ws.active = Some(0);
        ws.close(0);
        assert_eq!(ws.active, Some(0));

        ws.close(0);
        assert!(ws.docs.is_empty());
        assert_eq!(ws.active, None);
    }

    #[test]
    fn untitled_titles_are_unique() {
        let mut ws = Workspace::new();
        assert_eq!(ws.next_untitled_title(), "未命名.md");
        untitled(&mut ws, "未命名.md");
        assert_eq!(ws.next_untitled_title(), "未命名 2.md");
        untitled(&mut ws, "未命名 2.md");
        assert_eq!(ws.next_untitled_title(), "未命名 3.md");
    }
}
