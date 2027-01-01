//! 预览封装：gpui-kit `TextView`（GFM Markdown 渲染、文本选择、相对路径图片）。

pub mod extensions;
pub mod math;
pub mod mermaid;
pub mod toc;

pub use extensions::{
    PreviewHooks, PreviewPluginRegistrar, TaskToggleFn, build_extensions, register_preview_plugin,
    registered_preview_plugins,
};

use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::{Context as GpuiContext, Entity, ImageSource, SharedUri, px};
use std::path::{Path, PathBuf};

use crate::parse::Heading;

/// 创建 Markdown 预览状态（可选中文本）。
pub fn create_state(text: &str, cx: &mut GpuiContext<TextViewState>) -> TextViewState {
    TextViewState::markdown(text, cx).selectable(true)
}

/// 用新的 Markdown 全文刷新预览（`TextViewState` 内部重新解析，配合防抖使用）。
pub fn set_text(state: &mut TextViewState, text: &str, cx: &mut GpuiContext<TextViewState>) {
    state.set_text(text, cx);
}

/// 创建预览视图；`base_dir` 是当前文档所在目录，用于解析相对路径图片。
///
/// `headings` 供 `[TOC]` 目录与跳转使用；`hooks` 接入任务勾选、目录点击等交互。
/// 使用 `TextView` 自带的按块虚拟滚动（`scrollable(true)`），便于按块做
/// 编辑区 ↔ 预览区的同步滚动。
pub fn view(
    state: &Entity<TextViewState>,
    base_dir: Option<PathBuf>,
    headings: &[Heading],
    hooks: &PreviewHooks,
) -> TextView {
    let extensions = build_extensions(headings, hooks);
    let on_task_toggle = hooks.on_task_toggle.clone();
    let view = TextView::new(state)
        .selectable(true)
        .scrollable(true)
        .image_source(move |uri| resolve_image(uri, base_dir.as_deref()))
        .markdown_extensions(extensions);
    match on_task_toggle {
        Some(callback) => view.on_task_toggle(move |event, window, cx| {
            callback(event, window, cx);
        }),
        None => view,
    }
}

/// 预览区当前顶部可见块的下标与块总数。
pub fn top_block(state: &TextViewState) -> (usize, usize) {
    let list = state.list_state();
    (list.logical_scroll_top().item_ix, list.item_count())
}

/// 把预览区滚动到指定块的顶部。
pub fn scroll_to_block(state: &mut TextViewState, ix: usize, cx: &mut GpuiContext<TextViewState>) {
    let list = state.list_state().clone();
    let current = list.logical_scroll_top();
    if current.item_ix != ix || current.offset_in_item > px(0.) {
        list.scroll_to(gpui_kit::ListOffset {
            item_ix: ix,
            offset_in_item: px(0.),
        });
        cx.notify();
    }
}

/// 把源码字节偏移对应的位置显示到预览视野内（块数与解析结果不一致时的回退）。
pub fn reveal_source_offset(
    state: &mut TextViewState,
    source_offset: usize,
    cx: &mut GpuiContext<TextViewState>,
) {
    if let Some(range) = state
        .rendered_text()
        .range_for_source(source_offset..source_offset)
    {
        let _ = state.reveal_range(range, cx);
    }
}

/// 解析图片地址：data:/http(s) 交给默认处理，相对与本地绝对路径转成 `ImageSource`。
fn resolve_image(uri: &SharedUri, base_dir: Option<&Path>) -> ImageSource {
    let raw = uri.to_string();
    if raw.starts_with("data:")
        || raw.starts_with("http://")
        || raw.starts_with("https://")
        || raw.starts_with("asset:")
    {
        return ImageSource::from(uri.clone());
    }
    let path = match raw.strip_prefix("file://") {
        Some(rest) => {
            let rest = rest.strip_prefix("localhost").unwrap_or(rest);
            // Windows 的 `file:///C:/a.png` 去掉盘符前的斜杠，否则 `is_absolute()` 为假
            let rest = if cfg!(windows)
                && rest.len() >= 3
                && rest.as_bytes()[0] == b'/'
                && rest.as_bytes()[2] == b':'
            {
                &rest[1..]
            } else {
                rest
            };
            PathBuf::from(rest)
        }
        None => PathBuf::from(&raw),
    };
    let absolute = if path.is_absolute() {
        path
    } else if let Some(base) = base_dir {
        base.join(path)
    } else {
        path
    };
    if absolute.is_file() {
        ImageSource::from(absolute)
    } else {
        ImageSource::from(uri.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_image_resolves_against_document_dir() {
        let dir = std::env::temp_dir().join(format!("markreader-preview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let image = dir.join("pic.png");
        std::fs::write(&image, b"not-a-real-png").unwrap();

        let uri = SharedUri::from("pic.png");
        let resolved = resolve_image(&uri, Some(&dir));
        assert!(
            matches!(resolved, ImageSource::Resource(_)),
            "本地存在的图片应产生资源型 ImageSource"
        );
        std::fs::remove_dir_all(dir).ok();
    }
}
