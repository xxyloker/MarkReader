//! 设置面板：外观、行为、自定义主题、快捷键与预览扩展说明。

use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, MouseButton, SharedString, TestSupportExt as _,
    div, px, relative, rgb, rgba,
};

use super::MarkReaderApp;
use super::chrome::{icon_button, text_button};
use crate::config;
use crate::i18n;
use crate::preview;
use crate::theme::{self, Palette};

/// 快捷键展示条目：（中文说明，配置动作名，默认按键）。
const SHORTCUT_ROWS: &[(&str, &str, &str)] = &[
    ("新建文档", "new_file", "ctrl-n"),
    ("打开文件", "open_file", "ctrl-o"),
    ("保存", "save", "ctrl-s"),
    ("导出 HTML", "export_html", "ctrl-shift-e"),
    ("导出 PDF", "export_pdf", "ctrl-shift-p"),
    ("打开设置", "open_settings", "ctrl-,"),
    ("切换主题", "toggle_theme", "ctrl-shift-t"),
    ("切换视图", "cycle_view_mode", "ctrl-shift-v"),
];

impl MarkReaderApp {
    /// 设置面板遮罩层（渲染在根视图最上层）。
    pub(super) fn render_settings_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.palette();
        let config_path = config::config_path()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "config.json".to_string());

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(46.))
            .flex_shrink_0()
            .px_4()
            .border_b_1()
            .border_color(rgb(pal.border))
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(i18n::SETTINGS_TITLE),
            )
            .child(icon_button(
                &pal,
                "settings-close",
                IconName::X,
                i18n::SETTINGS_CLOSE,
                false,
                cx.listener(|this, _event, _window, cx| this.close_settings(cx)),
            ));

        let content = div()
            .id("settings-scroll")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scrollbar()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(self.settings_appearance(&pal, cx))
            .child(self.settings_behavior(&pal, cx))
            .child(self.settings_shortcuts(&pal))
            .child(self.settings_plugins(&pal));

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_4()
            .py_2()
            .flex_shrink_0()
            .border_t_1()
            .border_color(rgb(pal.border))
            .child(
                div()
                    .min_w(px(0.))
                    .flex_1()
                    .text_xs()
                    .text_color(rgb(pal.muted))
                    .truncate()
                    .child(format!("{} · {config_path}", i18n::SETTINGS_CONFIG_HINT)),
            )
            .child(text_button(
                &pal,
                "settings-done",
                i18n::SETTINGS_CLOSE,
                true,
                cx.listener(|this, _event, _window, cx| this.close_settings(cx)),
            ));

        let panel = div()
            .id("settings-panel")
            .test_support()
            .w(px(600.))
            .max_w(px(720.))
            .max_h(relative(0.9))
            .flex()
            .flex_col()
            .bg(rgb(pal.bg))
            .border_1()
            .border_color(rgb(pal.border))
            .rounded_lg()
            .on_mouse_down(MouseButton::Left, |_event, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(|_event, _window, cx| cx.stop_propagation())
            .child(header)
            .child(content)
            .child(footer);

        div()
            .id("settings-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000066))
            .on_click(cx.listener(|this, _event, _window, cx| this.close_settings(cx)))
            .child(panel)
            .into_any_element()
    }

    fn settings_appearance(&self, pal: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let theme_control = div()
            .flex()
            .flex_wrap()
            .justify_end()
            .items_center()
            .gap_1()
            .children(theme::PRESETS.iter().map(|preset| {
                let id = preset.id;
                text_button(
                    pal,
                    preset.element_id,
                    preset.name,
                    self.theme_id == id,
                    cx.listener(move |this, _event, window, cx| {
                        this.set_theme(id, window, cx);
                    }),
                )
            }))
            .into_any_element();

        let font_control = div()
            .flex()
            .items_center()
            .gap_1()
            .child(text_button(
                pal,
                "set-font-dec",
                "−",
                false,
                cx.listener(|this, _event, _window, cx| {
                    let size = this.font_size - 1.0;
                    this.set_font_size(size, cx);
                }),
            ))
            .child(
                div()
                    .min_w(px(52.))
                    .flex()
                    .justify_center()
                    .text_sm()
                    .text_color(rgb(pal.fg))
                    .child(format!("{:.0} px", self.font_size)),
            )
            .child(text_button(
                pal,
                "set-font-inc",
                "+",
                false,
                cx.listener(|this, _event, _window, cx| {
                    let size = this.font_size + 1.0;
                    this.set_font_size(size, cx);
                }),
            ))
            .into_any_element();

        let custom_on = self.custom_palette.is_some();
        let custom_control = text_button(
            pal,
            "set-custom-theme",
            if custom_on { "开" } else { "关" },
            custom_on,
            cx.listener(|this, _event, window, cx| {
                let next = !this.custom_palette.is_some();
                this.set_custom_theme_enabled(next, window, cx);
            }),
        );

        let custom_hint = div()
            .text_xs()
            .text_color(rgb(pal.muted))
            .child(i18n::SETTINGS_CUSTOM_THEME_HINT)
            .into_any_element();

        section(
            pal,
            i18n::SETTINGS_APPEARANCE,
            vec![
                row(pal, i18n::SETTINGS_THEME, theme_control),
                row(pal, i18n::SETTINGS_FONT_SIZE, font_control),
                row(pal, i18n::SETTINGS_CUSTOM_THEME, custom_control),
                custom_hint,
            ],
        )
    }

    fn settings_behavior(&self, pal: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let auto_save_control = text_button(
            pal,
            "set-auto-save",
            if self.auto_save {
                i18n::STATUS_DAYS_ON
            } else {
                i18n::STATUS_DAYS_OFF
            },
            self.auto_save,
            cx.listener(|this, _event, _window, cx| {
                let next = !this.auto_save;
                this.set_auto_save(next, cx);
            }),
        );
        let sync_control = text_button(
            pal,
            "set-sync-scroll",
            if self.sync_scroll {
                i18n::STATUS_DAYS_ON
            } else {
                i18n::STATUS_DAYS_OFF
            },
            self.sync_scroll,
            cx.listener(|this, _event, _window, cx| {
                let next = !this.sync_scroll;
                this.set_sync_scroll(next, cx);
            }),
        );

        section(
            pal,
            i18n::SETTINGS_BEHAVIOR,
            vec![
                row(pal, i18n::SETTINGS_AUTO_SAVE, auto_save_control),
                row(pal, i18n::SETTINGS_SYNC_SCROLL, sync_control),
            ],
        )
    }

    fn settings_shortcuts(&self, pal: &Palette) -> AnyElement {
        let mut rows: Vec<AnyElement> = SHORTCUT_ROWS
            .iter()
            .map(|(label, action, default)| {
                let binding = self
                    .config
                    .keybindings
                    .get(*action)
                    .cloned()
                    .unwrap_or_else(|| (*default).to_string());
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_sm()
                    .child(div().text_color(rgb(pal.fg)).child(*label))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(pal.muted))
                            .child(SharedString::from(binding)),
                    )
                    .into_any_element()
            })
            .collect();
        rows.push(
            div()
                .text_xs()
                .text_color(rgb(pal.muted))
                .child(i18n::SETTINGS_SHORTCUTS_HINT)
                .into_any_element(),
        );
        section(pal, i18n::SETTINGS_SHORTCUTS, rows)
    }

    fn settings_plugins(&self, pal: &Palette) -> AnyElement {
        let external = preview::registered_preview_plugins();
        let extra_text = if external.is_empty() {
            i18n::SETTINGS_PLUGINS_HINT.to_string()
        } else {
            format!(
                "{}；外部插件：{}",
                i18n::SETTINGS_PLUGINS_HINT,
                external.join("、")
            )
        };
        section(
            pal,
            i18n::SETTINGS_PLUGINS,
            vec![
                div()
                    .text_xs()
                    .text_color(rgb(pal.muted))
                    .child(SharedString::from(extra_text))
                    .into_any_element(),
            ],
        )
    }
}

fn section_title(pal: &Palette, title: &'static str) -> AnyElement {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(pal.muted))
        .child(title)
        .into_any_element()
}

fn section(pal: &Palette, title: &'static str, children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(section_title(pal, title))
        .children(children)
        .into_any_element()
}

fn row(pal: &Palette, label: &'static str, control: AnyElement) -> AnyElement {
    let _ = pal;
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .py_0p5()
        .child(div().text_sm().child(label))
        .child(control)
        .into_any_element()
}
