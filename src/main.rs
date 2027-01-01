#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use gpui_kit::prelude::*;
use gpui_kit::{App, Bounds, KeyBinding, WindowBounds, WindowOptions, point, px, size};

use markreader::actions::*;
use markreader::app::MarkReaderApp;
use markreader::i18n;
use markreader::theme;

fn main() {
    // 命令行参数：文件直接打开；目录作为工作区。
    let initial: Option<PathBuf> = std::env::args()
        .nth(1)
        .filter(|arg| !arg.starts_with('-'))
        .map(PathBuf::from);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let config = markreader::config::load();
            let dark = config.effective_dark();
            let custom_palette = config
                .custom_theme
                .as_ref()
                .map(|theme| theme.resolve(theme_palette(dark)));
            theme::apply_theme_with_palette(dark, custom_palette, None, cx);
            bind_keys(cx);
            cx.set_app_identity("MarkReader.MarkReader", i18n::APP_NAME);

            // 恢复上次窗口几何（位置 / 尺寸 / 最大化），首次启动则用默认尺寸居中
            let bounds = match config.window {
                Some(geometry) if geometry.width > 0. && geometry.height > 0. => {
                    let inner = Bounds::new(
                        point(px(geometry.x), px(geometry.y)),
                        size(px(geometry.width), px(geometry.height)),
                    );
                    if geometry.maximized {
                        WindowBounds::Maximized(inner)
                    } else {
                        WindowBounds::Windowed(inner)
                    }
                }
                _ => WindowBounds::Windowed(Bounds::centered(None, size(px(1280.), px(820.)), cx)),
            };
            let mut options = WindowOptions {
                window_bounds: Some(bounds),
                window_min_size: Some(size(px(720.), px(480.))),
                ..Default::default()
            };
            markreader::platform::configure_window(&mut options, i18n::APP_NAME);
            let initial = initial.clone();
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| MarkReaderApp::new(window, cx, initial.clone()))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

/// 根据深色模式选择基础内置调色板。
fn theme_palette(dark: bool) -> markreader::theme::Palette {
    markreader::theme::Palette::for_dark(dark)
}

/// 应用级快捷键（全局生效，编辑区内的 Ctrl+F / Ctrl+H 查找替换由 Editor 自带）。
///
/// 可通过 `config.json` 的 `keybindings` 覆盖默认按键（动作名 → 按键串），重启生效。
fn bind_keys(cx: &mut App) {
    let config = markreader::config::load();
    // KeyBinding 要求按键串为 'static str；配置只在启动时读取一次，
    // 这里把自定义按键串泄为静态字符串（每次启动只有几条，可忽略）。
    let key = |action: &str, default: &'static str| -> &'static str {
        match config.keybindings.get(action) {
            Some(value) => Box::leak(value.clone().into_boxed_str()),
            None => default,
        }
    };
    cx.bind_keys([
        KeyBinding::new(key("new_file", "ctrl-n"), NewFile, None),
        KeyBinding::new(key("open_file", "ctrl-o"), OpenFile, None),
        KeyBinding::new(key("open_folder", "ctrl-shift-o"), OpenFolder, None),
        KeyBinding::new(key("save", "ctrl-s"), Save, None),
        KeyBinding::new(key("save_as", "ctrl-shift-s"), SaveAs, None),
        KeyBinding::new(key("close_tab", "ctrl-w"), CloseTab, None),
        KeyBinding::new(key("toggle_sidebar", "ctrl-shift-b"), ToggleSidebar, None),
        KeyBinding::new(key("toggle_outline", "ctrl-shift-l"), ToggleOutline, None),
        KeyBinding::new(key("toggle_theme", "ctrl-shift-t"), ToggleTheme, None),
        KeyBinding::new(key("cycle_view_mode", "ctrl-shift-v"), CycleViewMode, None),
        KeyBinding::new(key("export_html", "ctrl-shift-e"), ExportHtml, None),
        KeyBinding::new(key("export_pdf", "ctrl-shift-p"), ExportPdf, None),
        KeyBinding::new(key("open_settings", "ctrl-,"), OpenSettings, None),
        KeyBinding::new(key("zoom_in", "ctrl-="), ZoomIn, None),
        KeyBinding::new(key("zoom_out", "ctrl--"), ZoomOut, None),
        KeyBinding::new(key("zoom_reset", "ctrl-0"), ZoomReset, None),
        KeyBinding::new(key("quit", "ctrl-q"), Quit, None),
    ]);
}
