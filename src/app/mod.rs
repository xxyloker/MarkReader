//! 应用层：根视图、布局、命令分发、快捷键与窗口状态。
//!
//! 数据（文档 / 会话 / 文件树）在 `workspace` 中；这里负责把文档绑定到
//! gpui-kit 的 `Editor`（源码编辑）与 `TextView`（实时预览），并统筹
//! 文件对话框、自动保存、导出与会话恢复。

mod chrome;
mod pane;
mod settings;
mod sidebar;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui_kit::component::input::{EditorState, InputEvent};
use gpui_kit::component::text::TextViewState;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyWindowHandle, Context, Entity, PathPromptOptions, Pixels, PromptButton, PromptLevel,
    ScrollHandle, SharedString, Subscription, Task, Window, WindowBounds, div, rgb,
};

use crate::actions::*;
use crate::config::{self, Config};
use crate::document::Document;
use crate::editor;
use crate::export;
use crate::fs;
use crate::i18n;
use crate::platform;
use crate::preview;
use crate::theme::{self, Palette};
use crate::workspace::Workspace;

/// 预览防抖：编辑器停止输入这么久后刷新预览（毫秒）。
const PREVIEW_DEBOUNCE_MS: u64 = 120;
/// 自动保存防抖（毫秒）。
const AUTO_SAVE_DEBOUNCE_MS: u64 = 900;
/// 状态栏提示停留时间（毫秒）。
const NOTICE_MS: u64 = 3500;
/// 默认编辑字号（px）。
pub const DEFAULT_FONT_SIZE: f32 = 15.0;
/// 字号可调范围（px）。
const FONT_SIZE_RANGE: std::ops::RangeInclusive<f32> = 11.0..=28.0;
/// 左侧文件栏 / 右侧大纲栏面板的默认宽度与可调范围（px）。
const DEFAULT_PANEL_WIDTH: f32 = 256.0;
const PANEL_WIDTH_RANGE: std::ops::RangeInclusive<f32> = 160.0..=520.0;
/// 监听轮询间隔（毫秒）。
const WATCH_POLL_MS: u64 = 400;
/// 外部变更检查防抖（毫秒）。
const EXTERNAL_CHECK_DEBOUNCE_MS: u64 = 120;
/// 由预览驱动的编辑区滚动期间，忽略编辑器事件回推的时长（毫秒）。
const SCROLL_SYNC_SUPPRESS_MS: u64 = 300;
/// 预览顶部块轮询间隔（毫秒）。
const PREVIEW_POLL_INTERVAL_MS: u64 = 40;
/// 程序滚动预览后，抑制轮询误判的时长（毫秒）。
const PREVIEW_POLL_SUPPRESS_MS: u64 = 150;
/// 文本更新后，预览可能被重建并重置到顶部的窗口期（毫秒）。
const PREVIEW_REBUILT_MS: u64 = 250;
/// 预览降级阀值：文档超过 1MB 时不再实时渲染预览，只保留编辑（字节）。
pub(crate) const LARGE_FILE_BYTES: usize = 1_000_000;

/// 是否超过大文件阀值。
pub(crate) fn is_large_text(text: &str) -> bool {
    text.len() > LARGE_FILE_BYTES
}

/// 视图模式：仅编辑 / 分屏 / 仅预览。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Edit,
    Split,
    Preview,
}

impl ViewMode {
    pub fn from_config(value: Option<&str>) -> Self {
        match value {
            Some("edit") => Self::Edit,
            Some("preview") => Self::Preview,
            _ => Self::Split,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Split => "split",
            Self::Preview => "preview",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Edit => i18n::MODE_EDIT,
            Self::Split => i18n::MODE_SPLIT,
            Self::Preview => i18n::MODE_PREVIEW,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Edit => Self::Split,
            Self::Split => Self::Preview,
            Self::Preview => Self::Edit,
        }
    }
}

/// 预览文档宽度挡位：标准 900 / 宽 1200 / 铺满（不限制最大宽度）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewWidth {
    Standard,
    Wide,
    Full,
}

impl PreviewWidth {
    /// 菜单中的展示顺序：900 → 1200 → 铺满。
    pub const ALL: [Self; 3] = [Self::Standard, Self::Wide, Self::Full];

    pub fn from_config(value: Option<&str>) -> Self {
        match value {
            Some("wide") => Self::Wide,
            Some("full") => Self::Full,
            _ => Self::Standard,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Wide => "wide",
            Self::Full => "full",
        }
    }

    /// 预览容器的最大宽度（px）；`None` 表示铺满。
    pub fn max_width(self) -> Option<f32> {
        match self {
            Self::Standard => Some(900.),
            Self::Wide => Some(1200.),
            Self::Full => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "900",
            Self::Wide => "1200",
            Self::Full => i18n::WIDTH_FULL,
        }
    }
}

/// 从配置读取侧栏 / 大纲面板宽度并限制在允许范围内。
fn panel_width_from_config(value: Option<f32>) -> f32 {
    value
        .map(|width| width.clamp(*PANEL_WIDTH_RANGE.start(), *PANEL_WIDTH_RANGE.end()))
        .unwrap_or(DEFAULT_PANEL_WIDTH)
}

/// 状态栏上的一次性提示。
#[derive(Clone, Debug)]
struct Notice {
    text: SharedString,
    error: bool,
}

/// 根视图状态。
pub struct MarkReaderApp {
    workspace: Workspace,
    /// 文档 id → 源码编辑器
    editors: HashMap<u64, Entity<EditorState>>,
    /// 文档 id → Markdown 预览
    previews: HashMap<u64, Entity<TextViewState>>,
    /// 文档 id → 编辑器变更订阅（随标签页关闭而取消）
    subs: HashMap<u64, Subscription>,
    /// 文档 id → 编辑器状态观察订阅（同步滚动用）
    editor_observers: HashMap<u64, Subscription>,
    /// 文档 id → 最近一次同步时编辑器顶部可见行
    editor_top_rows: HashMap<u64, usize>,
    /// 文档 id →（块数，上次预览对齐到的块下标），用于识别预览被重建后重置到顶部的情况
    editor_target_blocks: HashMap<u64, (usize, usize)>,
    /// 文档 id → 最近一次渲染到预览的文本，避免重复解析
    rendered: HashMap<u64, String>,

    dark: bool,
    /// 当前预置主题 id（`config.json` 的 `theme`，见 `theme::PRESETS`）
    theme_id: &'static str,
    view_mode: ViewMode,
    sidebar_visible: bool,
    /// 右侧大纲面板是否可见
    outline_visible: bool,
    /// 左侧文件栏宽度（拖动分隔条调整）
    sidebar_width: f32,
    /// 右侧大纲栏宽度（拖动分隔条调整）
    outline_width: f32,
    /// 标签栏的横向滚动位置（标签多了可以滚到最后）
    tab_scroll: ScrollHandle,
    auto_save: bool,
    sync_scroll: bool,
    /// 预览文档宽度挡位（`config.json` 的 `preview_width`）
    preview_width: PreviewWidth,
    font_size: f32,

