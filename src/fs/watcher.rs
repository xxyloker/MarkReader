//! 文件监听：用 `notify` 监听工作区与已打开文档的外部变更。
//!
//! 事件在后台线程收集到共享队列中，由应用层定时轮询取出处理，
//! 与 GPUI 主线程解耦。

use notify::event::ModifyKind;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// 一条外部文件变更。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FsChange {
    pub path: PathBuf,
    /// 是否影响文件树结构（新建 / 删除 / 重命名）。
    pub structure: bool,
}

#[derive(Default)]
struct Shared {
    events: Vec<FsChange>,
}

/// 工作区 / 文档文件监听器。
///
/// - 工作区目录：递归监听；
/// - 不在工作区内的已打开文件：监听其父目录（非递归），以便捕获
///   编辑器「写临时文件 + rename」式的保存。
pub struct FsWatcher {
    watcher: Option<RecommendedWatcher>,
    shared: Arc<Mutex<Shared>>,
    roots: Vec<(PathBuf, bool)>,
}

impl Default for FsWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl FsWatcher {
    pub fn new() -> Self {
        Self {
            watcher: None,
            shared: Arc::new(Mutex::new(Shared::default())),
            roots: Vec::new(),
        }
    }

    /// 更新监听目标；根集合未变化时不做任何事。
    pub fn set_targets(&mut self, folder: Option<&Path>, files: &[PathBuf]) -> Result<(), String> {
        let mut roots: Vec<(PathBuf, bool)> = Vec::new();
        if let Some(folder) = folder.filter(|folder| folder.is_dir()) {
            roots.push((folder.to_path_buf(), true));
        }
        for file in files {
            let Some(parent) = file.parent().filter(|parent| parent.is_dir()) else {
                continue;
            };
            // 工作区内的文件由递归监听覆盖
            if folder.is_some_and(|folder| file.starts_with(folder)) {
                continue;
            }
            if !roots
                .iter()
                .any(|(root, recursive)| !*recursive && root == parent)
            {
                roots.push((parent.to_path_buf(), false));
            }
        }
        roots.sort();
        roots.dedup();

        if roots == self.roots && self.watcher.is_some() {
            return Ok(());
        }
        self.roots = roots.clone();

        // 清空旧队列，避免重建后把旧事件当成新变更
        if let Ok(mut shared) = self.shared.lock() {
            shared.events.clear();
        }

        let shared = self.shared.clone();
        let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
            let Ok(event) = result else {
                return;
            };
            let structure = matches!(
                event.kind,
                EventKind::Create(_)
                    | EventKind::Remove(_)
                    | EventKind::Modify(ModifyKind::Name(_))
            );
            let relevant = structure
                || matches!(
                    event.kind,
                    EventKind::Modify(_) | EventKind::Any | EventKind::Other
                );
            if !relevant {
                return;
            }
            let Ok(mut shared) = shared.lock() else {
                return;
            };
            for path in event.paths {
                shared.events.push(FsChange { path, structure });
            }
        })
        .map_err(|err| format!("无法启动文件监听：{err}"))?;

        for (root, recursive) in &roots {
            let mode = if *recursive {
                RecursiveMode::Recursive
            } else {
                RecursiveMode::NonRecursive
            };
            watcher
                .watch(root, mode)
                .map_err(|err| format!("无法监听 {}：{err}", root.display()))?;
        }

        self.watcher = Some(watcher);
        Ok(())
    }

    /// 取出自上次调用以来积压的变更（按路径去重，忽略本应用产生的临时文件）。
    pub fn take_events(&self) -> Vec<FsChange> {
        let Ok(mut shared) = self.shared.lock() else {
            return Vec::new();
        };
        let pending = std::mem::take(&mut shared.events);
        drop(shared);

        // 同一路径可能先后产生多条事件（如新建 + 写入），合并时保留「影响结构」标记
        let mut order: Vec<PathBuf> = Vec::new();
        let mut merged: std::collections::HashMap<PathBuf, FsChange> =
            std::collections::HashMap::new();
        for change in pending {
            let name = change
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            // 忽略原子写入的临时文件与编辑器备份文件
            if name.contains(".tmp-") || name.starts_with(".~") || name.ends_with('~') {
                continue;
            }
            match merged.get_mut(&change.path) {
                Some(existing) => existing.structure |= change.structure,
                None => {
                    order.push(change.path.clone());
                    merged.insert(change.path.clone(), change);
                }
            }
        }
        order
            .into_iter()
            .filter_map(|path| merged.remove(&path))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn watcher_reports_external_changes_in_watched_folder() {
        let dir = std::env::temp_dir().join(format!(
            "markreader-watch-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let mut watcher = FsWatcher::new();
        if let Err(err) = watcher.set_targets(Some(&dir), &[]) {
            // 某些受限容器没有 inotify，此时跳过（应用会降级为不监听）
            eprintln!("跳过文件监听测试：{err}");
            std::fs::remove_dir_all(dir).ok();
            return;
        }

        let note = dir.join("note.md");
        std::fs::write(&note, "# external\n").unwrap();

        let deadline = Instant::now() + Duration::from_secs(3);
        let mut found = false;
        while Instant::now() < deadline {
            let events = watcher.take_events();
            if events.iter().any(|change| change.path == note) {
                found = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(found, "应监听到 note.md 的写入事件");

        std::fs::remove_dir_all(dir).ok();
    }
}
