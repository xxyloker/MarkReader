//! Windows 界面部分：自绘标题栏与 Windows 风格窗口控制按钮。

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, MouseButton, TestSupportExt as _, TitlebarOptions, Window, WindowDecorations,
    WindowOptions, div, px, rgb,
};

use crate::theme::Palette;

/// 标题栏左侧留白：Windows 无系统流量灯。
pub fn titlebar_leading_inset() -> f32 {
    0.0
}

/// 配置 Windows 窗口：自绘标题栏 + 可拖拽标题栏区域。
pub fn configure_window(options: &mut WindowOptions, title: &str) {
    options.window_decorations = Some(WindowDecorations::Client);
    options.app_id = Some("markreader".into());
    options.titlebar = Some(TitlebarOptions {
        title: Some(title.to_string().into()),
        appears_transparent: true,
        traffic_light_position: None,
    });
    options.app_owns_titlebar_drag = true;
}

/// 标题栏双击：Windows 下最大化 / 还原。
pub fn handle_titlebar_double_click(window: &mut Window) {
    window.zoom_window();
}

/// 渲染 Windows 窗口控制按钮（最小化 / 最大化 / 关闭）。
pub fn render_window_controls(pal: &Palette, maximized: bool) -> Vec<AnyElement> {
    vec![
        window_control(pal, "win-min", "—", "最小化", false, |window, _cx| {
            window.minimize_window()
        }),
        window_control(
            pal,
            "win-max",
            if maximized { "❐" } else { "□" },
            "最大化",
            false,
            |window, _cx| window.zoom_window(),
        ),
        window_control(pal, "win-close", "×", "关闭", true, |window, _cx| {
            window.remove_window()
        }),
    ]
}

/// 窗口控制按钮（Windows 风格：方角、关闭按钮悬停红色）。
fn window_control(
    pal: &Palette,
    id: &'static str,
    symbol: &'static str,
    label: &'static str,
    close: bool,
    action: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover_bg = if close {
        rgb(0xe81123)
    } else {
        rgb(pal.topbar_hover)
    };
    let active_bg = if close {
        rgb(0xc50f1f)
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
        .w(px(40.))
        .h(px(28.))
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