    preview_task: Option<Task<()>>,
    save_task: Option<Task<()>>,
    notice: Option<Notice>,
    notice_task: Option<Task<()>>,
    close_prompting: bool,
    close_hook_installed: bool,
    window_handle: Option<AnyWindowHandle>,
    /// 最近一帧的窗口几何，写入 `config.json` 供下次启动恢复
    window_geometry: Option<config::WindowGeometry>,
    /// 外部文件监听与轮询
    fs_watcher: fs::FsWatcher,
    /// 正在进行外部变更检查的文档（避免重复弹窗）
    external_checks: HashSet<u64>,
    /// 同步滚动的方向抑制与迭代序号
    suppress_editor_sync: Option<Instant>,
    scroll_sync_epoch: u64,
    /// 文档 id → 最近一次轮询到的预览顶部块
    last_seen_preview_top: HashMap<u64, usize>,
    /// 程序滚动预览 / 预览文本重建的抑制窗口
    suppress_preview_poll: Option<Instant>,
    preview_rebuilt_until: Option<Instant>,
    /// 设置面板是否打开
    settings_open: bool,
    /// 自定义主题调色板（config.json 的 custom_theme 生效时）
    custom_palette: Option<Palette>,
    config: Config,
}

impl MarkReaderApp {
    /// 创建根视图并恢复上次会话（工作区、打开的文件、激活项、主题、视图模式）。
    pub fn new(window: &mut Window, cx: &mut Context<Self>, initial: Option<PathBuf>) -> Self {
        let config = config::load();
        let preset = config.theme_preset();
        let dark = preset.dark;
        let custom_palette = config
            .custom_theme
            .as_ref()
            .map(|theme| theme.resolve(preset.palette));
        let view_mode = ViewMode::from_config(config.view_mode.as_deref());
        let sidebar_visible = config.sidebar.unwrap_or(true);
        let outline_visible = config.outline.unwrap_or(false);
        let auto_save = config.auto_save.unwrap_or(true);
        let sync_scroll = config.sync_scroll.unwrap_or(true);
        let preview_width = PreviewWidth::from_config(config.preview_width.as_deref());
        let sidebar_width = panel_width_from_config(config.sidebar_width);
        let outline_width = panel_width_from_config(config.outline_width);
        let font_size = config
            .font_size
            .map(|size| size.clamp(*FONT_SIZE_RANGE.start(), *FONT_SIZE_RANGE.end()))
            .unwrap_or(DEFAULT_FONT_SIZE);

        let mut workspace = Workspace::new();
        workspace.recent = config.recent.clone();
        if let Some(folder) = config.folder.clone()
            && folder.is_dir()
        {
            workspace.set_folder(Some(folder));
        }

        let start_maximized = config
            .window
            .as_ref()
            .is_some_and(|geometry| geometry.maximized);
        // 先记住上次激活的文件：下面的 open_path 会调 save_config，把
        // `config.active_file` 重置为「当前激活」（此时还没有），导致恢复失败
        let restore_active = config.active_file.clone();

        let mut app = Self {
            workspace,
            editors: HashMap::new(),
            previews: HashMap::new(),
            subs: HashMap::new(),
            editor_observers: HashMap::new(),
            editor_top_rows: HashMap::new(),
            editor_target_blocks: HashMap::new(),
            rendered: HashMap::new(),
            dark,
            theme_id: preset.id,
            view_mode,
            sidebar_visible,
            outline_visible,
            sidebar_width,
            outline_width,
            tab_scroll: ScrollHandle::new(),
            auto_save,
            sync_scroll,
            preview_width,
            font_size,
            preview_task: None,
            save_task: None,
            notice: None,
            notice_task: None,
            close_prompting: false,
            close_hook_installed: false,
            window_handle: None,
            // 以配置中的几何起算：启动即最大化时保留上次的还原尺寸
            window_geometry: config.window.clone(),
            fs_watcher: fs::FsWatcher::new(),
            external_checks: HashSet::new(),
            suppress_editor_sync: None,
            scroll_sync_epoch: 0,
            last_seen_preview_top: HashMap::new(),
            suppress_preview_poll: None,
            preview_rebuilt_until: None,
            settings_open: false,
            custom_palette,
            config,
        };

        // 会话恢复：重新打开上次的文件（不存在的路径自动跳过）
        for path in app.config.open_files.clone() {
            if path.is_file() {
                app.open_path(path, false, window, cx);
            }
        }
        if let Some(active) = restore_active
            .as_deref()
            .and_then(|path| app.workspace.index_of_path(&fs::normalize_path(path)))
        {
            app.activate_index(active, window, cx);
        }

        // 命令行参数：文件直接打开；目录作为工作区
        if let Some(initial) = initial {
            if initial.is_dir() {
                app.set_folder(Some(initial), cx);
            } else if initial.is_file() {
                app.open_path(initial, true, window, cx);
            }
        }

        app.refresh_watch_targets(cx);
        app.spawn_watcher_poll(cx);
        app.spawn_scroll_poll(cx);
        // 上次退出时最大化：部分平台（Linux）创建窗口不应用最大化，需主动切换
        platform::apply_initial_window_state(window, start_maximized);
        app
    }

    pub(crate) fn palette(&self) -> Palette {
        self.custom_palette
            .unwrap_or_else(|| theme::resolve(Some(self.theme_id), self.dark).palette)
    }

    // ------------------------------------------------------------------
    // 文档与标签页
    // ------------------------------------------------------------------

    /// 为文档创建编辑器 / 预览实体并订阅变更事件。
    fn attach_entities(
        &mut self,
        id: u64,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editor = cx.new(|cx| editor::create_state(text, i18n::EDITOR_PLACEHOLDER, window, cx));
        let preview_text = if is_large_text(text) { "" } else { text };
        let preview = cx.new(|cx| preview::create_state(preview_text, cx));
        let subscription = cx.subscribe(&editor, move |this, _editor, event: &InputEvent, cx| {
            if editor::is_change(event) {
                this.on_doc_changed(id, cx);
            }
        });

        // 编辑区滚动 / 光标移动 → 同步预览（同步滚动）
        let observer = cx.observe(&editor, move |this, _editor, cx| {
            this.on_editor_observed(id, cx);
        });

        self.editors.insert(id, editor);
        self.previews.insert(id, preview);
        self.subs.insert(id, subscription);
        self.editor_observers.insert(id, observer);
        self.rendered.insert(id, preview_text.to_string());
    }

    fn focus_editor(&self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.editors.get(&id) {
            editor.update(cx, |state, cx| state.focus(window, cx));
        }
    }

    /// 激活指定索引的文档。
    fn activate_index(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.workspace.docs.len() {
            return;
        }
        self.workspace.active = Some(index);
        // 只在切换激活标签时滚动，避免 render 里每帧都拉回当前标签、手动滚不动
        self.tab_scroll.scroll_to_item(index);
        let id = self.workspace.docs[index].id;
        let text = self.workspace.docs[index].text().to_string();
        self.refresh_preview_for(id, &text, cx);
        self.focus_editor(id, window, cx);
        self.save_config(cx);
        cx.notify();
    }

