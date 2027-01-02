//! Windows 界面部分：自绘标题栏与 Windows 风格窗口控制按钮。

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, MouseButton, Role, TestSupportExt as _, TitlebarOptions, Window,
    WindowControlArea, WindowDecorations, WindowOptions, div, px, rgb,
};

use crate::theme::Palette;

/// 标题栏左侧留白：Windows 无系统流量灯。
pub fn titlebar_leading_inset() -> f32 {
    0.0
}

/// 标记标题栏可拖动区域。
///
/// `Window::start_window_move` 在 Windows 平台是空实现，拖动必须交给系统：
/// 命中测试返回 `HTCAPTION` 后，拖动、双击最大化、窗口贴靠与系统菜单都由 Windows 接管。
pub fn titlebar_drag_area<E: InteractiveElement>(element: E) -> E {
    element.window_control_area(WindowControlArea::Drag)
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

/// 标题栏双击：Windows 下由系统在可拖动区处理（最大化 / 还原），
/// GPUI 侧不再介入——`zoom_window()` 只能最大化，无法还原。
pub fn handle_titlebar_double_click(_window: &mut Window) {}

/// 创建窗口时由平台直接应用 `WindowBounds::Maximized`，无需额外切换。
pub fn apply_initial_window_state(_window: &mut Window, _maximized: bool) {}

/// 渲染 Windows 窗口控制按钮（最小化 / 最大化 / 关闭）。
///
/// 三个按钮交给系统处理：命中测试返回 `HTMINBUTTON` / `HTMAXBUTTON` / `HTCLOSE`，
/// 点击由 Windows 接管（最大化 / 还原能正确切换）。`on_close` 在 Windows 不参与：
/// 关闭经 `WM_CLOSE` 走应用注册的 `on_window_should_close`，同样不缺确认。
pub fn render_window_controls(
    pal: &Palette,
    maximized: bool,
    _on_close: impl Fn(&mut Window, &mut App) + 'static,
) -> Vec<AnyElement> {
    vec![
        window_control(pal, "win-min", "—", "最小化", false, WindowControlArea::Min),
        window_control(
            pal,
            "win-max",
            if maximized { "❐" } else { "□" },
            if maximized { "还原" } else { "最大化" },
            false,
            WindowControlArea::Max,
        ),
        window_control(
            pal,
            "win-close",
            "×",
            "关闭",
            true,
            WindowControlArea::Close,
        ),
    ]
}

/// 窗口控制按钮（Windows 风格：方角、关闭按钮悬停红色）。
fn window_control(
    pal: &Palette,
    id: &'static str,
    symbol: &'static str,
    label: &'static str,
    close: bool,
    area: WindowControlArea,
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
        .role(Role::Button)
        .window_control_area(area)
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
        // 只阻止默认行为，不 `stop_propagation`：事件必须冒泡到平台，
        // 平台才会按 `HTMINBUTTON` / `HTMAXBUTTON` / `HTCLOSE` 处理点击。
        .on_mouse_down(MouseButton::Left, |_event, window, _cx| {
            window.prevent_default();
        })
        .child(symbol.to_string())
        .into_any_element()
}
