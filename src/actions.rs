//! 应用级动作与快捷键（Action 由 GPUI 的 keymap 分发）。

gpui_kit::actions!(
    markreader,
    [
        /// 新建空白文档
        NewFile,
        /// 打开文件（系统文件对话框）
        OpenFile,
        /// 打开文件夹
        OpenFolder,
        /// 保存当前文档
        Save,
        /// 另存为
        SaveAs,
        /// 关闭当前标签
        CloseTab,
        /// 切换侧边栏
        ToggleSidebar,
        /// 切换大纲面板
        ToggleOutline,
        /// 切换浅色 / 深色主题
        ToggleTheme,
        /// 循环切换视图模式（编辑 → 分屏 → 预览）
        CycleViewMode,
        /// 导出当前文档为 HTML
        ExportHtml,
        /// 导出当前文档为 PDF
        ExportPdf,
        /// 打开设置面板
        OpenSettings,
        /// 放大字号
        ZoomIn,
        /// 缩小字号
        ZoomOut,
        /// 重置字号
        ZoomReset,
        /// 退出应用
        Quit,
    ]
);