    /// 打开一个磁盘文件：已打开则激活，否则读取并创建标签页。
    pub(crate) fn open_path(
        &mut self,
        path: PathBuf,
        activate: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = fs::normalize_path(&path);
        if let Some(index) = self.workspace.index_of_path(&path) {
            if activate {
                self.activate_index(index, window, cx);
            }
            return;
        }
        if path.is_dir() {
            self.set_folder(Some(path), cx);
            return;
        }

        let raw = match fs::read_file(&path) {
            Ok(raw) => raw,
            Err(err) => {
                self.set_error(err, cx);
                return;
            }
        };
        let id = self.workspace.alloc_id();
        let doc = Document::from_loaded(id, path.clone(), &raw);
        let text = doc.text().to_string();
        self.workspace.add_document(doc);
        let index = self.workspace.docs.len() - 1;
        self.attach_entities(id, &text, window, cx);
        self.workspace.push_recent(&path);
        self.workspace.expand_to(&path);
        if activate {
            self.activate_index(index, window, cx);
        }
        self.refresh_watch_targets(cx);
        self.save_config(cx);
        cx.notify();
    }

    /// 新建空白标签页。
    pub(crate) fn new_untitled(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.workspace.alloc_id();
        let title = self.workspace.next_untitled_title();
        self.workspace.add_document(Document::untitled(id, title));
        let index = self.workspace.docs.len() - 1;
        self.attach_entities(id, "", window, cx);
        self.activate_index(index, window, cx);
    }

