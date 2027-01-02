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

1. **任务栏图标 / 应用图标（已补充，Windows 实机待验证）**：已新增 `assets/icon.{svg,png,ico,icns}`（Zed 风格炭黑底：中性灰垂直渐变 + 右上柔光 + 轻微暗角 + 细颗粒噪点；`][` 括号 + 上下双 V，上白下灰）与 `build.rs`（Windows 用 `embed-resource` 把 `.ico` 嵌入 exe，资源 id 1，对应 `gpui_platform_windows` 的 `LoadImageW(hInstance, 1)`），X11 通过 `WindowOptions.icon` 设置；`cx.set_app_identity("MarkReader.MarkReader", "MarkReader")` 设置 AUMID。
2. **打开文件对话框无扩展名过滤**：`gpui` 的 `PathPromptOptions` 没有 filters 字段，应用无法指定「仅 Markdown」。
3. **标题栏尺寸与 Windows 惯例的差距**：高度 42px、按钮 40×28、关闭按钮距右缘 8px（原生约 46×32 贴顶贴右）。属设计取舍，本轮未改。
4. **标题栏按钮间的 4px 缝隙、分隔线不可拖动**：Windows 下只有品牌区与文档标题区是拖动区（含按钮的容器不能标 Drag，否则子按钮点击会被系统吞掉）。Linux/macOS 整条标题栏可拖。
5. **状态栏恒显示 `UTF-8`**：不区分实际编码 / BOM / 行尾（`src/app/chrome.rs` 文案）。
6. **孤立 `\r` 会被判成 CRLF**：`src/document/mod.rs` 的行尾判定。
7. **自动保存遇目标文件被占用**：本轮加了 3 次 × 50ms 的重命名重试（`src/fs/mod.rs`），仍失败才报错；不改用「先删后写」以免丢失原子性。

## 四、核验结果（Linux 实机，2027-01-02）

环境：Ubuntu / GNOME（Wayland），窗口同时测了 XWayland（`unset WAYLAND_DISPLAY`）与原生 Wayland，缩放 2x。

### C1 / C2 平台能力

| # | 结论 | 依据 |
| --- | --- | --- |
| C1 | **切换（最大化/还原），无缺陷** | 源码：Wayland `zoom()` 在 `set_maximized` / `unset_maximized` 间切换；X11 发送 `_NET_WM_STATE` `Toggle`。实测：点自绘「□」后 XWayland 几何从 `2640×1720` → `4986×2816`，再点恢复；原生 Wayland 按钮标签「最大化」↔「还原」、最大时按钮 x 从 1179 → 2412；标题栏双击在两种后端都能切换。 |
| C2 | **有实现，无缺陷** | 源码：Wayland `toplevel._move(seat, MousePress serial)`；X11 `send_moveresize(MOVERESIZE_MOVE)` → `_NET_WM_MOVERESIZE`（direction=8, button=1）。`chrome.rs` 的 `on_mouse_down → start_window_move()` 两边都有落点。真机拖动未能自动化（本会话 XWayland 的 XTest 扩展不可用，driver 合成事件不触发合成器指针抓取），需手工拖一下标题栏确认。 |

### C3 ~ C15 行为回归

