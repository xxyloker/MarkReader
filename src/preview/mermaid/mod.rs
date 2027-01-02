//! Mermaid 插件：用 `merman` 把源码渲染成 SVG，再经 gpui 的 `SvgRenderer` 光栅化为
//! `RenderImage` 显示（与 Zed 的做法一致）。
//!
//! 渲染在后台线程进行，完成后刷新窗口；首次渲染或渲染失败时先显示源码占位。

mod render;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, AsyncApp, Div, ImageSource, IntoElement, RenderImage, SMOOTH_SVG_SCALE_FACTOR,
    SharedString, Task, Window, div, img, px,
};

use render::{MermaidTheme, rasterize, render_to_svg};

/// 缓存中最多保留的图（超过按最近使用顺序淘汰）。
const MAX_CACHED_DIAGRAMS: usize = 128;

/// mermaid 代码块解析后的数据：只保留源码，渲染交给 merman。
#[derive(Clone, Debug, PartialEq)]
pub struct MermaidData {
    pub source: String,
}

pub struct MermaidPlugin;

impl MarkdownPlugin for MermaidPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "mermaid"
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        _cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Code(code) = node else {
            return None;
        };
        if !code
            .lang
            .as_deref()
            .is_some_and(|lang| lang.eq_ignore_ascii_case("mermaid"))
        {
            return None;
        }
        let source = code.value.clone();
        Some(
            MarkdownNode::new(
                "mermaid",
                MermaidData {
                    source: source.clone(),
                },
            )
            .text(source.clone())
            .markdown(format!("```mermaid\n{source}\n```")),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let data = node.data::<MermaidData>().expect("mermaid node data");
        let theme = MermaidTheme::for_app(cx);
        match cached_image(&data.source, &theme, cx) {
            Some(image) => {
                let size = image.size(0);
                let width = px(size.width.0 as f32 / SMOOTH_SVG_SCALE_FACTOR);
                let height = px(size.height.0 as f32 / SMOOTH_SVG_SCALE_FACTOR);
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .py_2()
                    .child(img(ImageSource::Render(image)).w(width).h(height))
            }
            None => div().w_full().py_2().child(source_block(&data.source, cx)),
        }
    }
}

/// 渲染中 / 渲染失败时的源码占位。
fn source_block(source: &str, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .w_full()
        .p_3()
        .rounded_md()
        .bg(theme.muted)
        .border_1()
        .border_color(theme.border)
        .child(
            div()
                .font_family(theme.mono_font_family.clone())
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(SharedString::from(source.trim().to_string())),
        )
}

type CacheKey = (String, MermaidTheme);

struct CacheEntry {
    image: Arc<OnceLock<Result<Arc<RenderImage>, String>>>,
    _task: Task<()>,
}

#[derive(Default)]
struct MermaidCache {
    entries: HashMap<CacheKey, CacheEntry>,
    order: VecDeque<CacheKey>,
}

impl MermaidCache {
    fn touch(&mut self, key: &CacheKey) {
        if let Some(pos) = self.order.iter().position(|item| item == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.clone());
    }

    fn remove(&mut self, key: &CacheKey) -> Option<CacheEntry> {
        self.order.retain(|item| item != key);
        self.entries.remove(key)
    }
}

static CACHE: LazyLock<Mutex<MermaidCache>> = LazyLock::new(|| Mutex::new(MermaidCache::default()));

fn lock_cache() -> MutexGuard<'static, MermaidCache> {
    CACHE.lock().unwrap_or_else(|err| err.into_inner())
}

/// 取缓存的图片；未命中时启动后台渲染并返回 `None`（先显示源码占位）。
fn cached_image(source: &str, theme: &MermaidTheme, cx: &mut App) -> Option<Arc<RenderImage>> {
    let key = (source.to_string(), theme.clone());
    let mut cache = lock_cache();
    if let Some(image) = cache
        .entries
        .get(&key)
        .and_then(|entry| entry.image.get())
        .and_then(|result| result.as_ref().ok())
        .cloned()
    {
        cache.touch(&key);
        return Some(image);
    }
    if cache.entries.contains_key(&key) {
        // 仍在渲染或已失败（失败时源码占位会一直保留）。
        return None;
    }
    prune_cache(&mut cache, theme, cx);
    let image = Arc::new(OnceLock::new());
    let task = spawn_render(&key, image.clone(), cx);
    cache.touch(&key);
    cache.entries.insert(key, CacheEntry { image, _task: task });
    None
}

/// 清理过期条目：主题已切换的图与超出上限的最久未用图。
fn prune_cache(cache: &mut MermaidCache, theme: &MermaidTheme, cx: &mut App) {
    let stale: Vec<CacheKey> = cache
        .entries
        .keys()
        .filter(|(_, cached)| cached != theme)
        .cloned()
        .collect();
    for key in stale {
        if let Some(entry) = cache.remove(&key) {
            drop_image(entry, cx);
        }
    }
    while cache.entries.len() >= MAX_CACHED_DIAGRAMS {
        let Some(key) = cache.order.pop_front() else {
            break;
        };
        if let Some(entry) = cache.entries.remove(&key) {
            drop_image(entry, cx);
        }
    }
}

fn drop_image(entry: CacheEntry, cx: &mut App) {
    if let Some(Ok(image)) = entry.image.get() {
        cx.drop_image(image.clone(), None);
    }
}

/// 后台渲染一张图，完成后刷新窗口让预览重绘。
fn spawn_render(
    key: &CacheKey,
    image: Arc<OnceLock<Result<Arc<RenderImage>, String>>>,
    cx: &mut App,
) -> Task<()> {
    let source = key.0.clone();
    let theme = key.1.clone();
    let svg_renderer = cx.svg_renderer();
    cx.spawn(async move |cx: &mut AsyncApp| {
        let rendered = cx
            .background_spawn(async move {
                let svg = render_to_svg(&source, &theme, &svg_renderer)?;
                rasterize(&svg, &svg_renderer)
            })
            .await;
        if let Err(error) = &rendered {
            eprintln!("{error}");
        }
        let _ = image.set(rendered);
        cx.update(|cx| cx.refresh_windows());
    })
}