    /// 关闭标签页；有未保存修改时先询问。
    fn request_close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.workspace.docs.get(index) else {
            return;
        };
        if !doc.is_dirty() {
            self.close_tab_now(index, window, cx);
            return;
        }
        let title = doc.title.clone();
        let doc_id = doc.id;
        let rx = window.prompt(
            PromptLevel::Warning,
            &format!("「{title}」有未保存的更改"),
            Some("关闭前是否保存？"),
            &[
                PromptButton::ok("保存"),
                PromptButton::new("不保存"),
                PromptButton::cancel("取消"),
            ],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let answer = rx.await.ok();
            let _ = cx.update(|window, cx| {
                let _ = this.update(cx, |app, cx| {
                    let Some(index) = app.workspace.index_of_id(doc_id) else {
                        return;
                    };
                    match answer {
                        Some(0) => app.save_index(index, window, cx, true),
                        Some(1) => app.close_tab_now(index, window, cx),
                        _ => {}
                    }
                });
            });
        })
        .detach();
    }

    /// 标签栏的 ← / →：按标签顺序切到前一个 / 后一个。
    fn step_tab(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.workspace.active_index() else {
            return;
        };
        let next = active as i32 + delta;
        if next < 0 || next as usize >= self.workspace.docs.len() {
            return;
        }
        self.activate_index(next as usize, window, cx);
    }

    /// 立即关闭标签页（不询问），清理实体与订阅并聚焦相邻标签。
    fn close_tab_now(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.workspace.docs.len() {
            return;
        }
        let id = self.workspace.docs[index].id;
        self.workspace.close(index);
        self.editors.remove(&id);
        self.previews.remove(&id);
        self.subs.remove(&id);
        self.editor_observers.remove(&id);
        self.editor_top_rows.remove(&id);
        self.editor_target_blocks.remove(&id);
        self.last_seen_preview_top.remove(&id);
        self.external_checks.remove(&id);
        self.rendered.remove(&id);
        if let Some(active) = self.workspace.active {
            self.activate_index(active, window, cx);
        }
        self.refresh_watch_targets(cx);
        self.save_config(cx);
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 编辑同步
    // ------------------------------------------------------------------

    /// 编辑器内容变更：同步文档模型、刷新状态栏并调度预览与自动保存。
    fn on_doc_changed(&mut self, doc_id: u64, cx: &mut Context<Self>) {
        let Some(text) = self
            .editors
            .get(&doc_id)
            .map(|editor| editor.read(cx).value().to_string())
        else {
            return;
        };
        let Some(index) = self.workspace.index_of_id(doc_id) else {
            return;
        };
        self.workspace.docs[index].set_text(&text);
        self.schedule_preview(cx);
        if self.auto_save && self.workspace.docs[index].path.is_some() {
            self.schedule_autosave(cx);
        }
        cx.notify();
    }

    fn schedule_preview(&mut self, cx: &mut Context<Self>) {
        self.preview_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(PREVIEW_DEBOUNCE_MS))
                .await;
            let _ = this.update(cx, |app, cx| app.refresh_previews(cx));
        }));
    }

    /// 把所有文本有变化且有预览实体的文档刷新到预览。
    fn refresh_previews(&mut self, cx: &mut Context<Self>) {
        let updates: Vec<(u64, String)> = self
            .workspace
            .docs
            .iter()
            .map(|doc| (doc.id, doc.text().to_string()))
            .collect();
        for (doc_id, text) in updates {
            self.refresh_preview_for(doc_id, &text, cx);
        }
    }

    fn refresh_preview_for(&mut self, doc_id: u64, text: &str, cx: &mut Context<Self>) {
        if is_large_text(text) {
            // 大文件降级：仅编辑，不刷新预览
            return;
        }
        if self.rendered.get(&doc_id).map(String::as_str) == Some(text) {
            return;
        }
        if let Some(preview) = self.previews.get(&doc_id) {
            preview.update(cx, |state, cx| preview::set_text(state, text, cx));
        }
        self.rendered.insert(doc_id, text.to_string());
        self.preview_rebuilt_until =
            Some(Instant::now() + Duration::from_millis(PREVIEW_REBUILT_MS));

        // 文本变更后预览的块列表可能被重建（结构变化时会被重置到顶部），
        // 下一帧再按编辑区顶部行重新对齐一次。
        if self.sync_scroll && self.view_mode == ViewMode::Split {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(40))
                    .await;
                let _ = this.update(cx, |app, cx| {
                    app.sync_preview_to_editor(doc_id, true, cx);
                });
            })
            .detach();
        }
    }

    fn schedule_autosave(&mut self, cx: &mut Context<Self>) {
        self.save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(AUTO_SAVE_DEBOUNCE_MS))
                .await;
            let _ = this.update(cx, |app, cx| app.auto_save_dirty(cx));
        }));
    }

    /// 自动保存：写入所有有路径且已修改的文档，不弹提示。
    fn auto_save_dirty(&mut self, cx: &mut Context<Self>) {
        let mut saved_any = false;
        for index in 0..self.workspace.docs.len() {
            let doc = &self.workspace.docs[index];
            let Some(path) = doc.path.clone() else {
                continue;
            };
            if !doc.is_dirty() {
                continue;
            }
            let text = doc.text().to_string();
            let disk = doc.content_for_disk();
            match fs::write_atomic(&path, &disk) {
                Ok(()) => {
                    self.workspace.docs[index].mark_saved_text(&text);
                    saved_any = true;
                }
                Err(err) => self.set_error(err, cx),
            }
        }
        if saved_any {
            cx.notify();
        }
    }

    // ------------------------------------------------------------------
    // 保存 / 另存为 / 导出
    // ------------------------------------------------------------------

    fn save_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.workspace.active_index() else {
            self.set_notice(i18n::NOTICE_NO_ACTIVE_DOC, true, cx);
            return;
        };
        self.save_index(index, window, cx, false);
    }

    fn save_active_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.workspace.active_index() else {
            self.set_notice(i18n::NOTICE_NO_ACTIVE_DOC, true, cx);
            return;
        };
        self.prompt_save_as(index, window, cx, false);
    }

    /// 保存指定索引的文档；未命名文档走另存为对话框。
    /// `close_after` 为 true 时保存成功后立即关闭该标签（关闭提示「保存」分支）。
    fn save_index(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
        close_after: bool,
    ) {
        if index >= self.workspace.docs.len() {
            return;
        }
        let Some(path) = self.workspace.docs[index].path.clone() else {
            self.prompt_save_as(index, window, cx, close_after);
            return;
        };
        let text = self.workspace.docs[index].text().to_string();
        let disk = self.workspace.docs[index].content_for_disk();
        match fs::write_atomic(&path, &disk) {
            Ok(()) => {
                self.workspace.docs[index].mark_saved_text(&text);
                self.workspace.push_recent(&path);
                self.set_notice(i18n::NOTICE_SAVED, false, cx);
                if close_after {
                    self.close_tab_now(index, window, cx);
                } else {
                    self.save_config(cx);
                    cx.notify();
                }
            }
            Err(err) => self.set_error(err, cx),
        }
    }

    /// 弹出「另存为」对话框（异步），选择路径后写入磁盘。
    fn prompt_save_as(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
        close_after: bool,
    ) {
        let Some(doc) = self.workspace.docs.get(index) else {
            return;
        };
        let suggested = doc.title.clone();
        let dir = config::default_dir(self.workspace.folder.as_deref(), doc.path.as_deref());
        let doc_id = doc.id;
        let rx = cx.prompt_for_new_path(&dir, Some(&suggested));
        cx.spawn_in(window, async move |this, cx| match rx.await {
            Ok(Ok(Some(path))) => {
                let path = ensure_markdown_extension(path);
                let _ = cx.update(|window, cx| {
                    let _ = this.update(cx, |app, cx| {
                        app.finish_save_as(doc_id, path, window, cx, close_after);
                    });
                });
            }
            Ok(Err(err)) => {
                let _ = this.update(cx, |app, cx| {
                    app.set_error(format!("{}：{err}", i18n::NOTICE_DIALOG_FAILED), cx)
                });
            }
            _ => {}
        })
        .detach();
    }

    fn finish_save_as(
        &mut self,
        doc_id: u64,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
        close_after: bool,
    ) {
        let Some(index) = self.workspace.index_of_id(doc_id) else {
            return;
        };
        let text = self.workspace.docs[index].text().to_string();
        let disk = self.workspace.docs[index].content_for_disk();
        if let Err(err) = fs::write_atomic(&path, &disk) {
            self.set_error(err, cx);
            return;
        }
        let path = fs::normalize_path(&path);
        self.workspace.docs[index].set_path(path.clone());
        self.workspace.docs[index].mark_saved_text(&text);
        self.workspace.push_recent(&path);
        if self
            .workspace
            .folder
            .as_ref()
            .is_some_and(|folder| path.starts_with(folder))
        {
            self.workspace.refresh_tree();
            self.workspace.expand_to(&path);
        }
        self.refresh_watch_targets(cx);
        self.set_notice(i18n::NOTICE_SAVED, false, cx);
        if close_after {
            self.close_tab_now(index, window, cx);
        } else {
            self.save_config(cx);
            cx.notify();
        }
    }

    fn export_active_html(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.workspace.active_doc() else {
            self.set_notice(i18n::NOTICE_NO_ACTIVE_DOC, true, cx);
            return;
        };
        let title = doc.title.clone();
        let markdown = doc.text().to_string();
        let dir = config::default_dir(self.workspace.folder.as_deref(), doc.path.as_deref());
        let html = export::export_html(&title, &markdown, self.dark);
        let suggested = export::suggested_html_name(&title);
        let rx = cx.prompt_for_new_path(&dir, Some(&suggested));
        cx.spawn_in(window, async move |this, cx| match rx.await {
            Ok(Ok(Some(path))) => {
                let path = ensure_extension(path, "html");
                let result = fs::write_atomic(&path, &html);
                let _ = this.update(cx, |app, cx| match result {
                    Ok(()) => app.set_notice(i18n::NOTICE_EXPORTED, false, cx),
                    Err(err) => app.set_error(err, cx),
                });
            }
            Ok(Err(err)) => {
                let _ = this.update(cx, |app, cx| {
                    app.set_error(format!("{}：{err}", i18n::NOTICE_DIALOG_FAILED), cx)
                });
            }
            _ => {}
        })
        .detach();
    }

    fn export_active_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.workspace.active_doc() else {
            self.set_notice(i18n::NOTICE_NO_ACTIVE_DOC, true, cx);
            return;
        };
        let title = doc.title.clone();
        let markdown = doc.text().to_string();
        let dir = config::default_dir(self.workspace.folder.as_deref(), doc.path.as_deref());
        let suggested = export::suggested_pdf_name(&title);
        let rx = cx.prompt_for_new_path(&dir, Some(&suggested));
        cx.spawn_in(window, async move |this, cx| match rx.await {
            Ok(Ok(Some(path))) => {
                let path = ensure_extension(path, "pdf");
                let result = export::export_pdf(&title, &markdown)
                    .and_then(|bytes| fs::write_bytes_atomic(&path, &bytes));
                let _ = this.update(cx, |app, cx| match result {
                    Ok(()) => app.set_notice(i18n::NOTICE_EXPORTED_PDF, false, cx),
                    Err(err) => app.set_error(err, cx),
                });
            }
            Ok(Err(err)) => {
                let _ = this.update(cx, |app, cx| {
                    app.set_error(format!("{}：{err}", i18n::NOTICE_DIALOG_FAILED), cx)
                });
            }
            _ => {}
        })
        .detach();
    }

    // ------------------------------------------------------------------
    // 文件对话框与工作区
    // ------------------------------------------------------------------

    fn prompt_open_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("打开".into()),
        });
        cx.spawn_in(window, async move |this, cx| match rx.await {
            Ok(Ok(Some(paths))) => {
                let _ = cx.update(|window, cx| {
                    let _ = this.update(cx, |app, cx| {
                        for path in paths {
                            app.open_path(path, true, window, cx);
                        }
                    });
                });
            }
            Ok(Err(err)) => {
                let _ = this.update(cx, |app, cx| {
                    app.set_error(format!("{}：{err}", i18n::NOTICE_DIALOG_FAILED), cx)
                });
            }
            _ => {}
        })
        .detach();
    }

    fn prompt_open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("打开文件夹".into()),
        });
        cx.spawn_in(window, async move |this, cx| match rx.await {
            Ok(Ok(Some(paths))) => {
                if let Some(dir) = paths.into_iter().next() {
                    let _ = this.update(cx, |app, cx| app.set_folder(Some(dir), cx));
                }
            }
            Ok(Err(err)) => {
                let _ = this.update(cx, |app, cx| {
                    app.set_error(format!("{}：{err}", i18n::NOTICE_DIALOG_FAILED), cx)
                });
            }
            _ => {}
        })
        .detach();
    }

    fn set_folder(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        let folder = folder.map(|path| fs::normalize_path(&path));
        self.workspace.set_folder(folder);
        self.refresh_watch_targets(cx);
        self.save_config(cx);
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 主题、视图、提示
    // ------------------------------------------------------------------

    fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = theme::default_preset(!self.dark);
        self.set_theme(target.id, window, cx);
    }

    /// 切换到指定预置主题（设置面板与顶栏按钮用）。
    pub(super) fn set_theme(
        &mut self,
        id: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(preset) = theme::preset(id) else {
            return;
        };
        if self.theme_id == preset.id {
            return;
        }
        self.theme_id = preset.id;
        self.dark = preset.dark;
        if let Some(custom) = self.config.custom_theme.as_mut() {
            custom.dark = Some(preset.dark);
        }
        self.refresh_custom_palette();
        let palette = self.palette();
        theme::apply_theme_with_palette(self.dark, Some(palette), Some(window), cx);
        self.save_config(cx);
        cx.notify();
    }

    /// 根据 config.custom_theme 重新解析自定义调色板（基于当前预置主题配色）。
    fn refresh_custom_palette(&mut self) {
        let base = theme::resolve(Some(self.theme_id), self.dark).palette;
        self.custom_palette = self
            .config
            .custom_theme
            .as_ref()
            .map(|theme| theme.resolve(base));
    }

    /// 开启 / 关闭自定义主题（config.json 的 custom_theme）。
    pub(super) fn set_custom_theme_enabled(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if enabled {
            let palette = self.palette();
            self.config.custom_theme =
                Some(config::CustomThemeConfig::from_palette(&palette, self.dark));
            self.custom_palette = Some(palette);
            self.set_notice(i18n::NOTICE_CUSTOM_THEME, false, cx);
        } else {
            self.config.custom_theme = None;
            self.custom_palette = None;
        }
        let palette = self.palette();
        theme::apply_theme_with_palette(self.dark, Some(palette), Some(window), cx);
        self.save_config(cx);
        cx.notify();
    }

    /// 打开 / 关闭设置面板。
    pub(super) fn toggle_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_open = !self.settings_open;
        cx.notify();
    }

    pub(super) fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_open = false;
        cx.notify();
    }

    fn set_view_mode(&mut self, mode: ViewMode, cx: &mut Context<Self>) {
        self.view_mode = mode;
        if mode == ViewMode::Split
            && self.sync_scroll
            && let Some(doc_id) = self.workspace.active_id()
        {
            // 切到分屏时按编辑区顶部行对齐一次预览
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(40))
                    .await;
                let _ = this.update(cx, |app, cx| {
                    app.sync_preview_to_editor(doc_id, true, cx);
                });
            })
            .detach();
        }
        self.save_config(cx);
        cx.notify();
    }

    fn cycle_view_mode(&mut self, cx: &mut Context<Self>) {
        self.set_view_mode(self.view_mode.next(), cx);
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_visible = !self.sidebar_visible;
        self.save_config(cx);
        cx.notify();
    }

    /// 切换右侧大纲面板。
    fn toggle_outline(&mut self, cx: &mut Context<Self>) {
        self.outline_visible = !self.outline_visible;
        self.save_config(cx);
        cx.notify();
    }

    fn set_auto_save(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.auto_save = enabled;
        self.save_config(cx);
        cx.notify();
    }

    fn set_sync_scroll(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.sync_scroll = enabled;
        if enabled
            && self.view_mode == ViewMode::Split
            && let Some(doc_id) = self.workspace.active_id()
        {
            self.sync_preview_to_editor(doc_id, true, cx);
        }
        self.save_config(cx);
        cx.notify();
    }

    fn set_preview_width(&mut self, width: PreviewWidth, cx: &mut Context<Self>) {
        self.preview_width = width;
        self.save_config(cx);
        cx.notify();
    }

    /// 拖动分隔条结束后同步面板宽度并写入配置。
    fn on_panels_resized(&mut self, sizes: &[Pixels], resizing: bool, cx: &mut Context<Self>) {
        if self.sidebar_visible
            && let Some(width) = sizes.first()
        {
            self.sidebar_width = panel_width_from_config(Some(f32::from(*width)));
        }
        if self.outline_visible
            && let Some(width) = sizes.get(2)
        {
            self.outline_width = panel_width_from_config(Some(f32::from(*width)));
        }
        if !resizing {
            self.save_config(cx);
        }
    }

    fn set_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        self.font_size = size.clamp(*FONT_SIZE_RANGE.start(), *FONT_SIZE_RANGE.end());
        self.save_config(cx);
        cx.notify();
    }

    fn set_notice(&mut self, text: impl Into<SharedString>, error: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice {
            text: text.into(),
            error,
        });
        self.notice_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(NOTICE_MS))
                .await;
            let _ = this.update(cx, |app, cx| {
                app.notice = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn set_error(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.set_notice(text, true, cx);
    }

    /// 把当前状态写回 `config.json`。
    fn save_config(&mut self, cx: &mut Context<Self>) {
        let config = Config {
            theme: Some(self.theme_id.to_string()),
            folder: self.workspace.folder.clone(),
            open_files: self
                .workspace
                .docs
                .iter()
                .filter_map(|doc| doc.path.clone())
                .collect(),
            active_file: self.workspace.active_doc().and_then(|doc| doc.path.clone()),
            view_mode: Some(self.view_mode.as_str().to_string()),
            sidebar: Some(self.sidebar_visible),
            outline: Some(self.outline_visible),
            sidebar_width: Some(self.sidebar_width),
            outline_width: Some(self.outline_width),
            auto_save: Some(self.auto_save),
            sync_scroll: Some(self.sync_scroll),
            preview_width: Some(self.preview_width.as_str().to_string()),
            font_size: Some(self.font_size),
            custom_theme: self.config.custom_theme.clone(),
            keybindings: self.config.keybindings.clone(),
            recent: self.workspace.recent.clone(),
            window: self.window_geometry,
        };
        let result = config::save(&config);
        self.config = config;
        if let Err(err) = result {
            self.set_error(err, cx);
        }
    }

    // ------------------------------------------------------------------
    // 同步滚动（编辑区 → 预览区按块锚点对齐；预览区 → 编辑区按块行号定位）
    // ------------------------------------------------------------------

    /// 编辑器状态变化（输入、光标移动、滚动）：按顶部可见行驱动预览滚动。
    fn on_editor_observed(&mut self, doc_id: u64, cx: &mut Context<Self>) {
        self.sync_preview_to_editor(doc_id, false, cx);
    }

    /// 把预览滚动到编辑区顶部可见行所在的块。
    fn sync_preview_to_editor(&mut self, doc_id: u64, force: bool, cx: &mut Context<Self>) {
        if !self.sync_scroll || self.view_mode != ViewMode::Split {
            return;
        }
        if self.is_doc_large(doc_id) {
            return;
        }
        if !force
            && self
                .suppress_editor_sync
                .is_some_and(|until| Instant::now() < until)
        {
            return;
        }
        let Some(top_row) = self
            .editors
            .get(&doc_id)
            .and_then(|editor| editor.read(cx).visible_row_range())
            .map(|range| range.start)
        else {
            return;
        };
        let Some(preview) = self.previews.get(&doc_id).cloned() else {
            return;
        };
        let (preview_top, preview_count) = preview::top_block(preview.read(cx));

        let top_changed = self.editor_top_rows.get(&doc_id) != Some(&top_row);
        // 文本更新后预览块列表被重建并重置到顶部（0）时也恢复对齐
        let reset_recovery =
            self.editor_target_blocks
                .get(&doc_id)
                .is_some_and(|&(blocks_len, ix)| {
                    preview_count == blocks_len && preview_top == 0 && ix > 0
                });
        if !force && !top_changed && !reset_recovery {
            return;
        }
        let Some(index) = self.workspace.index_of_id(doc_id) else {
            return;
        };
        let (blocks_len, target_ix, start_line) = {
            let doc = &mut self.workspace.docs[index];
            let blocks = doc.blocks();
            if blocks.is_empty() {
                return;
            }
            let ix = blocks
                .partition_point(|block| block.end_line < top_row)
                .min(blocks.len() - 1);
            let start_line = blocks[ix].start_line;
            (blocks.len(), ix, start_line)
        };
        let start_offset = self.workspace.docs[index].offset_of_line(start_line);

        self.scroll_sync_epoch = self.scroll_sync_epoch.wrapping_add(1);
        self.editor_top_rows.insert(doc_id, top_row);
        // 程序滚动预览后，记录预期顶部块并短暂抑制预览轮询，避免被误判为用户滚动
        self.suppress_preview_poll =
            Some(Instant::now() + Duration::from_millis(PREVIEW_POLL_SUPPRESS_MS));

        if preview_count == blocks_len {
            self.editor_target_blocks
                .insert(doc_id, (blocks_len, target_ix));
            self.last_seen_preview_top.insert(doc_id, target_ix);
            if preview_top != target_ix {
                preview.update(cx, |state, cx| {
                    preview::scroll_to_block(state, target_ix, cx);
                });
            }
        } else {
            // 块数不一致（如存在链接定义等不渲染的块）：回退为按源码偏移显示
            preview.update(cx, |state, cx| {
                preview::reveal_source_offset(state, start_offset, cx);
            });
        }
    }

    /// 轮询预览顶部块（预览内部滚动由 gpui 的 ScrollBounce 接管，不经过
    /// ListState 的滚动回调），发现用户滚动后同步编辑区。
    fn poll_preview_scroll(&mut self, cx: &mut Context<Self>) {
        if !self.sync_scroll || self.view_mode != ViewMode::Split {
            self.last_seen_preview_top.clear();
            return;
        }
        let Some(doc_id) = self.workspace.active_id() else {
            return;
        };
        if self.is_doc_large(doc_id) {
            self.last_seen_preview_top.remove(&doc_id);
            return;
        }
        let Some(preview) = self.previews.get(&doc_id) else {
            return;
        };
        let (top, count) = preview::top_block(preview.read(cx));
        let previous = self.last_seen_preview_top.insert(doc_id, top);
        let Some(previous) = previous else {
            return;
        };
        if previous == top {
            return;
        }
        // 正在程序滚动或编辑同步迭代中
        if self
            .suppress_preview_poll
            .is_some_and(|until| Instant::now() < until)
        {
            return;
        }
        // 刚好是我们期望的目标块
        if self
            .editor_target_blocks
            .get(&doc_id)
            .is_some_and(|&(_, ix)| ix == top)
        {
            return;
        }
        // 文本重建把预览重置到顶部，而不是用户滚到顶部
        if top == 0
            && self.editor_top_rows.get(&doc_id).copied().unwrap_or(0) > 0
            && self
                .preview_rebuilt_until
                .is_some_and(|until| Instant::now() < until)
        {
            return;
        }
        self.on_preview_scrolled(doc_id, top, count, cx);
    }

    /// 预览被用户滚动：按预览顶部块号定位编辑区行号并滚动过去。
    fn on_preview_scrolled(
        &mut self,
        doc_id: u64,
        top_item: usize,
        item_count: usize,
        cx: &mut Context<Self>,
    ) {
        if !self.sync_scroll || self.view_mode != ViewMode::Split {
            return;
        }
        let Some(index) = self.workspace.index_of_id(doc_id) else {
            return;
        };
        let Some(editor) = self.editors.get(&doc_id).cloned() else {
            return;
        };
        let (total_lines, target_line) = {
            let doc = &mut self.workspace.docs[index];
            let total_lines = doc.line_count().max(1);
            let blocks = doc.blocks();
            let line = if !blocks.is_empty() && blocks.len() == item_count {
                blocks[top_item.min(blocks.len() - 1)].start_line
            } else if total_lines > 1 && item_count > 1 {
                (top_item as f64 / (item_count - 1) as f64 * (total_lines - 1) as f64).round()
                    as usize
            } else {
                return;
            };
            (total_lines, line.min(total_lines.saturating_sub(1)))
        };

        self.scroll_sync_epoch = self.scroll_sync_epoch.wrapping_add(1);
        let epoch = self.scroll_sync_epoch;
        self.editor_top_rows.insert(doc_id, target_line);
        self.suppress_editor_sync =
            Some(Instant::now() + Duration::from_millis(SCROLL_SYNC_SUPPRESS_MS));
        let exact = editor.update(cx, |state, cx| {
            editor::scroll_to_line(state, target_line, total_lines, cx)
        });
        if exact {
            return;
        }
        // 目标行不在当前视图内：分帧迭代逼近（软换行较多时逐步修正）
        cx.spawn(async move |this, cx| {
            for _ in 0..8 {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let Ok(done) = this.update(cx, |app, cx| {
                    if app.scroll_sync_epoch != epoch {
                        return true;
                    }
                    app.suppress_editor_sync =
                        Some(Instant::now() + Duration::from_millis(SCROLL_SYNC_SUPPRESS_MS));
                    let Some(editor) = app.editors.get(&doc_id).cloned() else {
                        return true;
                    };
                    editor.update(cx, |state, cx| {
                        editor::scroll_to_line(state, target_line, total_lines, cx)
                    })
                }) else {
                    return;
                };
                if done {
                    break;
                }
            }
        })
        .detach();
    }

    /// 文档文本是否超过大文件阀值（预览降级为仅编辑）。
    pub(super) fn is_doc_large(&self, doc_id: u64) -> bool {
        self.workspace
            .index_of_id(doc_id)
            .is_some_and(|index| is_large_text(self.workspace.docs[index].text()))
    }

    /// 预览任务复选框被点击：在编辑器中替换 `[ ]` / `[x]` 标记。
    pub(super) fn toggle_task(
        &mut self,
        doc_id: u64,
        marker_range: std::ops::Range<usize>,
        checked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editors.get(&doc_id).cloned() else {
            return;
        };
        let marker = if checked { "[x]" } else { "[ ]" };
        editor.update(cx, |state, cx| {
            state.set_selected_range(marker_range, cx);
            state.replace(marker, window, cx);
        });
        self.sync_editor_text(doc_id, window, cx);
    }

    /// 把粘贴得到的 Markdown 插入当前光标位置，并立即刷新文档与预览。
    pub(super) fn insert_markdown_at_cursor(
        &mut self,
        doc_id: u64,
        markdown: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editors.get(&doc_id).cloned() else {
            return;
        };
        editor.update(cx, |state, cx| state.insert(markdown, window, cx));
        self.sync_editor_text(doc_id, window, cx);
    }

    /// 从编辑器回读全文到文档模型，刷新预览并调度自动保存。
    fn sync_editor_text(&mut self, doc_id: u64, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self
            .editors
            .get(&doc_id)
            .map(|editor| editor.read(cx).value().to_string())
        else {
            return;
        };
        let Some(index) = self.workspace.index_of_id(doc_id) else {
            return;
        };
        self.workspace.docs[index].set_text(&text);
        self.refresh_preview_for(doc_id, &text, cx);
        if self.auto_save && self.workspace.docs[index].path.is_some() {
            self.schedule_autosave(cx);
        }
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 外部文件监听
    // ------------------------------------------------------------------

    /// 重新计算监听目标（工作区递归监听 + 工作区外的已打开文件监听父目录）。
    fn refresh_watch_targets(&mut self, cx: &mut Context<Self>) {
        let files: Vec<PathBuf> = self
            .workspace
            .docs
            .iter()
            .filter_map(|doc| doc.path.clone())
            .collect();
        if let Err(err) = self
            .fs_watcher
            .set_targets(self.workspace.folder.as_deref(), &files)
        {
            // Windows 下 release 无控制台，监听失败必须告知用户
            self.set_error(err, cx);
        }
    }

    /// 后台轮询外部文件变更事件。
    fn spawn_watcher_poll(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(WATCH_POLL_MS))
                    .await;
                if this.update(cx, |app, cx| app.poll_file_events(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// 后台轮询预览顶部块，用于预览 → 编辑区的同步滚动。
    fn spawn_scroll_poll(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(PREVIEW_POLL_INTERVAL_MS))
                    .await;
                if this
                    .update(cx, |app, cx| app.poll_preview_scroll(cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn poll_file_events(&mut self, cx: &mut Context<Self>) {
        let events = self.fs_watcher.take_events();
        if events.is_empty() {
            return;
        }
        let folder = self.workspace.folder.clone();
        let docs: Vec<(u64, PathBuf)> = self
            .workspace
            .docs
            .iter()
            .filter_map(|doc| doc.path.clone().map(|path| (doc.id, path)))
            .collect();
        let mut tree_dirty = false;
        let mut touched_docs: Vec<u64> = Vec::new();
        for change in &events {
            let normalized = fs::normalize_path(&change.path);
            let in_folder = folder.as_ref().is_some_and(|folder| {
                change.path.starts_with(folder) || normalized.starts_with(folder)
            });
            if in_folder {
                // 结构变化（新建 / 删除 / 重命名）刷新文件树；但树里已有且磁盘仍存在的
                // 文件不用重扫：自动保存的原子写入会在已存在文档上产生 rename 结构事件。
                let known =
                    crate::workspace::tree::contains_path(&self.workspace.tree, &normalized);
                let structural = change.structure && !(known && change.path.exists());
                // 某些后端会把新建文件先报成内容修改，因此树里没有的
                // Markdown 文件也视为新增。
                let unknown_markdown = !change.structure
                    && crate::workspace::tree::is_markdown(&change.path)
                    && !known;
                if structural || unknown_markdown {
                    tree_dirty = true;
                }
            }
            for (doc_id, doc_path) in &docs {
                if (*doc_path == normalized || doc_path == &change.path)
                    && !touched_docs.contains(doc_id)
                {
                    touched_docs.push(*doc_id);
                }
            }
        }
        if tree_dirty {
            self.workspace.refresh_tree();
            cx.notify();
        }
        for doc_id in touched_docs {
            self.schedule_external_check(doc_id, cx);
        }
    }

    fn schedule_external_check(&mut self, doc_id: u64, cx: &mut Context<Self>) {
        if !self.external_checks.insert(doc_id) {
            return; // 已在排队
        }
        let Some(handle) = self.window_handle else {
            self.external_checks.remove(&doc_id);
            return;
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(EXTERNAL_CHECK_DEBOUNCE_MS))
                .await;
            let _ = handle.update(cx, |_view, window, cx| {
                let _ = this.update(cx, |app, cx| {
                    app.external_checks.remove(&doc_id);
                    app.check_external_change(doc_id, window, cx);
                });
            });
        })
        .detach();
    }

    /// 检查指定文档在磁盘上的内容是否被外部修改（与内存内容按统一换行比较）。
    fn check_external_change(&mut self, doc_id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.workspace.index_of_id(doc_id) else {
            return;
        };
        let Some(path) = self.workspace.docs[index].path.clone() else {
            return;
        };
        let Ok(raw) = fs::read_file(&path) else {
            self.set_error(
                format!("文件已无法读取（可能已被删除）：{}", path.display()),
                cx,
            );
            return;
        };
        let probe = Document::from_loaded(doc_id, path.clone(), &raw);
        if probe.text() == self.workspace.docs[index].text() {
            return; // 内容一致：本应用自己的保存，或外部写入了相同内容
        }
        let title = self.workspace.docs[index].title.clone();
        if self.workspace.docs[index].is_dirty() {
            let rx = window.prompt(
                PromptLevel::Warning,
                &format!("「{title}」已在外部被修改"),
                Some("重新加载会覆盖当前未保存的修改"),
                &["重新加载", "保留当前内容"],
                cx,
            );
            cx.spawn_in(window, async move |this, cx| {
                let answer = rx.await.ok();
                let _ = cx.update(|window, cx| {
                    let _ = this.update(cx, |app, cx| {
                        if answer == Some(0) {
                            app.reload_document(doc_id, window, cx);
                        }
                    });
                });
            })
            .detach();
        } else {
            self.reload_document(doc_id, window, cx);
        }
    }

    /// 用磁盘内容重新加载文档，并同步编辑器与预览。
    fn reload_document(&mut self, doc_id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.workspace.index_of_id(doc_id) else {
            return;
        };
        let Some(path) = self.workspace.docs[index].path.clone() else {
            return;
        };
        let raw = match fs::read_file(&path) {
            Ok(raw) => raw,
            Err(err) => {
                self.set_error(err, cx);
                return;
            }
        };
        let title = self.workspace.docs[index].title.clone();
        let doc = Document::from_loaded(doc_id, path, &raw);
        let text = doc.text().to_string();
        self.workspace.docs[index] = doc;
        if let Some(editor) = self.editors.get(&doc_id) {
            editor.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
        }
        self.refresh_preview_for(doc_id, &text, cx);
        self.editor_top_rows.remove(&doc_id);
        self.editor_target_blocks.remove(&doc_id);
        self.set_notice(format!("{}「{title}」", i18n::NOTICE_RELOADED), false, cx);
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 窗口关闭：脏文档确认
    // ------------------------------------------------------------------

    /// 主动关窗（关闭按钮、退出快捷键）：先过脏文档确认，确认后才真正关窗。
    ///
    /// `Window::remove_window` 不经过 `on_window_should_close`，直接调会丢未保存内容。
    pub(super) fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.on_should_close(window, cx) {
            window.remove_window();
        }
    }

    fn on_should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // 关窗前落盘窗口几何（尺寸 / 位置 / 最大化），下次启动恢复
        self.save_config(cx);
        if !self.workspace.has_dirty() {
            return true;
        }
        if self.close_prompting {
            return false;
        }
        self.close_prompting = true;
        let rx = window.prompt(
            PromptLevel::Warning,
            i18n::NOTICE_UNSAVED_BEFORE_EXIT,
            Some("关闭前是否保存所有更改？"),
            &[
                PromptButton::ok("保存"),
                PromptButton::new("不保存"),
                PromptButton::cancel("取消"),
            ],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let answer = rx.await.ok();
            let _ = cx.update(|window, cx| {
                let _ = this.update(cx, |app, cx| app.answer_close(answer, window, cx));
            });
        })
        .detach();
        false
    }

    fn answer_close(&mut self, answer: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.close_prompting = false;
        match answer {
            Some(0) => {
                // 保存并退出：未命名文档需要用户先另存为，这里直接中止退出并提示
                let untitled = self.workspace.dirty_untitled_titles();
                if !untitled.is_empty() {
                    self.set_error(
                        format!("{}：{}", i18n::NOTICE_UNSAVED_UNTITLED, untitled.join("、")),
                        cx,
                    );
                    return;
                }
                for index in 0..self.workspace.docs.len() {
                    let doc = &mut self.workspace.docs[index];
                    if !doc.is_dirty() {
                        continue;
                    }
                    let Some(path) = doc.path.clone() else {
                        continue;
                    };
                    let text = doc.text().to_string();
                    let disk = doc.content_for_disk();
                    match fs::write_atomic(&path, &disk) {
                        Ok(()) => doc.mark_saved_text(&text),
                        Err(err) => {
                            self.set_error(err, cx);
                            return;
                        }
                    }
                }
                window.remove_window();
            }
            Some(1) => window.remove_window(),
            _ => {}
        }
    }
}

/// 保存路径没有扩展名时补上 `.md`。
fn ensure_markdown_extension(mut path: PathBuf) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension("md");
    }
    path
}

