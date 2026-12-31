//! 编辑器封装：gpui-kit `Editor`（源码编辑 + tree-sitter Markdown 高亮）。
//!
//! 只通过稳定公开 API 封装：创建状态、读取文本、聚焦、行号跳转、格式化命令。

use gpui_kit::component::input::{EditorState, InputEvent, Position};
use gpui_kit::{Context as GpuiContext, SharedString, Window};

/// tree-sitter Markdown 语言名（由 gpui-kit 的 tree-sitter-markdown 特性注册）。
pub const MARKDOWN_LANGUAGE: &str = "markdown";

/// 创建 Markdown 编辑器状态：源码高亮、软换行、隐藏行号与代码折叠（贴近 Typora 观感）。
pub fn create_state(
    text: impl Into<SharedString>,
    placeholder: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut GpuiContext<EditorState>,
) -> EditorState {
    EditorState::new(window, cx)
        .language(MARKDOWN_LANGUAGE)
        .default_value(text)
        .soft_wrap(true)
        .line_number(false)
        .folding(false)
        .placeholder(placeholder)
}

/// 该事件是否为文本变更（只有 `Change` 需要同步预览与脏标记）。
pub fn is_change(event: &InputEvent) -> bool {
    matches!(event, InputEvent::Change)
}

/// 读取编辑器当前全文。
pub fn text_of(state: &EditorState) -> String {
    state.value().to_string()
}

/// 把光标移动到指定行（0 起始）行首并聚焦。
pub fn jump_to_line(
    state: &mut EditorState,
    line: usize,
    window: &mut Window,
    cx: &mut GpuiContext<EditorState>,
) {
    let line = u32::try_from(line).unwrap_or(u32::MAX);
    state.set_cursor_position(Position::new(line, 0), window, cx);
}

/// 编辑器当前顶部可见行（0 起始）；尚未排版时为 `None`。
pub fn top_visible_row(state: &EditorState) -> Option<usize> {
    state.visible_row_range().map(|range| range.start)
}

/// 编辑区滚动到指定行（顶部留少量边距），供同步滚动使用。
///
/// 目标行当前可见时精确对齐并返回 `true`；不可见时先以当前可见行为锚点
///（距离过远则按行号比例）估算一个滚动位置并返回 `false`，调用方应隔帧
/// 重试以逐步逼近目标行。
pub fn scroll_to_line(
    state: &mut EditorState,
    line: usize,
    total_lines: usize,
    cx: &mut GpuiContext<EditorState>,
) -> bool {
    const PADDING: f64 = 12.0;

    let bounds = state.input_bounds();
    let input_top = f64::from(f32::from(bounds.top()));
    let viewport_height = f64::from(f32::from(bounds.size.height));
    let content_height = state.content_height_f64();
    let max_scroll = (content_height - viewport_height).max(0.0);
    if max_scroll <= 0.0 {
        return true;
    }
    let current = state.scroll_y_f64();
    let line_height = state
        .line_height()
        .map(|height| f64::from(f32::from(height)))
        .unwrap_or(20.0);
    let scroll_for_content_y =
        |content_y: f64| -> f64 { (PADDING - content_y).clamp(-max_scroll, 0.0) };

    // 目标行已排版可见：直接精确对齐
    if let Some(row) = state.row_bounds(line) {
        let content_y = f64::from(f32::from(row.top())) - input_top - current;
        let target = scroll_for_content_y(content_y);
        if (target - current).abs() > 0.5 {
            state.set_scroll_y_f64(target, cx);
        }
        return true;
    }

    // 目标行不可见：优先以当前可见行为锚点按行高逼近；距离较远时按行号比例估算
    let estimate = state
        .visible_row_range()
        .filter(|range| !range.is_empty())
        .and_then(|range| {
            let anchor = if line < range.start {
                range.start
            } else {
                range.end - 1
            };
            let rows_between = line as f64 - anchor as f64;
            // 超过两屏时行高估值误差过大，改用全局比例
            if rows_between.abs() * line_height > viewport_height * 2.0 {
                return None;
            }
            let row = state.row_bounds(anchor)?;
            let anchor_y = f64::from(f32::from(row.top())) - input_top - current;
            Some(anchor_y + rows_between * line_height)
        })
        .unwrap_or_else(|| {
            if total_lines > 1 {
                line.min(total_lines - 1) as f64 / (total_lines - 1) as f64 * content_height
            } else {
                0.0
            }
        });

    let target = scroll_for_content_y(estimate);
    if (target - current).abs() > 0.5 {
        state.set_scroll_y_f64(target, cx);
    }
    false
}
