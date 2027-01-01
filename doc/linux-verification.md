# Linux 实机核验清单（Windows 兼容性修复之后）

- 日期：2027-01-01
- 背景：本轮做了 Windows 平台的 A 类修复与跨平台的 B 类修复（见 `src/platform/windows.rs`、`src/app/chrome.rs`、`src/app/mod.rs`、`src/fs/mod.rs`、`src/config/mod.rs`、`src/export/pdf.rs`、`src/preview/mod.rs`、`src/main.rs`）。
- 本文件只列 **C 类（需要在 Linux 实机上核验）** 与 **本轮未处理的已知遗留**。本机为 Windows，`gpui_platform_linux` / `gpui_platform_macos` 源码未下载，无法离线核对。

## 一、必须确认的两条平台能力（决定 Linux 是否也有同类缺陷）

| # | 待确认 | 怎么查 | 影响 |
| --- | --- | --- | --- |
| C1 | `gpui_platform_linux` 的 `zoom()` 是切换最大/还原，还是只最大化 | `grep -n "fn zoom" -A 12 ~/.cargo/registry/src/*/gpui_platform_linux-0.3.0/src/window.rs`；并实测：点自绘「□」按钮进入最大化后再点「❐」 | 若只最大化，Linux 与 Windows 同病：需要把 `src/platform/linux.rs` 的 Max 按钮改为 `WindowControlArea` 或别的还原路径 |
| C2 | `start_window_move()` 在 Linux 是否真的有实现 | `grep -rn "start_window_move" ~/.cargo/registry/src/*/gpui_platform_linux-0.3.0/src/`；并实测：按住标题栏中部拖动窗口 | 若未实现，Linux 也会「标题栏无法拖动」，需要在 `linux.rs` 同样补 `WindowControlArea::Drag` 区域（`chrome.rs` 已用 `platform::titlebar_drag_area()` 包裹品牌区与标题区，`linux.rs` 目前是恒等实现） |

## 二、本轮改动的 Linux 行为验证（应无回归）

| # | 项 | 预期 | 涉及代码 |
| --- | --- | --- | --- |
| C3 | 关闭按钮走脏文档确认 | 有未保存文档时点自绘「×」应弹确认框；取消后窗口不关 | `platform::render_window_controls` 新增 `on_close` 回调 → `MarkReaderApp::request_close`（`src/app/mod.rs`） |
| C4 | `Ctrl+Q` 退出确认 | 同上 | `Quit` 动作改走 `request_close` |
| C5 | 设置浮层点击 | 点浮层（含覆盖标题栏的暗色 backdrop）应关闭设置，不触发窗口拖动 | `src/app/settings.rs` 未改，但 Windows 的 Drag 命中会吞点击；Linux 不走该命中测试，确认无异常 |
| C6 | PDF 中文字体 | 导出的 PDF 中文不缺字；`MARKREADER_PDF_FONT` 环境变量仍生效 | `src/export/pdf.rs`：Windows 候选移除硬编码 `C:/Windows/Fonts`，改为 `%WINDIR%/Fonts` 拼接；Linux 候选列表未动 |
| C7 | `file://` 图片路径 | Markdown 里的 `file:///home/...` 仍能渲染 | `src/preview/mod.rs`：新增的盘符斜杠剥离只在 `cfg!(windows)` 下生效 |
| C8 | 非 UTF-8 文件 | 打开 GBK 文件时给出「不是 UTF-8 文本（可能是 GBK 或 UTF-16 编码）」提示，不再有损打开 | `src/fs/mod.rs::read_file` 去掉 `from_utf8_lossy` |
| C9 | 对话框按钮 | 关闭确认框的第三个按钮「取消」应可作为 Esc / 窗口关闭取消 | `src/app/mod.rs` 两处 `window.prompt` 改用 `PromptButton::ok/new/cancel` |
| C10 | 窗口几何恢复 | 退出后重启应恢复上次尺寸/位置/最大化；`config.json` 多出 `window` 字段 | `src/main.rs` 恢复、`src/app/mod.rs` 保存；Wayland 下位置可能被合成器忽略，属正常 |
| C11 | 窗口最小尺寸 | 窗口不可缩到 720×480 以下 | `src/main.rs` `window_min_size` |
| C12 | 自动保存不再重扫文件树 | 编辑区打字时 `refresh_tree` 不再每秒触发（可在 `poll_file_events` 打点观察） | `src/app/mod.rs` `structural` 判定加 `!(known && exists)` |
| C13 | 监听失败提示 | 故意给工作区指向无权限目录，应看到状态栏错误提示（此前只写 stderr） | `refresh_watch_targets` 改走 `set_error` |
| C14 | HTML 导出补扩展名 | 保存对话框里不带后缀时，写出 `xxx.html` | `export_active_html` 加 `ensure_extension(path, "html")` |
| C15 | 重复分隔线 | 标题栏右侧不再出现两条相邻分隔线 | `src/app/chrome.rs` 删除多余 `divider` |

## 三、本轮未处理的已知遗留（Linux 同样存在，除非另有说明）

1. **任务栏图标 / 应用图标未嵌入**：Windows 需要 `.ico` 资源 + `build.rs`（`gpui_platform_windows` 用 `LoadImageW(hInstance, 1)`），本轮只调用了 `cx.set_app_identity("MarkReader.MarkReader", "MarkReader")` 设 AUMID。需要先决定图标资产来源。
2. **打开文件对话框无扩展名过滤**：`gpui` 的 `PathPromptOptions` 没有 filters 字段，应用无法指定「仅 Markdown」。
3. **标题栏尺寸与 Windows 惯例的差距**：高度 42px、按钮 40×28、关闭按钮距右缘 8px（原生约 46×32 贴顶贴右）。属设计取舍，本轮未改。
4. **标题栏按钮间的 4px 缝隙、分隔线不可拖动**：Windows 下只有品牌区与文档标题区是拖动区（含按钮的容器不能标 Drag，否则子按钮点击会被系统吞掉）。Linux/macOS 整条标题栏可拖。
5. **状态栏恒显示 `UTF-8`**：不区分实际编码 / BOM / 行尾（`src/app/chrome.rs` 文案）。
6. **孤立 `\r` 会被判成 CRLF**：`src/document/mod.rs` 的行尾判定。
7. **自动保存遇目标文件被占用**：本轮加了 3 次 × 50ms 的重命名重试（`src/fs/mod.rs`），仍失败才报错；不改用「先删后写」以免丢失原子性。