/// 保存路径没有扩展名时补上指定扩展名。
fn ensure_extension(mut path: PathBuf, extension: &str) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension(extension);
    }
    path
}

/// 把当前窗口几何转成可持久化结构（最大化时保留还原尺寸）。
fn window_geometry(bounds: WindowBounds) -> config::WindowGeometry {
    let (inner, maximized) = match bounds {
        WindowBounds::Maximized(inner) => (inner, true),
        WindowBounds::Windowed(inner) | WindowBounds::Fullscreen(inner) => (inner, false),
    };
    config::WindowGeometry {
        x: inner.origin.x.into(),
        y: inner.origin.y.into(),
        width: inner.size.width.into(),
        height: inner.size.height.into(),
        maximized,
    }
}

impl Render for MarkReaderApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.close_hook_installed {
            self.close_hook_installed = true;
            let weak = cx.entity().downgrade();
            window.on_window_should_close(cx, move |window, cx| {
                weak.update(cx, |app, cx| app.on_should_close(window, cx))
                    .unwrap_or(true)
            });
        }
        if self.window_handle.is_none() {
            self.window_handle = Some(window.window_handle());
        }
        // 用 inner_window_bounds 排除 Linux 客户端装饰的阴影内边距（20px/边）；
        // 用 window_bounds 会把外框尺寸写回配置，导致每次重启窗口长宽各增 40px。
        // 最大化时保留上次非最大化的几何（Linux 的 gpui 不提供还原尺寸）；
        // Windows / macOS 上 inner_window_bounds 与 window_bounds 等价。
        let live = window.inner_window_bounds();
        let maximized = window.is_maximized();
        if maximized && self.window_geometry.is_some() {
            if let Some(geometry) = self.window_geometry.as_mut() {
                geometry.maximized = true;
            }
        } else {
            self.window_geometry = Some(window_geometry(live));
        }

        let pal = self.palette();
        let maximized = window.is_maximized();
        let settings_overlay = if self.settings_open {
            Some(self.render_settings_overlay(cx))
        } else {
            None
        };

        div()
            .id("markreader-root")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(pal.bg))
            .text_color(rgb(pal.fg))
            .on_action(cx.listener(|this, _: &NewFile, window, cx| {
                this.new_untitled(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenFile, window, cx| {
                this.prompt_open_file(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenFolder, window, cx| {
                this.prompt_open_folder(window, cx);
            }))
            .on_action(cx.listener(|this, _: &Save, window, cx| {
                this.save_active(window, cx);
            }))
            .on_action(cx.listener(|this, _: &SaveAs, window, cx| {
                this.save_active_as(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                if let Some(index) = this.workspace.active_index() {
                    this.request_close_tab(index, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _window, cx| {
                this.toggle_sidebar(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleOutline, _window, cx| {
                this.toggle_outline(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleTheme, window, cx| {
                this.toggle_theme(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CycleViewMode, _window, cx| {
                this.cycle_view_mode(cx);
            }))
            .on_action(cx.listener(|this, _: &ExportHtml, window, cx| {
                this.export_active_html(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ExportPdf, window, cx| {
                this.export_active_pdf(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, _window, cx| {
                this.toggle_settings(cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomIn, _window, cx| {
                let size = this.font_size + 1.0;
                this.set_font_size(size, cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomOut, _window, cx| {
                let size = this.font_size - 1.0;
                this.set_font_size(size, cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomReset, _window, cx| {
                this.set_font_size(DEFAULT_FONT_SIZE, cx);
            }))
            .on_action(cx.listener(|this, _: &Quit, window, cx| {
                this.request_close(window, cx);
            }))
            .child(self.render_topbar(maximized, cx))
            .child(self.render_body(window, cx))
            .child(self.render_statusbar(cx))
            .children(settings_overlay)
    }
}

/// 对通用 `Path`/`PathBuf` 的显示辅助（供渲染模块使用）。
pub(crate) fn display_path(path: &Path) -> String {
    path.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_width_parses_config_and_lists_options() {
        assert_eq!(PreviewWidth::from_config(None), PreviewWidth::Standard);
        assert_eq!(
            PreviewWidth::from_config(Some("bogus")),
            PreviewWidth::Standard
        );
        assert_eq!(PreviewWidth::from_config(Some("wide")), PreviewWidth::Wide);
        assert_eq!(PreviewWidth::from_config(Some("full")), PreviewWidth::Full);
        assert_eq!(PreviewWidth::Standard.as_str(), "standard");
        assert_eq!(PreviewWidth::Standard.max_width(), Some(900.));
        assert_eq!(PreviewWidth::Wide.max_width(), Some(1200.));
        assert_eq!(PreviewWidth::Full.max_width(), None);
        assert_eq!(
            PreviewWidth::ALL,
            [
                PreviewWidth::Standard,
                PreviewWidth::Wide,
                PreviewWidth::Full
            ]
        );
    }

    #[test]
    fn panel_width_is_clamped_to_range() {
        assert_eq!(panel_width_from_config(None), DEFAULT_PANEL_WIDTH);
        assert_eq!(panel_width_from_config(Some(300.0)), 300.0);
        assert_eq!(
            panel_width_from_config(Some(10.0)),
            *PANEL_WIDTH_RANGE.start()
        );
        assert_eq!(
            panel_width_from_config(Some(9999.0)),
            *PANEL_WIDTH_RANGE.end()
        );
    }
}
