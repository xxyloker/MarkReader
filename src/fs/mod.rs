//! 文件系统操作：读取、原子写入、路径规范化、外部变更监听。

pub mod images;
pub mod watcher;

pub use watcher::{FsChange, FsWatcher};

use std::io::Write as _;
use std::path::{Path, PathBuf};

/// 读取文本文件；非 UTF-8 内容直接报错，不做有损解码。
///
/// 有损解码会把 GBK / UTF-16 文件换成 `U+FFFD` 后再写回，原文永久丢失。
pub fn read_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("无法读取 {}：{err}", path.display()))?;
    String::from_utf8(bytes).map_err(|_| {
        format!(
            "无法打开 {}：不是 UTF-8 文本（可能是 GBK 或 UTF-16 编码）",
            path.display()
        )
    })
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

    // Windows 下目标文件可能被杀软 / 其它程序短暂占用，重试几次再报错。
    const RENAME_RETRIES: u32 = 3;
    let mut rename_err = None;
    for attempt in 1..=RENAME_RETRIES {
        match std::fs::rename(&temp_path, path) {
            Ok(()) => {
                rename_err = None;
                break;
            }
            Err(err) => {
                rename_err = Some(err);
                if attempt < RENAME_RETRIES {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
        }
    }
    if let Some(err) = rename_err {
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("无法保存 {}：{err}", path.display()));
    }
    Ok(())
}

/// 路径规范化：存在则取真实路径，否则保持原样。
///
/// Windows 的 `canonicalize` 返回 `\\?\C:\...` 扩展长度形式，
/// 这一前缀会漏到状态条、最近文件与 `config.json`，因此统一去掉。
pub fn normalize_path(path: &Path) -> PathBuf {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let Some(text) = path.to_str() else {
        return path;
    };
    let Some(rest) = text.strip_prefix(r"\\?\") else {
        return path;
    };
    match rest.strip_prefix(r"UNC\") {
        Some(unc) => PathBuf::from(format!(r"\\{unc}")),
        None => PathBuf::from(rest),
    }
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
