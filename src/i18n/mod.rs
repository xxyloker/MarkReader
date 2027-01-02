//! 界面文案（当前为中文；多语言可在此扩展）。

pub const APP_NAME: &str = "MarkReader";
pub const APP_TAGLINE: &str = "简洁流畅的 Markdown 编辑器";

pub const UNTITLED: &str = "未命名.md";

pub const EDITOR_PLACEHOLDER: &str = "开始书写 Markdown……";

pub const WELCOME_NEW: &str = "新建文件";
pub const WELCOME_OPEN: &str = "打开文件";
pub const WELCOME_OPEN_FOLDER: &str = "打开文件夹";
pub const WELCOME_RECENT: &str = "最近打开";
pub const WELCOME_EMPTY_RECENT: &str = "还没有最近文件，打开一个 .md 文件开始吧";
pub const WELCOME_HINT: &str = "Ctrl+N 新建 · Ctrl+O 打开 · Ctrl+S 保存 · Ctrl+Shift+B 侧栏 · Ctrl+Shift+V 切换视图模式 · Ctrl+F 查找";

pub const SIDEBAR_FILES: &str = "文件";
pub const SIDEBAR_OUTLINE: &str = "大纲";
pub const SIDEBAR_NO_FOLDER: &str = "未打开文件夹";
pub const SIDEBAR_OUTLINE_EMPTY: &str = "当前文档没有标题";

pub const MODE_EDIT: &str = "编辑";
pub const MODE_SPLIT: &str = "分屏";
pub const MODE_PREVIEW: &str = "预览";

pub const PREVIEW_PLACEHOLDER: &str = "预览将在这里显示";
pub const PREVIEW_LARGE_FILE: &str = "文档超过 1MB，已降级为仅编辑模式以保证流畅";
pub const EDITOR_EMPTY_HINT: &str = "左侧编辑 Markdown，右侧实时预览";

pub const STATUS_SAVED: &str = "已保存";
pub const STATUS_UNSAVED: &str = "未保存";
pub const STATUS_AUTO_SAVE: &str = "自动保存";
pub const STATUS_SYNC_SCROLL: &str = "同步滚动";
pub const STATUS_PREVIEW_WIDTH: &str = "预览宽度";
pub const WIDTH_FULL: &str = "铺满";
pub const STATUS_DAYS_OFF: &str = "关";
pub const STATUS_DAYS_ON: &str = "开";

pub const TOOLTIP_NEW: &str = "新建 (Ctrl+N)";
pub const TOOLTIP_OPEN: &str = "打开文件 (Ctrl+O)";
pub const TOOLTIP_OPEN_FOLDER: &str = "打开文件夹 (Ctrl+Shift+O)";
pub const TOOLTIP_SAVE: &str = "保存 (Ctrl+S)";
pub const TOOLTIP_EXPORT_HTML: &str = "导出 HTML (Ctrl+Shift+E)";
pub const TOOLTIP_EXPORT_PDF: &str = "导出 PDF (Ctrl+Shift+P)";
pub const TOOLTIP_SETTINGS: &str = "设置 (Ctrl+,)";
pub const TOOLTIP_SIDEBAR: &str = "侧栏 (Ctrl+Shift+B)";
pub const TOOLTIP_OUTLINE: &str = "大纲 (Ctrl+Shift+L)";
pub const TOOLTIP_THEME: &str = "选择主题";
pub const TOOLTIP_VIEW_MODE: &str = "切换视图模式 (Ctrl+Shift+V)";
pub const TOOLTIP_CLOSE_TAB: &str = "关闭标签 (Ctrl+W)";

pub const NOTICE_SAVED: &str = "已保存";
pub const NOTICE_EXPORTED: &str = "已导出 HTML";
pub const NOTICE_EXPORTED_PDF: &str = "已导出 PDF";
pub const NOTICE_CUSTOM_THEME: &str =
    "已启用自定义主题，可编辑 config.json 的 custom_theme 后重启生效";
pub const NOTICE_RELOADED: &str = "已从磁盘重新加载";
pub const NOTICE_UNSAVED_BEFORE_EXIT: &str = "有未保存的更改，是否保存？";
pub const NOTICE_UNSAVED_UNTITLED: &str = "未命名文档尚未保存，请先保存后再退出";
pub const NOTICE_DIALOG_FAILED: &str = "无法打开系统文件对话框";
pub const NOTICE_NO_ACTIVE_DOC: &str = "没有打开的文档";
pub const NOTICE_IMAGE_NEEDS_SAVE: &str =
    "请先保存文档再粘贴图片（图片将保存到文档旁的 assets 目录）";

pub const SETTINGS_TITLE: &str = "设置";
pub const SETTINGS_CLOSE: &str = "关闭";
pub const SETTINGS_APPEARANCE: &str = "外观";
pub const SETTINGS_THEME: &str = "主题";
pub const THEME_GITHUB_LIGHT: &str = "GitHub Light";
pub const THEME_ANCIENT: &str = "古籍";
pub const THEME_AYU_DARK: &str = "Ayu Dark";
pub const THEME_ONE_DARK: &str = "One Dark";
pub const THEME_NORD: &str = "Nord";
pub const THEME_DRACULA: &str = "Dracula";
pub const THEME_RUSTROVER_DARK: &str = "RustRover Dark";
pub const SETTINGS_FONT_SIZE: &str = "字号";
pub const SETTINGS_BEHAVIOR: &str = "行为";
pub const SETTINGS_AUTO_SAVE: &str = "自动保存";
pub const SETTINGS_SYNC_SCROLL: &str = "同步滚动";
pub const SETTINGS_CUSTOM_THEME: &str = "自定义主题";
pub const SETTINGS_CUSTOM_THEME_HINT: &str =
    "开启后会写入 config.json 的 custom_theme（颜色为 #rrggbb）；修改颜色后重启生效";
pub const SETTINGS_SHORTCUTS: &str = "快捷键";
pub const SETTINGS_SHORTCUTS_HINT: &str =
    "可在 config.json 的 keybindings 中覆盖（动作名 → 按键串），重启生效";
pub const SETTINGS_PLUGINS: &str = "预览扩展";
pub const SETTINGS_PLUGINS_HINT: &str = "内置：Front Matter、公式、Mermaid、TOC、任务列表、脚注；可通过 register_preview_plugin 注册自定义插件";
pub const SETTINGS_CONFIG_HINT: &str = "配置保存于 config.json，部分修改需重启生效";
