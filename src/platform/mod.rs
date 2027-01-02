//! 平台 UI 适配：Windows / Linux / macOS 各自负责本平台的窗口外观与控制。
//!
//! - `configure_window`：窗口装饰、透明标题栏、macOS 原生红绿灯位置等
//! - `render_window_controls`：标题栏右侧窗口控制按钮（macOS 由系统绘制，返回空）
//! - `titlebar_leading_inset`：标题栏左侧留给系统控件（macOS 红绿灯）的宽度
//! - `titlebar_drag_area`：标记标题栏可拖动区域（Windows 交给系统命中测试）
//! - `handle_titlebar_double_click`：标题栏双击行为（macOS 遵循系统设置）
//! - `apply_initial_window_state`：创建窗口后应用配置中的最大化（Linux 需主动切换）

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::*;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod linux;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub use linux::*;
