//! 窗口外框：顶栏（标题 + 工具按钮 + 视图切换 + 窗口控制）、状态栏、欢迎页。

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, FontWeight, IntoElement, MouseButton,
    TestSupportExt as _, Window, div, px, rgb,
};

use super::{MarkReaderApp, ViewMode};
use crate::i18n;
use crate::theme::Palette;
use crate::workspace::SidebarTab;

/// 顶栏 / 侧栏通用的小图标按钮。
pub(super) fn icon_button(
    pal: &Palette,
    id: &'static str,
    icon: IconName,
    label: &'static str,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover_bg = rgb(pal.topbar_hover);
    let active_bg = rgb(pal.selected);
    let fg = if active { rgb(pal.accent) } else { rgb(pal.fg) };
    let base = div()
        .id(id)
        .test_support()
        .flex()
        .items_center()
        .justify_center()
        .w(px(30.))
        .h(px(28.))
        .flex_shrink_0()
        .rounded_md()
        .cursor_pointer()
        .text_color(fg)
        .aria_label(label)
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .on_mouse_down(MouseButton::Left, |_event, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_click(event, window, cx);
        })
        .child(Icon::new(icon).small());

    if active {
        base.bg(active_bg).into_any_element()
    } else {
        base.into_any_element()
    }
}

/// 顶栏里的小号文字按钮（用于文件 / 视图切换等）。
pub(super) fn text_button(
    pal: &Palette,
    id: &'static str,
    label: &'static str,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover_bg = rgb(pal.topbar_hover);
    let active_bg = rgb(pal.selected);
    let fg = if active {
        rgb(pal.accent)
    } else {
        rgb(pal.muted)
    };
    let base = div()
        .id(id)
        .test_support()
        .flex()
        .items_center()
        .justify_center()
        .h(px(26.))
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .text_xs()
        .text_color(fg)
        .aria_label(label)
        .hover(move |style| style.bg(hover_bg).text_color(rgb(pal.fg)))
        .on_mouse_down(MouseButton::Left, |_event, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_click(event, window, cx);
        })
        .child(label);
    if active {
        base.bg(active_bg).into_any_element()
    } else {
        base.into_any_element()
    }
}

fn divider(pal: &Palette) -> AnyElement {
    div()
        .w(px(1.))
        .h(px(18.))
        .mx_1()
        .flex_shrink_0()
        .bg(rgb(pal.border))
        .into_any_element()
}

/// 窗口控制按钮（最小化 / 最大化 / 关闭）。
fn window_control(
    pal: &Palette,
    id: &'static str,
    symbol: &'static str,
    label: &'static str,
    close: bool,
    action: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover_bg = if close {
        rgb(0xc0392b)
    } else {
        rgb(pal.topbar_hover)
    };
    let active_bg = if close {
        rgb(0xa93226)
    } else {
        rgb(pal.selected)
    };
    let hover_fg = if close { rgb(0xffffff) } else { rgb(pal.fg) };
    div()
        .id(id)
        .test_support()
        .flex()
        .items_center()
        .justify_center()
        .w(px(34.))
        .h(px(28.))
        .rounded_md()
        .text_size(px(14.))
        .text_color(rgb(pal.fg))
        .aria_label(label)
        .hover(move |style| style.bg(hover_bg).text_color(hover_fg))
        .active(move |style| style.bg(active_bg).text_color(hover_fg))
        .on_mouse_down(MouseButton::Left, |_event, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |_event, window, cx| {
            cx.stop_propagation();
            action(window, cx);
        })
        .child(symbol.to_string())
        .into_any_element()
}

