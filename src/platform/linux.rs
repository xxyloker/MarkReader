//! Linux 界面部分：客户端装饰（自行绘制标题栏与窗口控制按钮）。

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, MouseButton, TestSupportExt as _, TitlebarOptions, Window, WindowDecorations,
    WindowOptions, div, px, rgb,
};

use crate::theme::Palette;

/// 标题栏左侧留白：Linux 无系统流量灯。
pub fn titlebar_leading_inset() -> f32 {
    0.0
}

/// 标记标题栏可拖动区域：Linux 由 `Window::start_window_move` 处理，无需额外标记。
pub fn titlebar_drag_area<E>(element: E) -> E {
    element
}

/// 配置 Linux 窗口：客户端装饰 + 自绘透明标题栏。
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

/// 标题栏双击：Linux 下最大化 / 还原。
pub fn handle_titlebar_double_click(window: &mut Window) {
    window.zoom_window();
}

/// gpui 的 X11 / Wayland 后端创建窗口时不应用 `WindowBounds::Maximized`，
/// 上次退出时最大化的话需要主动切换一次。
pub fn apply_initial_window_state(window: &mut Window, maximized: bool) {
    if maximized {
        window.zoom_window();
    }
}

/// 渲染 Linux 窗口控制按钮（最小化 / 最大化 / 关闭）。
///
/// `on_close` 由应用提供，先过脏文档确认再关窗（直接 `remove_window` 会跳过确认）。
pub fn render_window_controls(
    pal: &Palette,
    maximized: bool,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
) -> Vec<AnyElement> {
    vec![
        window_control(pal, "win-min", "—", "最小化", false, |window, _cx| {
            window.minimize_window()
        }),
        window_control(
            pal,
            "win-max",
            if maximized { "❐" } else { "□" },
            if maximized { "还原" } else { "最大化" },
            false,
            |window, _cx| window.zoom_window(),
        ),
        window_control(pal, "win-close", "×", "关闭", true, move |window, cx| {
            on_close(window, cx)
        }),
    ]
}

/// 窗口控制按钮（Linux 风格：圆角、悬停高亮，关闭按钮红色）。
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