| # | 结果 | 验证方式 |
| --- | --- | --- |
| C3 | ✅ 通过 | 关闭自监「×」弹出「有未保存的更改，是否保存？」（保存 / 不保存 / 取消）；点「取消」后窗口仍在、进程存活；点「不保存」后窗口关闭、进程退出，且磁盘文件保持原内容。 |
| C4 | ✅ 通过 | 脏文档按 `Ctrl+Q` 弹出同一确认框；点「取消」后窗口不关。 |
| C5 | ✅ 通过 | 打开设置后点遮罩（坐标 30,300）后设置面板消失（`settings-panel` 存在 1 → 0）；窗口几何全程不变，未触发拖动。 |
| C6 | ✅ 通过 | `MARKREADER_PDF_DUMP` 导出：默认选到 `AR PL UMing CN`，`pdffonts` 为嵌入的 CID TrueType，`pdftotext` 中文与列表、代码块、`a/b` 公式均可提取；`MARKREADER_PDF_FONT=/.../DejaVuSans.ttf` 导出中文丢失、指向 `uming.ttc` 时中文正常，证明环境变量生效。 |
| C7 | ✅ 通过 | 含 `![...](file:///home/...)` 的文档在预览区正确渲染图片（Linux 路径未受 Windows 盘符扇别影响）。 |
| C8 | ✅ 通过 | 打开 GBK 编码文件：不打开文档，状态条红字提示「无法打开 …：不是 UTF-8 文本（可能是 GBK 或 UTF-16 编码）」（约 3.5s 消失）。 |
| C9 | ✅ 通过 | 确认框三个按钮依次为 保存 / 不保存 / 取消；取消可中止关闭；点遮罩或直接关窗亦走同一确认回调。 |
| C10 | ⚠️ 发现缺陷，已修 | 见下方「C10 修复」。修后：`config.json` 新增 `window` 字段；退出后重启还原可见尺寸（`900×620`）；最大化退出后重启回到最大化，再还原回 `900×620`；连续 3 次重启尺寸不再漂移。位置在 XWayland 下由 Mutter 接管，不保证恢复（原清单已注明合成器可能忽略）。 |
| C11 | ✅ 通过 | `WM_NORMAL_HINTS` 报告最小 `720×480`；`resize 300×200` 被限制为 `720×480`。 |
| C12 | ✅ 通过 | `strace -e openat`：5 次自动保存（写临时文件 + rename）期间对工作区目录无 `O_DIRECTORY` 打开（仅 `a.md` 自身读回做外部变更比较）；外部新建 `newfile.md` 后出现 1 次目录重扫。 |
| C13 | ✅ 通过 | 把文档所在目录 `chmod 111` 后打开文档：状态条红字「无法监听 …：Permission denied (os error 13) about ["…"]」。 |
| C14 | ✅ 代码核对通过 | `export_active_html` 对对话框路径调用 `ensure_extension(path, "html")`（无扩展名时补 `.html`；已有扩展名不覆盖）。原生保存对话框无法在无头环境自动点选，未做界面实测。 |
| C15 | ✅ 通过 | 截图确认标题栏分隔线分别位于：品牌区后、导出按钮后、主题/设置后（窗口按钮前），无相邻重复；代码中 4 处 `divider()` 不相邻。 |

### C10 修复

1. **尺寸漂移**：`render()` 原先保存 `window.window_bounds()`，而 Linux（X11/Wayland）返回值包含 gpui-component 客户端装饰的 20px/边阴影内边距，尺寸比内容多 40px；下次启动又把外框当成请求尺寸，每次重启长宽各 +40、位置向中心偏移 20。改为 `window.inner_window_bounds()`（Linux 会扣除 insets；Windows / macOS 与 `window_bounds()` 等价，行为不变）。
2. **还原尺寸丢失**：Linux 的 gpui 最大化窗口不提供还原尺寸，原先会把全屏尺寸写进 `width/height`。改为最大化时保留上一次非最大化的几何，只把 `maximized` 置 true；启动时以 `config.window` 初始化，避免「启动即最大化」丢失还原尺寸。
3. **启动最大化不生效**：gpui 的 X11/Wayland 后端创建窗口时忽略 `WindowBounds::Maximized`。新增 `platform::apply_initial_window_state(window, maximized)`：Linux 在启动后主动 `zoom_window()`，Windows / macOS 为空实现（仍由平台按 `WindowBounds::Maximized` 处理）。

修复涉及：`src/app/mod.rs`、`src/platform/{mod,linux,windows,macos}.rs`。已验：`cargo check --all-targets --features driver`、`cargo test`（37 passed）、Windows 与 macOS 交叉编译均通过；本机 Linux 重跑 C10 三个场景通过。
