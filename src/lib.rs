//! MarkReader 核心库：Markdown 工具函数与 GPUI 界面。
//!
//! 分层（见 `doc/plan.md`）：
//! - `app/`：根视图、布局、命令分发、快捷键与窗口状态
//! - `platform/`：按平台（Windows / Linux / macOS）拆分的窗口外观与控件
//! - `workspace/`：会话（文档集合）、文件树、最近文件
//! - `document/`：文档模型（内容、脏标记、行索引、编码与换行）
//! - `editor/`：gpui-kit `Editor` 封装
//! - `parse/`：Markdown 解析（GFM 选项、大纲、字数、块级列表）
//! - `preview/`：gpui-kit `TextView` 封装
//! - `export/`：HTML 导出
//! - `fs/`：文件读写
//! - `config/`：配置读写
//! - `theme/`：亮 / 暗主题配色
//! - `i18n/`：界面文案

pub mod actions;
pub mod app;
pub mod config;
pub mod document;
pub mod editor;
pub mod export;
pub mod fs;
pub mod i18n;
pub mod parse;
pub mod platform;
pub mod preview;
pub mod theme;
pub mod workspace;
