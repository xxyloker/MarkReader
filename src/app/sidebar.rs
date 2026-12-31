//! 侧栏：工作区文件树、文档大纲、最近文件。

use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, IntoElement, MouseButton, SharedString, TestSupportExt as _, Window, div,
    px, rgb,
};

use super::MarkReaderApp;
use super::chrome::{icon_button, text_button};
use crate::i18n;
use crate::theme::Palette;
use crate::workspace::{FileEntry, SidebarTab};

impl MarkReaderApp {
    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.palette();
        let active_path: Option<PathBuf> =
            self.workspace.active_doc().and_then(|doc| doc.path.clone());

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(36.))
            .px_2()
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(pal.border))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(text_button(
                        &pal,
                        "sidebar-tab-files",
                        i18n::SIDEBAR_FILES,
                        self.workspace.sidebar_tab == SidebarTab::Files,
                        cx.listener(|this, _event, _window, cx| {
                            this.set_sidebar_tab(SidebarTab::Files, cx);
                        }),
                    ))
                    .child(text_button(
                        &pal,
                        "sidebar-tab-outline",
                        i18n::SIDEBAR_OUTLINE,
                        self.workspace.sidebar_tab == SidebarTab::Outline,
                        cx.listener(|this, _event, _window, cx| {
                            this.set_sidebar_tab(SidebarTab::Outline, cx);
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .child(icon_button(
                        &pal,
                        "sidebar-open-folder",
                        IconName::FolderOpen,
                        i18n::TOOLTIP_OPEN_FOLDER,
                        false,
                        cx.listener(|this, _event, window, cx| {
                            this.prompt_open_folder(window, cx);
                        }),
                    ))
                    .child(icon_button(
                        &pal,
                        "sidebar-refresh",
                        IconName::RefreshCw,
                        "刷新文件树",
                        false,
                        cx.listener(|this, _event, _window, cx| {
                            this.workspace.refresh_tree();
                            cx.notify();
                        }),
                    )),
            );

        let footer = match (&self.workspace.folder, self.workspace.sidebar_tab) {
            (Some(folder), SidebarTab::Files) => {
                let name = crate::fs::file_name(folder);
                Some(
                    div()
                        .flex_shrink_0()
                        .px_3()
                        .py_1p5()
                        .border_t_1()
                        .border_color(rgb(pal.border))
                        .text_xs()
                        .text_color(rgb(pal.muted))
                        .truncate()
                        .child(name)
                        .into_any_element(),
                )
            }
            _ => None,
        };

        let content: AnyElement = match self.workspace.sidebar_tab {
            SidebarTab::Files => self.render_files_panel(&pal, active_path.as_deref(), cx),
            SidebarTab::Outline => self.render_outline_panel(&pal, cx),
        };

        div()
            .id("sidebar")
            .w(px(256.))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(rgb(pal.sidebar_bg))
            .border_r_1()
            .border_color(rgb(pal.border))
            .child(header)
            .child(
                div()
                    .id("sidebar-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_y_scrollbar()
                    .flex()
                    .flex_col()
                    .py_1()
                    .child(content),
            )
            .children(footer)
            .into_any_element()
    }

    fn render_files_panel(
        &self,
        pal: &Palette,
        active_path: Option<&Path>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.workspace.folder.is_some() {
            let mut rows: Vec<AnyElement> = Vec::new();
            self.collect_tree_rows(&self.workspace.tree, 0, pal, active_path, &mut rows, cx);
            if rows.is_empty() {
                return empty_hint(pal, "文件夹中没有 Markdown 文件");
            }
            return div().flex().flex_col().children(rows).into_any_element();
        }

        // 未打开工作区：展示最近文件
        let mut rows: Vec<AnyElement> = Vec::new();
        for path in self.workspace.recent.iter().take(12) {
            if !path.is_file() {
                continue;
            }
            let name = crate::fs::file_name(path);
            let path = path.clone();
            rows.push(
                div()
                    .id(SharedString::from(format!(
                        "sidebar-recent:{}",
                        path.display()
                    )))
                    .test_support()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .h(px(26.))
                    .mx_1()
                    .px_2()
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(rgb(pal.fg))
                    .hover(|style| style.bg(rgb(pal.hover)))
                    .on_mouse_down(MouseButton::Left, |_event, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(move |this, _event, window, cx| {
                        this.open_path(path.clone(), true, window, cx);
                    }))
                    .child(
                        Icon::new(IconName::FileText)
                            .small()
                            .text_color(rgb(pal.muted)),
                    )
                    .child(div().truncate().child(name))
                    .into_any_element(),
            );
        }
        if rows.is_empty() {
            return empty_hint(pal, i18n::WELCOME_EMPTY_RECENT);
        }
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .px_3()
                    .pt_1()
                    .pb_1()
                    .text_xs()
                    .text_color(rgb(pal.muted))
                    .child(i18n::WELCOME_RECENT),
            )
            .children(rows)
            .into_any_element()
    }

    fn collect_tree_rows(
        &self,
        entries: &[FileEntry],
        depth: usize,
        pal: &Palette,
        active_path: Option<&Path>,
        out: &mut Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) {
        for entry in entries {
            out.push(self.tree_row(entry, depth, pal, active_path, cx));
            if entry.is_dir && entry.expanded {
                self.collect_tree_rows(&entry.children, depth + 1, pal, active_path, out, cx);
            }
        }
    }

    fn tree_row(
        &self,
        entry: &FileEntry,
        depth: usize,
        pal: &Palette,
        active_path: Option<&Path>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_active = !entry.is_dir && active_path == Some(entry.path.as_path());
        let hover_bg = rgb(pal.hover);
        let active_bg = rgb(pal.selected);
        let id = SharedString::from(format!("tree:{}", entry.path.display()));
        let path = entry.path.clone();
        let is_dir = entry.is_dir;
        let name = entry.name.clone();

        let base = div()
            .id(id)
            .test_support()
            .flex()
            .items_center()
            .gap_1p5()
            .h(px(26.))
            .mx_1()
            .pl(px(4. + depth as f32 * 14.))
            .pr_2()
            .rounded_md()
            .cursor_pointer()
            .text_sm()
            .text_color(rgb(if is_active { pal.accent } else { pal.fg }))
            .aria_label(name.clone())
            .hover(move |style| style.bg(hover_bg))
            .on_mouse_down(MouseButton::Left, |_event, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(cx.listener(move |this, _event, window, cx| {
                if is_dir {
                    this.workspace.toggle_dir(&path);
                    cx.notify();
                } else {
                    this.open_path(path.clone(), true, window, cx);
                }
            }));

        let base = if is_active { base.bg(active_bg) } else { base };

        if entry.is_dir {
            let chevron = if entry.expanded {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            };
            let folder = if entry.expanded {
                IconName::FolderOpen
            } else {
                IconName::Folder
            };
            base.child(Icon::new(chevron).xsmall().text_color(rgb(pal.muted)))
                .child(Icon::new(folder).small().text_color(rgb(pal.muted)))
                .child(div().truncate().child(entry.name.clone()))
                .into_any_element()
        } else {
            base.child(div().w(px(16.)).flex_shrink_0())
                .child(
                    Icon::new(IconName::FileText)
                        .small()
                        .text_color(rgb(pal.muted)),
                )
                .child(div().truncate().child(entry.name.clone()))
                .into_any_element()
        }
    }

    fn render_outline_panel(&self, pal: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(doc) = self.workspace.active_doc() else {
            return empty_hint(pal, i18n::SIDEBAR_OUTLINE_EMPTY);
        };
        if doc.outline().is_empty() {
            return empty_hint(pal, i18n::SIDEBAR_OUTLINE_EMPTY);
        }

        let rows: Vec<AnyElement> = doc
            .outline()
            .iter()
            .map(|heading| {
                let line = heading.line;
                let level = heading.level;
                let title = heading.title.clone();
                let hover_bg = rgb(pal.hover);
                div()
                    .id(SharedString::from(format!("outline:{line}:{title}")))
                    .test_support()
                    .flex()
                    .items_center()
                    .h(px(26.))
                    .mx_1()
                    .pl(px(8. + level.saturating_sub(1) as f32 * 12.))
                    .pr_2()
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(rgb(if level <= 1 { pal.fg } else { pal.muted }))
                    .aria_label(title.clone())
                    .hover(move |style| style.bg(hover_bg))
                    .on_mouse_down(MouseButton::Left, |_event, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(move |this, _event, window, cx| {
                        this.jump_to_outline(line, window, cx);
                    }))
                    .child(div().truncate().child(title))
                    .into_any_element()
            })
            .collect();

        div().flex().flex_col().children(rows).into_any_element()
    }

    /// 点击大纲条目：把编辑器光标跳到对应行。
    pub(super) fn jump_to_outline(
        &mut self,
        line: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.workspace.active_id() else {
            return;
        };
        if let Some(editor) = self.editors.get(&id) {
            editor.update(cx, |state, cx| {
                crate::editor::jump_to_line(state, line, window, cx);
            });
        }
        cx.notify();
    }
}

fn empty_hint(pal: &Palette, text: &'static str) -> AnyElement {
    div()
        .px_3()
        .py_4()
        .text_xs()
        .text_color(rgb(pal.muted))
        .child(text)
        .into_any_element()
}
