//! 文件系统操作：读取、原子写入、路径规范化、外部变更监听。

pub mod images;
pub mod watcher;

pub use watcher::{FsChange, FsWatcher};

use std::io::Write as _;
use std::path::{Path, PathBuf};

/// 读取文本文件；非 UTF-8 内容按 UTF-8 有损解码，避免直接打不开。
pub fn read_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("无法读取 {}：{err}", path.display()))?;
    match String::from_utf8(bytes) {
        Ok(text) => Ok(text),
        Err(err) => {
            let lossy = String::from_utf8_lossy(err.as_bytes()).into_owned();
            Ok(lossy)
        }
    }
}

/// 原子写入：先写同目录下的临时文件，再重命名覆盖目标文件，
/// 避免写到一半崩溃导致原文件损坏。
pub fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
    write_bytes_atomic(path, content.as_bytes())
}

/// 二进制版本的原子写入（用于导出 PDF 等）。
pub fn write_bytes_atomic(path: &Path, content: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)
        .map_err(|err| format!("无法创建目录 {}：{err}", parent.display()))?;

    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "unnamed".to_string());
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let temp_path = parent.join(format!(".{file_name}.tmp-{}-{stamp}", std::process::id()));

    let write_result = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&temp_path)?;
        file.write_all(content)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_result {
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("无法写入 {}：{err}", path.display()));
    }

    if let Err(err) = std::fs::rename(&temp_path, path) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("无法保存 {}：{err}", path.display()));
    }
    Ok(())
}

/// 路径规范化：存在则取真实路径，否则保持原样。
pub fn normalize_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// 文件名（含扩展名）。
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "未命名".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_creates_and_overwrites_files() {
        let dir = std::env::temp_dir().join(format!(
            "markreader-fs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("nested/note.md");
        write_atomic(&path, "# 第一版\n").unwrap();
        assert_eq!(read_file(&path).unwrap(), "# 第一版\n");
        write_atomic(&path, "# 第二版\n").unwrap();
        assert_eq!(read_file(&path).unwrap(), "# 第二版\n");

        // 不留下临时文件
        let leftovers: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());
        std::fs::remove_dir_all(dir).ok();
    }
}
