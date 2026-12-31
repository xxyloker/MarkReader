//! 预览扩展装配：Front Matter、数学公式、Mermaid、TOC 与任务列表回调。

use std::sync::{Arc, Mutex, OnceLock};

use gpui_kit::component::text::{FrontmatterPlugin, MarkdownExtensions, TaskToggleEvent};
use gpui_kit::{App, Window};

use crate::parse::Heading;

use super::math::{MathBlockPlugin, MathInlinePlugin};
use super::mermaid::MermaidPlugin;
use super::toc::{JumpFn, TocPlugin};

/// 点击任务列表复选框时的回调。
pub type TaskToggleFn = Arc<dyn Fn(&TaskToggleEvent, &mut Window, &mut App) + Send + Sync>;

/// 预览视图与宿主应用之间的钩子。
#[derive(Clone, Default)]
pub struct PreviewHooks {
    pub on_jump: Option<JumpFn>,
    pub on_task_toggle: Option<TaskToggleFn>,
}

/// 预览插件注册器：接收现有的 `MarkdownExtensions`，追加自定义解析器 / 渲染器。
pub type PreviewPluginRegistrar =
    Arc<dyn Fn(MarkdownExtensions) -> MarkdownExtensions + Send + Sync>;

/// 外部注册的预览插件列表（名称, 注册器）。
fn extra_plugins() -> &'static Mutex<Vec<(String, PreviewPluginRegistrar)>> {
    static EXTRA: OnceLock<Mutex<Vec<(String, PreviewPluginRegistrar)>>> = OnceLock::new();
    EXTRA.get_or_init(|| Mutex::new(Vec::new()))
}

/// 注册一个额外的预览 Markdown 插件（如自定义块／行内节点渲染）。
///
/// 插件需在打开预览前注册；同名插件重复注册会被忽略。返回是否注册成功。
/// 例如：
/// ```ignore
/// register_preview_plugin("callout", |extensions| {
///     extensions.plugin(MyCalloutPlugin)
/// });
/// ```
pub fn register_preview_plugin(
    name: impl Into<String>,
    registrar: impl Fn(MarkdownExtensions) -> MarkdownExtensions + Send + Sync + 'static,
) -> bool {
    let name = name.into();
    let mut guard = extra_plugins()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    if guard.iter().any(|(existing, _)| existing == &name) {
        return false;
    }
    guard.push((name, Arc::new(registrar)));
    true
}

/// 已注册的外部预览插件名称列表。
pub fn registered_preview_plugins() -> Vec<String> {
    extra_plugins()
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .iter()
        .map(|(name, _)| name.clone())
        .collect()
}

fn clone_extra_plugins() -> Vec<PreviewPluginRegistrar> {
    extra_plugins()
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .iter()
        .map(|(_, registrar)| registrar.clone())
        .collect()
}

/// 根据标题列表与插件列表计算解析器版本：二者变化时让预览重新解析。
fn toc_revision(headings: &[Heading], plugin_names: &[String]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    let mut mix = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    };
    for heading in headings {
        mix(&[heading.level]);
        mix(&(heading.line as u64).to_le_bytes());
        mix(heading.title.as_bytes());
    }
    for name in plugin_names {
        mix(name.as_bytes());
        mix(&[0]);
    }
    // 0 保留给默认版本（表示按注册类型判断）；这里始终使用非零版本
    if hash == 0 { 1 } else { hash }
}

/// 构造预览用的 Markdown 扩展集合。
///
/// 每次渲染都会重新构造，但 `parser_revision` 与插件类型保持一致时
/// `TextView` 不会重新解析文档，只有渲染器被刷新。
///
/// 内置插件：Front Matter、公式（行内 / 块级）、Mermaid、TOC；
/// 还可通过 [`register_preview_plugin`] 追加外部插件。
pub fn build_extensions(headings: &[Heading], hooks: &PreviewHooks) -> MarkdownExtensions {
    let plugin_names = registered_preview_plugins();
    let revision = toc_revision(headings, &plugin_names);
    let mut extensions = MarkdownExtensions::default()
        .frontmatter()
        .parser_revision(revision)
        .plugin(FrontmatterPlugin::new())
        .plugin(MathInlinePlugin)
        .plugin(MathBlockPlugin)
        .plugin(MermaidPlugin)
        .plugin(TocPlugin::new(headings.to_vec(), hooks.on_jump.clone()));
    for registrar in clone_extra_plugins() {
        extensions = registrar(extensions);
    }
    extensions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_plugins_are_registered_once() {
        assert!(register_preview_plugin(
            "test-noop",
            |extensions: MarkdownExtensions| extensions
        ));
        assert!(!register_preview_plugin(
            "test-noop",
            |extensions: MarkdownExtensions| extensions
        ));
        assert!(
            registered_preview_plugins()
                .iter()
                .any(|name| name == "test-noop")
        );
        let extensions = build_extensions(&[], &PreviewHooks::default());
        let _ = extensions;
    }
}