impl MarkReaderApp {
    /// 顶部标题栏：品牌、文件操作、文档标题、视图切换、主题与窗口控制。
    pub(super) fn render_topbar(&self, maximized: bool, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.palette();

        let active = self
            .workspace
            .active_doc()
            .map(|doc| (doc.title.clone(), doc.is_dirty()));
        let title_block = match active {
            Some((title, dirty)) => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_1()
                .min_w(px(0.))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(pal.fg))
                        .truncate()
                        .child(title),
                )
                .when(dirty, |this| {
                    this.child(
                        div()
                            .flex_shrink_0()
                            .w(px(7.))
                            .h(px(7.))
                            .rounded_full()
                            .bg(rgb(pal.accent)),
                    )
                }),
            None => div().flex().items_center().justify_center().child(
                div()
                    .text_sm()
                    .text_color(rgb(pal.muted))
                    .child(i18n::APP_TAGLINE),
            ),
        };

        let mode_buttons = [
            (ViewMode::Edit, "mode-edit"),
            (ViewMode::Split, "mode-split"),
            (ViewMode::Preview, "mode-preview"),
        ]
        .into_iter()
        .map(|(mode, id)| {
            text_button(
                &pal,
                id,
                mode.label(),
                self.view_mode == mode,
                cx.listener(move |this, _event, _window, cx| {
                    this.set_view_mode(mode, cx);
                }),
            )
        })
        .collect::<Vec<_>>();

        let theme_icon = if self.dark {
            IconName::Sun
        } else {
            IconName::Moon
        };
        let outline_active =
            self.sidebar_visible && self.workspace.sidebar_tab == SidebarTab::Outline;

        div()
            .id("titlebar")
            .w_full()
            .h(px(42.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .bg(rgb(pal.bar_bg))
            .border_b_1()
            .border_color(rgb(pal.border))
            .on_mouse_down(MouseButton::Left, |_event, window, _cx| {
                if !window.default_prevented() {
                    window.start_window_move();
                }
            })
            .on_click(|event, window, _cx| {
                if event.click_count() == 2 {
                    window.zoom_window();
                }
            })
            // 品牌
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .pl_1()
                    .pr_1()
                    .child(
                        Icon::new(IconName::BookOpen)
                            .small()
                            .text_color(rgb(pal.accent)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(i18n::APP_NAME),
                    ),
            )
            .child(divider(&pal))
            // 文件操作
            .child(icon_button(
                &pal,
                "btn-new",
                IconName::FilePlus,
                i18n::TOOLTIP_NEW,
                false,
                cx.listener(|this, _event, window, cx| this.new_untitled(window, cx)),
            ))
            .child(icon_button(
                &pal,
                "btn-open-file",
                IconName::File,
                i18n::TOOLTIP_OPEN,
                false,
                cx.listener(|this, _event, window, cx| this.prompt_open_file(window, cx)),
            ))
            .child(icon_button(
                &pal,
                "btn-open-folder",
                IconName::FolderOpen,
                i18n::TOOLTIP_OPEN_FOLDER,
                false,
                cx.listener(|this, _event, window, cx| this.prompt_open_folder(window, cx)),
            ))
            .child(icon_button(
                &pal,
                "btn-save",
                IconName::Save,
                i18n::TOOLTIP_SAVE,
                false,
                cx.listener(|this, _event, window, cx| this.save_active(window, cx)),
            ))
            .child(icon_button(
                &pal,
                "btn-export",
                IconName::FileDown,
                i18n::TOOLTIP_EXPORT_HTML,
                false,
                cx.listener(|this, _event, window, cx| this.export_active_html(window, cx)),
            ))
            .child(icon_button(
                &pal,
                "btn-export-pdf",
                IconName::Printer,
                i18n::TOOLTIP_EXPORT_PDF,
                false,
                cx.listener(|this, _event, window, cx| this.export_active_pdf(window, cx)),
            ))
            .child(divider(&pal))
            .child(icon_button(
                &pal,
                "btn-sidebar",
                IconName::PanelLeft,
                i18n::TOOLTIP_SIDEBAR,
                self.sidebar_visible && self.workspace.sidebar_tab == SidebarTab::Files,
                cx.listener(|this, _event, _window, cx| {
                    if this.sidebar_visible && this.workspace.sidebar_tab == SidebarTab::Files {
                        this.toggle_sidebar(cx);
                    } else if this.sidebar_visible {
                        this.set_sidebar_tab(SidebarTab::Files, cx);
                    } else {
                        this.sidebar_visible = true;
                        this.set_sidebar_tab(SidebarTab::Files, cx);
                    }
                }),
            ))
            .child(icon_button(
                &pal,
                "btn-outline",
                IconName::PanelRight,
                i18n::TOOLTIP_OUTLINE,
                outline_active,
                cx.listener(|this, _event, _window, cx| this.toggle_outline(cx)),
            ))
            // 文档标题（中间可拖动区）
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .justify_center()
                    .px_2()
                    .child(title_block),
            )
            // 视图模式
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .px_1()
                    .rounded_md()
                    .bg(rgb(pal.topbar_hover))
                    .children(mode_buttons),
            )
            .child(divider(&pal))
            .child(icon_button(
                &pal,
                "btn-theme",
                theme_icon,
                i18n::TOOLTIP_THEME,
                false,
                cx.listener(|this, _event, window, cx| this.toggle_theme(window, cx)),
            ))
            .child(icon_button(
                &pal,
                "btn-settings",
                IconName::Settings2,
                i18n::TOOLTIP_SETTINGS,
                self.settings_open,
                cx.listener(|this, _event, _window, cx| this.toggle_settings(cx)),
            ))
            .child(divider(&pal))
            .child(window_control(
                &pal,
                "win-min",
                "—",
                "最小化",
                false,
                |window, _cx| window.minimize_window(),
            ))
            .child(window_control(
                &pal,
                "win-max",
                if maximized { "❐" } else { "□" },
                "最大化",
                false,
                |window, _cx| window.zoom_window(),
            ))
            .child(window_control(
                &pal,
                "win-close",
                "×",
                "关闭",
                true,
                |window, _cx| window.remove_window(),
            ))
            .into_any_element()
    }

    /// 底部状态栏：文件路径 / 状态、提示、字数统计、自动保存与模式。
    pub(super) fn render_statusbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.palette();
        let doc = self.workspace.active_doc();

        let left = match doc {
            Some(doc) => {
                let status = if doc.is_dirty() {
                    i18n::STATUS_UNSAVED
                } else {
                    i18n::STATUS_SAVED
                };
                let path = doc
                    .path
                    .as_ref()
                    .map(|path| super::display_path(path))
                    .unwrap_or_else(|| doc.title.clone());
                format!("{path} · {status}")
            }
            None => String::new(),
        };

        let stats = doc.map(|doc| {
            let stats = doc.stats();
            format!(
                "字数 {} · 字符 {} · 行 {} · 约 {} 分钟",
                stats.words, stats.chars, stats.lines, stats.reading_minutes
            )
        });

        let auto_save_label = format!(
            "{}：{}",
            i18n::STATUS_AUTO_SAVE,
            if self.auto_save {
                i18n::STATUS_DAYS_ON
            } else {
                i18n::STATUS_DAYS_OFF
            }
        );
        let sync_scroll_label = format!(
            "{}：{}",
            i18n::STATUS_SYNC_SCROLL,
            if self.sync_scroll {
                i18n::STATUS_DAYS_ON
            } else {
                i18n::STATUS_DAYS_OFF
            }
        );

        div()
            .id("statusbar")
            .w_full()
            .h(px(26.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .bg(rgb(pal.bar_bg))
            .border_t_1()
            .border_color(rgb(pal.border))
            .text_xs()
            .text_color(rgb(pal.muted))
            .child(div().flex_1().min_w(px(0.)).truncate().child(left))
            .when_some(self.notice.as_ref(), |this, notice| {
                this.child(
                    div()
                        .flex_shrink_0()
                        .text_color(if notice.error {
                            rgb(pal.danger)
                        } else {
                            rgb(pal.success)
                        })
                        .child(notice.text.clone()),
                )
            })
            .when_some(stats, |this, stats| {
                this.child(div().flex_shrink_0().child(stats))
            })
            .child(
                div()
                    .id("status-autosave")
                    .test_support()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .aria_label(auto_save_label.clone())
                    .hover(|style| style.text_color(rgb(pal.fg)))
                    .on_mouse_down(MouseButton::Left, |_event, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.set_auto_save(!this.auto_save, cx);
                    }))
                    .child(auto_save_label),
            )
            .child(
                div()
                    .id("status-sync-scroll")
                    .test_support()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .aria_label(sync_scroll_label.clone())
                    .hover(|style| style.text_color(rgb(pal.fg)))
                    .on_mouse_down(MouseButton::Left, |_event, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.set_sync_scroll(!this.sync_scroll, cx);
                    }))
                    .child(sync_scroll_label),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .child(format!("{} · UTF-8", self.view_mode.label())),
            )
            .into_any_element()
    }

    /// 没有任何文档时的欢迎页：新建 / 打开入口与最近文件。
    pub(super) fn render_welcome(&self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.palette();

        let mut recent_rows: Vec<AnyElement> = Vec::new();
        for path in self.workspace.recent.iter().take(8) {
            if !path.is_file() {
                continue;
            }
            let name = crate::fs::file_name(path);
            let dir = path.parent().map(super::display_path).unwrap_or_default();
            let path = path.clone();
            recent_rows.push(
                div()
                    .id(gpui_kit::SharedString::from(format!(
                        "recent:{}",
                        path.display()
                    )))
                    .test_support()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .w(px(420.))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(pal.hover)))
                    .on_mouse_down(MouseButton::Left, |_event, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(move |this, _event, window, cx| {
                        this.open_path(path.clone(), true, window, cx);
                    }))
                    .child(div().text_sm().text_color(rgb(pal.fg)).child(name))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(pal.muted))
                            .max_w(px(190.))
                            .truncate()
                            .child(dir),
                    )
                    .into_any_element(),
            );
        }

        let recent_block = if recent_rows.is_empty() {
            div()
                .text_xs()
                .text_color(rgb(pal.muted))
                .child(i18n::WELCOME_EMPTY_RECENT)
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(pal.muted))
                        .mb_1()
                        .child(i18n::WELCOME_RECENT),
                )
                .children(recent_rows)
                .into_any_element()
        };

        div()
            .id("welcome")
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_5()
            .overflow_y_scroll()
            .bg(rgb(pal.bg))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(IconName::BookOpen)
                            .large()
                            .text_color(rgb(pal.accent)),
                    )
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(i18n::APP_NAME),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(pal.muted))
                            .child(i18n::APP_TAGLINE),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("welcome-new")
                            .primary()
                            .label(i18n::WELCOME_NEW)
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.new_untitled(window, cx);
                            })),
                    )
                    .child(
                        Button::new("welcome-open")
                            .label(i18n::WELCOME_OPEN)
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.prompt_open_file(window, cx);
                            })),
                    )
                    .child(
                        Button::new("welcome-open-folder")
                            .label(i18n::WELCOME_OPEN_FOLDER)
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.prompt_open_folder(window, cx);
                            })),
                    ),
            )
            .child(recent_block)
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(pal.muted))
                    .child(i18n::WELCOME_HINT),
            )
            .into_any_element()
    }
}
