//! macOS 界面部分：系统原生红绿灯 + 透明标题栏；不绘制自绘窗口控制按钮。

use gpui_kit::{
    AnyElement, App, TitlebarOptions, Window, WindowDecorations, WindowOptions, point, px,
};

use crate::theme::Palette;

/// 标题栏左侧留白：为 macOS 原生红绿灯预留位置。
pub fn titlebar_leading_inset() -> f32 {
    78.0
}

/// 标记标题栏可拖动区域：macOS 由 `Window::start_window_move` 处理，无需额外标记。
pub fn titlebar_drag_area<E>(element: E) -> E {
    element
}

/// 配置 macOS 窗口：透明标题栏，原生红绿灯定位在自绘顶栏内。
pub fn configure_window(options: &mut WindowOptions, title: &str) {
    options.window_decorations = Some(WindowDecorations::Client);
    options.app_id = Some("markreader".into());
    options.titlebar = Some(TitlebarOptions {
        title: Some(title.to_string().into()),
        appears_transparent: true,
        traffic_light_position: Some(point(px(10.), px(14.))),
    });
    options.app_owns_titlebar_drag = true;
}

/// 标题栏双击：遵循 macOS 系统偏好（最小化 / 缩放 / 无操作）。
pub fn handle_titlebar_double_click(window: &mut Window) {
    window.titlebar_double_click();
}

/// 创建窗口时由平台直接应用 `WindowBounds::Maximized`，无需额外切换。
pub fn apply_initial_window_state(_window: &mut Window, _maximized: bool) {}

/// macOS 的窗口控制由系统红绿灯绘制，不渲染自绘按钮。
pub fn render_window_controls(
    _pal: &Palette,
    _maximized: bool,
    _on_close: impl Fn(&mut Window, &mut App) + 'static,
) -> Vec<AnyElement> {
    Vec::new()
}
