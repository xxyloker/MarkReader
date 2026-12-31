//! 主编辑区：标签栏、源码编辑器与 Markdown 预览分栏。

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::text::TextViewState;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClipboardEntry, ClipboardItem, Context, Entity, IntoElement, MouseButton,
    SharedString, TestSupportExt as _, Window, div, px, relative, rgb,
};

use super::chrome::icon_button;
use super::{MarkReaderApp, ViewMode, is_large_text};
use crate::fs;
use crate::i18n;
use crate::parse::Heading;
use crate::preview;

impl MarkReaderApp {
    pub(super) fn render_body(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut body = div().id("body").flex_1().min_h(px(0.)).w_full().flex();
        if self.sidebar_visible {
            body = body.child(self.render_sidebar(cx));
        }
        body.child(self.render_main(cx)).into_any_element()
    }

    fn render_main(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.palette();
        let mut column = div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(pal.bg));
        if self.workspace.docs.len() > 1 {
            column = column.child(self.render_tabs(cx));
        }
        let content = if self.workspace.active_index().is_some() {
            self.render_pane(cx)
        } else {
            self.render_welcome(cx)
        };
        column.child(content).into_any_element()
    }

    /// 多标签时的标签栏：标题 + 未保存圆点 + 关闭按钮。
    fn render_tabs(&self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.palette();
        let mut tabs: Vec<AnyElement> = Vec::new();
        for (index, doc) in self.workspace.docs.iter().enumerate() {
            let active = self.workspace.active == Some(index);
            let doc_id = doc.id;
            let title = doc.title.clone();
            let dirty = doc.is_dirty();
            let tab_id = SharedString::from(format!("tab:{doc_id}"));
            let close_id = SharedString::from(format!("tab-close:{doc_id}"));
            let hover_bg = rgb(pal.hover);

            let tab_label = title.clone();
            let tab = div()
                .id(tab_id)
                .test_support()
                .flex()
                .items_center()
                .gap_1()
                .h(px(32.))
                .px_3()
                .flex_shrink_0()
                .cursor_pointer()
                .text_sm()
                .text_color(rgb(if active { pal.fg } else { pal.muted }))
                .aria_label(tab_label)
                .when(active, |this| {
                    this.bg(rgb(pal.bg))
                        .border_t_2()
                        .border_color(rgb(pal.accent))
                })
                .when(!active, |this| this.hover(move |style| style.bg(hover_bg)))
                .on_mouse_down(MouseButton::Left, |_event, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |this, _event, window, cx| {
                    if let Some(index) = this.workspace.index_of_id(doc_id) {
                        this.activate_index(index, window, cx);
                    }
                }))
                .child(div().max_w(px(150.)).truncate().child(title))
                .when(dirty, |this| {
                    this.child(
                        div()
                            .flex_shrink_0()
                            .w(px(6.))
                            .h(px(6.))
                            .rounded_full()
                            .bg(rgb(pal.accent)),
                    )
                })
                .child(
                    div()
                        .id(close_id)
                        .test_support()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(18.))
                        .h(px(18.))
                        .rounded_sm()
                        .cursor_pointer()
                        .aria_label(i18n::TOOLTIP_CLOSE_TAB)
                        .hover(|style| style.bg(rgb(pal.selected)))
                        .on_mouse_down(MouseButton::Left, |_event, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(move |this, _event, window, cx| {
                            if let Some(index) = this.workspace.index_of_id(doc_id) {
                                this.request_close_tab(index, window, cx);
                            }
                        }))
                        .child(Icon::new(IconName::X).xsmall()),
                )
                .into_any_element();
            tabs.push(tab);
        }

        div()
            .id("tabs-bar")
            .w_full()
            .h(px(32.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .bg(rgb(pal.bar_bg))
            .border_b_1()
            .border_color(rgb(pal.border))
            .overflow_hidden()
            .children(tabs)
            .child(icon_button(
                &pal,
                "btn-tab-new",
                IconName::Plus,
                i18n::TOOLTIP_NEW,
                false,
                cx.listener(|this, _event, window, cx| this.new_untitled(window, cx)),
            ))
            .into_any_element()
    }

    /// 当前文档的编辑 / 分屏 / 预览区域。
    fn render_pane(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.palette();
        let Some(index) = self.workspace.active_index() else {
            return div().into_any_element();
        };
        let (doc_id, text_empty, large, headings, base_dir) = {
            let doc = &self.workspace.docs[index];
            let base_dir: Option<PathBuf> = doc
                .path
                .as_ref()
                .and_then(|path| path.parent().map(|dir| dir.to_path_buf()));
            (
                doc.id,
                doc.text().is_empty(),
                is_large_text(doc.text()),
                doc.outline().to_vec(),
                base_dir,
            )
        };
        let Some(editor) = self.editors.get(&doc_id).cloned() else {
            return div().into_any_element();
        };
        let Some(preview_state) = self.previews.get(&doc_id).cloned() else {
            return div().into_any_element();
        };

        match self.view_mode {
            ViewMode::Edit => div()
                .size_full()
                .flex()
                .child(self.render_editor_pane(doc_id, &editor, cx))
                .into_any_element(),
            ViewMode::Preview => div()
                .size_full()
                .flex()
                .child(self.render_preview_pane(
                    doc_id,
                    &preview_state,
                    base_dir,
                    text_empty,
                    large,
                    &headings,
                    cx,
                ))
                .into_any_element(),
            ViewMode::Split => div()
                .size_full()
                .flex()
                .child(self.render_editor_pane(doc_id, &editor, cx))
                .child(div().w(px(1.)).h_full().flex_shrink_0().bg(rgb(pal.border)))
                .child(self.render_preview_pane(
                    doc_id,
                    &preview_state,
                    base_dir,
                    text_empty,
                    large,
                    &headings,
                    cx,
                ))
                .into_any_element(),
        }
    }

    fn render_editor_pane(
        &self,
        doc_id: u64,
        editor: &Entity<EditorState>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let app = cx.entity();
        let doc_path = self
            .workspace
            .docs
            .iter()
            .find(|doc| doc.id == doc_id)
            .and_then(|doc| doc.path.clone());
        let editor_view = Editor::new(editor)
            .bordered(false)
            .appearance(false)
            .h(relative(1.))
            .text_size(px(self.font_size))
            .on_paste(
                move |item: &ClipboardItem, window: &mut Window, cx: &mut App| {
                    let payloads = collect_clipboard_images(item);
                    if payloads.is_empty() {
                        return false;
                    }
                    let Some(doc_path) = doc_path.clone() else {
                        app.update(cx, |app, cx| {
                            app.set_error(i18n::NOTICE_IMAGE_NEEDS_SAVE, cx);
                        });
                        return true;
                    };
                    match fs::images::save_images(&doc_path, &payloads) {
                        Ok(links) => {
                            let markdown = links.join("\n");
                            app.update(cx, |app, cx| {
                                app.insert_markdown_at_cursor(doc_id, &markdown, window, cx);
                            });
                        }
                        Err(err) => {
                            app.update(cx, |app, cx| app.set_error(err, cx));
                        }
                    }
                    true
                },
            );
        div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(editor_view)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_preview_pane(
        &self,
        doc_id: u64,
        preview_state: &Entity<TextViewState>,
        base_dir: Option<PathBuf>,
        text_empty: bool,
        large: bool,
        headings: &[Heading],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pal = self.palette();
        if text_empty {
            return div()
                .flex_1()
                .min_w(px(0.))
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    Icon::new(IconName::BookOpen)
                        .large()
                        .text_color(rgb(pal.muted)),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(pal.muted))
                        .child(i18n::PREVIEW_PLACEHOLDER),
                )
                .into_any_element();
        }
        if large {
            return div()
                .flex_1()
                .min_w(px(0.))
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .px_6()
                .child(
                    Icon::new(IconName::FileText)
                        .large()
                        .text_color(rgb(pal.muted)),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(pal.muted))
                        .child(i18n::PREVIEW_LARGE_FILE),
                )
                .into_any_element();
        }

        let app_jump = cx.entity();
        let on_jump: preview::toc::JumpFn = Arc::new(move |line, window, cx| {
            app_jump.update(cx, |app, cx| app.jump_to_outline(line, window, cx));
        });
        let app_toggle = cx.entity();
        let on_task_toggle: preview::TaskToggleFn = Arc::new(move |event, window, cx| {
            app_toggle.update(cx, |app, cx| {
                app.toggle_task(doc_id, event.marker_range(), event.checked(), window, cx);
            });
        });
        let hooks = preview::PreviewHooks {
            on_jump: Some(on_jump),
            on_task_toggle: Some(on_task_toggle),
        };

        // 预览使用 TextView 自带的虚拟滚动（按块），外层只负责居中限制宽度。
        div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .flex()
            .justify_center()
            .child(
                div().h_full().w_full().max_w(px(900.)).child(
                    preview::view(preview_state, base_dir, headings, &hooks)
                        .h_full()
                        .px_6()
                        .py_6()
                        .text_size(px(self.font_size + 1.)),
                ),
            )
            .into_any_element()
    }
}

/// 从剪贴板项目中提取图片：剪贴板位图与指向图片文件的路径。
fn collect_clipboard_images(item: &ClipboardItem) -> Vec<fs::images::ImagePayload> {
    let mut payloads = Vec::new();
    for entry in &item.entries {
        match entry {
            ClipboardEntry::Image(image) => {
                payloads.push(fs::images::ImagePayload {
                    bytes: image.bytes.clone(),
                    extension: image.format.extension().to_string(),
                });
            }
            ClipboardEntry::ExternalPaths(paths) => {
                for path in paths.paths() {
                    let Some(ext) = fs::images::image_extension_for_path(path) else {
                        continue;
                    };
                    if let Ok(bytes) = std::fs::read(path) {
                        payloads.push(fs::images::ImagePayload {
                            bytes,
                            extension: ext.to_string(),
                        });
                    }
                }
            }
            ClipboardEntry::String(_) => {}
        }
    }
    payloads
}
