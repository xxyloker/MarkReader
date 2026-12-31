//! 工作区文件树：只展示 Markdown / 纯文本文件与包含它们的目录。

use std::path::{Path, PathBuf};

/// 树中的一个节点（目录或 Markdown 文件）。
#[derive(Clone, Debug)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub expanded: bool,
    pub children: Vec<FileEntry>,
}

/// 通常与笔记无关的目录，直接忽略。
const IGNORED_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "build",
    "vendor",
    "__pycache__",
];

/// 文件树里展示的扩展名（大小写不敏感）。
const MARKDOWN_EXTS: &[&str] = &["md", "markdown", "mdown", "mkd", "mdx", "txt"];

const MAX_DEPTH: usize = 12;

/// 是否为 Markdown / 纯文本文件。
pub fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| MARKDOWN_EXTS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// 加载目录树：目录在前、文件在后，各自按名称排序（不区分大小写）。
/// 不含任何 Markdown 文件的目录会被省略。
pub fn load_tree(root: &Path) -> Vec<FileEntry> {
    load_dir(root, 0)
}

fn load_dir(dir: &Path, depth: usize) -> Vec<FileEntry> {
    if depth >= MAX_DEPTH {
        return Vec::new();
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            if IGNORED_DIRS.contains(&name.as_str()) {
                continue;
            }
            let children = load_dir(&path, depth + 1);
            if !children.is_empty() {
                dirs.push(FileEntry {
                    path,
                    name,
                    is_dir: true,
                    expanded: false,
                    children,
                });
            }
        } else if file_type.is_file() && is_markdown(&path) {
            files.push(FileEntry {
                path,
                name,
                is_dir: false,
                expanded: false,
                children: Vec::new(),
            });
        }
    }

    dirs.sort_by_key(|entry| entry.name.to_lowercase());
    files.sort_by_key(|entry| entry.name.to_lowercase());
    dirs.extend(files);
    dirs
}

/// 切换指定目录节点的展开状态；返回是否找到该节点。
pub fn toggle_expanded(entries: &mut [FileEntry], path: &Path) -> bool {
    for entry in entries {
        if entry.is_dir && entry.path == path {
            entry.expanded = !entry.expanded;
            return true;
        }
        if entry.is_dir && toggle_expanded(&mut entry.children, path) {
            return true;
        }
    }
    false
}

/// 展开目标路径的所有上级目录，使文件在树中可见。
pub fn expand_to(entries: &mut [FileEntry], target: &Path) {
    for entry in entries {
        if entry.is_dir && target.starts_with(&entry.path) {
            entry.expanded = true;
            expand_to(&mut entry.children, target);
        }
    }
}

/// 收起全部目录。
pub fn collapse_all(entries: &mut [FileEntry]) {
    for entry in entries {
        entry.expanded = false;
        collapse_all(&mut entry.children);
    }
}

/// 在树中查找指定路径的节点。
pub fn contains_path(entries: &[FileEntry], path: &Path) -> bool {
    entries
        .iter()
        .any(|entry| entry.path == path || (entry.is_dir && contains_path(&entry.children, path)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "markreader-tree-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn tree_filters_non_markdown_and_hides_empty_dirs() {
        let root = temp_dir("filter");
        fs::create_dir_all(root.join("notes")).unwrap();
        fs::create_dir_all(root.join("assets")).unwrap();
        fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        fs::write(root.join("notes/a.md"), "# A").unwrap();
        fs::write(root.join("notes/image.png"), "png").unwrap();
        fs::write(root.join("readme.md"), "# Readme").unwrap();
        fs::write(root.join("todo.txt"), "todo").unwrap();
        fs::write(root.join("node_modules/pkg/x.md"), "# ignored").unwrap();
        fs::write(root.join(".hidden.md"), "# hidden").unwrap();

        let mut tree = load_tree(&root);
        let names: Vec<&str> = tree.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec!["notes", "readme.md", "todo.txt"]);
        assert!(tree[0].is_dir);
        let children: Vec<&str> = tree[0]
            .children
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(children, vec!["a.md"]);

        let notes_path = tree[0].path.clone();
        assert!(toggle_expanded(&mut tree, &notes_path));
        assert!(tree[0].expanded);
        assert!(!toggle_expanded(&mut tree, Path::new("/not/here")));

        collapse_all(&mut tree);
        assert!(!tree[0].expanded);

        let target = root.join("notes/a.md");
        expand_to(&mut tree, &target);
        assert!(tree[0].expanded);
        assert!(contains_path(&tree, &target));
        assert!(!contains_path(&tree, &root.join("missing.md")));

        fs::remove_dir_all(root).ok();
    }
}
