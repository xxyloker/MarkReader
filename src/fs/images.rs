//! 图片粘贴资源管理：把剪贴板图片 / 图片文件保存到文档同级的 `assets/` 目录，
//! 并生成可插入的 Markdown 图片链接。

use std::path::Path;

/// 待保存的一张图片。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImagePayload {
    pub bytes: Vec<u8>,
    /// 扩展名（不含点，如 `png`）。
    pub extension: String,
}

/// 支持作为图片粘贴的文件扩展名。
pub fn image_extension_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("png"),
        "jpg" | "jpeg" => Some("jpg"),
        "gif" => Some("gif"),
        "webp" => Some("webp"),
        "bmp" => Some("bmp"),
        "svg" => Some("svg"),
        "tif" | "tiff" => Some("tiff"),
        _ => None,
    }
}

/// 保存图片到文档目录下的 `assets/`，返回插入用的 Markdown 链接（每张一行）。
///
/// 文件名使用时间戳 + 序号保证不覆盖已有资源；`doc_path` 是当前文档路径。
pub fn save_images(doc_path: &Path, payloads: &[ImagePayload]) -> Result<Vec<String>, String> {
    if payloads.is_empty() {
        return Ok(Vec::new());
    }
    let doc_dir = doc_path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let assets_dir = doc_dir.join("assets");
    std::fs::create_dir_all(&assets_dir)
        .map_err(|err| format!("无法创建图片目录 {}：{err}", assets_dir.display()))?;

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);

    let mut links = Vec::with_capacity(payloads.len());
    for (index, payload) in payloads.iter().enumerate() {
        let extension = payload
            .extension
            .trim_start_matches('.')
            .to_ascii_lowercase();
        let extension = if extension.is_empty() {
            "png".to_string()
        } else {
            extension
        };
        let mut file_name = format!("image-{stamp}-{index}.{extension}");
        let mut counter = 1usize;
        while assets_dir.join(&file_name).exists() {
            file_name = format!("image-{stamp}-{index}-{counter}.{extension}");
            counter += 1;
        }
        let target = assets_dir.join(&file_name);
        std::fs::write(&target, &payload.bytes)
            .map_err(|err| format!("无法保存图片 {}：{err}", target.display()))?;
        // Markdown 中统一使用正斜杠
        links.push(format!("![](assets/{file_name})"));
    }
    Ok(links)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_images_to_assets_and_builds_links() {
        let dir = std::env::temp_dir().join(format!(
            "markreader-images-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let doc = dir.join("note.md");
        std::fs::write(&doc, "# hi").unwrap();

        let payloads = vec![
            ImagePayload {
                bytes: vec![1, 2, 3],
                extension: "png".into(),
            },
            ImagePayload {
                bytes: vec![4, 5],
                extension: ".jpg".into(),
            },
        ];
        let links = save_images(&doc, &payloads).unwrap();
        assert_eq!(links.len(), 2);
        assert!(links[0].starts_with("![](assets/image-"));
        assert!(links[0].ends_with(".png)"));
        assert!(links[1].ends_with(".jpg)"));

        let assets: Vec<_> = std::fs::read_dir(dir.join("assets"))
            .unwrap()
            .flatten()
            .collect();
        assert_eq!(assets.len(), 2);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn recognizes_image_extensions() {
        assert_eq!(image_extension_for_path(Path::new("a/b.PNG")), Some("png"));
        assert_eq!(image_extension_for_path(Path::new("a/b.jpeg")), Some("jpg"));
        assert_eq!(image_extension_for_path(Path::new("a/b.txt")), None);
    }
}
