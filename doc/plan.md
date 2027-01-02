# MarkReader 方案与计划

> 状态：方案文档 · 目标是用 Rust 写一个原生 Markdown 编辑器。
> 定位：参考 Typora 的观感，但采用「源码编辑 + 分栏实时预览」，不做 WYSIWYG。

## 1. 已确定的约束

| 项 | 决定 |
|---|---|
| 实现语言 | Rust（edition 2024） |
| UI 框架 | GPUI 0.3.0 + gpui-kit 1.2.0 |
| 目标平台 | Windows 优先 → Linux → macOS |
| 编辑模式 | 源码编辑 + 分栏实时预览（不做 WYSIWYG） |
| 文档模式 | 工作区 + 单文件 双模式 |

## 2. 技术栈

| 能力 | 选型 | 说明 |
|---|---|---|
| UI / 窗口 | `gpui` 0.3.0 | GPU 加速 UI 框架，原生支持 Windows / Linux / macOS / WASM |
| 组件层 | `gpui-kit` 1.2.0 | `Editor`：编辑、高亮、行号、折叠、搜索替换、撤销、LSP；`TextView::markdown`：Markdown 渲染、文本选择、自定义 Markdown 插件；另有 60+ 组件 |
| 解析 | `pulldown-cmark` 0.13 | 独立的解析管线，用于导出 HTML、增量解析、行切分 |
| 语法高亮 | gpui-kit `tree-sitter` 特性 | 已启用 markdown、rust、python、js、ts、bash、yaml、toml、html、css、go、c |
| 配置 | `serde` + `serde_json` | 主题、字号、快捷键、最近文件、会话恢复（`config.json`） |
| 图片 | `image`（png） | 现阶段只处理 PNG，按需扩展 |
| 文件监听 | `notify` 9 | 外部修改检测、文件树刷新（工作区递归监听 + 外部已打开文件父目录） |
| 文件对话框 | GPUI 内置 `cx.prompt_for_paths` / `prompt_for_new_path` | 已确认：Windows 走原生对话框，Linux 走 xdg-desktop-portal（ashpd），无需引入 `rfd` |
| 导出 PDF | `printpdf` 0.7 + `ttf-parser` 0.25 | 纯 Rust 排版（无需外部工具），嵌入系统字体子集；保留 Typst / 外部打印作为可选升级 |

**原则**：编辑器与预览优先复用 gpui-kit 组件；自己只写文档模型、工作区、同步滚动、导出、扩展渲染。

## 3. 项目现状

> 更新时间：M4 完成（Linux 实测验证；可选 Git 集成 / 全文搜索未做）。

- 分层已按第 4 节落地：`app/`（根视图 + `chrome` / `sidebar` / `pane` 渲染子模块）、`workspace/`（会话与 `tree.rs`）、
  `document/`、`editor/`、`parse/`、`preview/`、`export/`、`fs/`、`config/`、`theme/`、`i18n/`，以及顶层 `actions.rs`。
- **M0 验证结论**：
  - `gpui-kit` 1.2（`gpui` 0.3.0）依赖编译通过；`Editor::language("markdown")` 的 tree-sitter 高亮可用。
  - `TextView::markdown` 使用 `ParseOptions::gfm()`，表格、任务列表、删除线、代码块高亮原生支持。
  - 文件对话框用 GPUI 内置 `prompt_for_paths` / `prompt_for_new_path`，无需 `rfd`（Linux 走 xdg portal）。
  - 语法高亮已启用：markdown、markdown-inline、rust、python、js、ts、bash、yaml、toml、html、css、go、c。
  - 本机构建环境：`.cargo/config.toml`（`RUST_FONTCONFIG_DLOPEN=1` + `LIBRARY_PATH=.cargo/lib`）与无版本号库符号链接。
- 已实现能力详见 `README.md`「功能」；单元测试 40 个（解析 / 大纲 / 字数 / 块级行范围 / 文档模型 / 文件树 / 配置 / 主题与预置主题 / 导出 / PDF 排版 / 原子写 / 图片解析 / 公式转换 / Mermaid 渲染 / 图片资源）。
- 界面主要元素带稳定 `id` 与无障碍标签，可用 gpui-kit driver（`--features driver`）做点击 / 输入 / 按键自动化验证。

## 4. 系统架构

```
┌────────────────────────────────────────────────┐
│ 应用层 app/                                      │
│ 根视图 · 三栏布局 · 菜单/快捷键 · 命令分发        │
├────────────────────────────────────────────────┤
│ 会话层 workspace/                                │
│ 单文件会话 / 工作区会话 · 文件树 · 多标签 · 大纲   │
├────────────────────────────────────────────────┤
│ 功能层                                          │
│ editor/  preview/  export/  search/              │
├────────────────────────────────────────────────┤
│ 领域层 document/ parse/                          │
│ 文档模型 · 行索引 · 脏区追踪 · 块级 AST           │
├────────────────────────────────────────────────┤
│ 基础层 fs/ config/ theme/ i18n/                  │
│ 文件 IO · 监听 · 配置 · 主题 · 文案               │
└────────────────────────────────────────────────┘
```

**核心数据流**

1. 打开文件 → `Document`（源文本 + 行索引 + 脏标记）→ 注入 `Editor`。
2. 编辑 → Editor 变更回调 → 标记脏行 → 增量解析受影响块 → `BlockAst` → 更新 `TextView` 预览。
3. 滚动 → 编辑区行号 → 预览块锚点 → 两栏同步滚动。
4. 保存 → 清除脏标记 → 原子写入（临时文件 + rename）。

## 5. 模块职责

| 模块 | 职责 |
|---|---|
| `app/` | 根视图、布局、命令分发、快捷键、窗口状态 |
| `workspace/` | 会话（单文件/工作区）、文件树、多标签、大纲、最近文件 |
| `document/` | 文档标识、内容、脏标记、行索引（行号↔字节偏移↔显示行）、编码与换行（UTF-8 / BOM / LF-CRLF） |
| `editor/` | 封装 gpui-kit `Editor`：Markdown 模式高亮、加载/保存映射、命令桥接（加粗/标题/链接/列表续行）、搜索替换 |
| `parse/` | 解析策略：编辑态用 Editor/Tree-sitter 高亮；预览态用 `TextView`；维护块列表（类型 + 源行范围）支持增量解析 |
| `preview/` | 封装 `TextView::markdown`；同步滚动锚点；自定义 Markdown 插件挂载点（公式、Mermaid 等扩展） |
| `export/` | HTML（pulldown-cmark + 主题 CSS）；PDF（M4 评估 Typst 或外部打印） |
| `fs/` | 打开/新建/保存/另存、`notify` 监听、自动保存、最近文件持久化、原子写 |
| `config/` | 配置读写（序列化、默认值、迁移）、设置项（主题、字号、字体、自动保存、行为开关） |
| `theme/` | 7 套预置主题（默认浅色 / 深色为 GitHub Light / Ayu Dark，另有古籍、One Dark、Nord、Dracula、RustRover Dark）与调色板（`presets.rs`），注入 gpui-kit 全局 `Theme` |
| `i18n/` | 界面文案（中文/英文），可后置 |

## 6. 关键设计决策

1. **单文件与工作区统一**：文档模型只认「一个文档」；单文件 = 会话里只有一个文档，工作区 = 会话里多个文档。数据层共用，视图层区分，避免返工。
2. **同步滚动**：逻辑行号 → 预览块起始行 → 滚动到块顶部；反向同理。若 gpui-kit 未暴露像素映射，则在封装层自行维护行号/块偏移映射表。
3. **增量解析**：块级结构，块带源行范围；编辑只重解析与脏区重叠的块。预览端只刷新变化块；若 `TextView` 只能整段重建，则按块缓存 + 防抖（约 100ms）。
4. **大文件策略**：编辑器号称 200K 行稳定，但预览与同步滚动需防抖、可视区渲染；超大文件降级为仅编辑。
5. **不做 WYSIWYG**：纯原生实现富文本光标与块级布局成本过高（约为源码编辑的 3~5 倍），且 IME 难调。
6. **平台顺序**：Windows 优先，重点验证中文输入法（微软拼音）、DirectWrite 字体、文件对话框；Linux 次之（wayland/x11），macOS 最后。
7. **配置**：`config.json`，字段向后兼容（`serde(default)`）。
8. **平台 UI 分层**：`src/platform/` 按 `cfg(target_os)` 分文件，各自实现窗口装饰（Linux/Windows 自绘标题栏与窗口按钮，macOS 用系统红绿灯）、标题栏左侧避让、双击行为；`chrome.rs` 等公共 UI 只调用统一接口，不写平台分支。

## 7. 里程碑与验收

| 阶段 | 内容 | 验收标准 | 状态 |
|---|---|---|---|
| **M0 可行性验证** | 依赖编译、`Editor` 加载/编辑 Markdown、`TextView` 渲染 GFM、Windows 中文输入、1MB 文件滚动、文件对话框方案 | Windows 上 demo 跑通，中文输入正常，版本锁定 | **基本完成（Linux）**：依赖 / 高亮 / GFM / 文件对话框已验证；Windows 与 1MB 滚动待测 |
| **M1 单文件 MVP** | 打开/新建/保存/另存、脏标记与关闭提示；Editor + Markdown 高亮；实时预览（标题、段落、列表、引用、表格、代码块、图片、链接）；视图切换（仅编辑/仅预览/分栏）；亮暗主题、字号；基础快捷键 | 任意 `.md` 打开→编辑→保存回读一致；GFM 预览准确；输入法正常 | **已完成（Linux 验证）**：编辑→防抖预览→自动保存→回读一致；关闭提示 / 另存为对话框待手工确认；Windows 输入法待验证 |
| **M2 工作区与编辑体验** | 打开文件夹、文件树、多标签、大纲；同步滚动；查找替换；自动保存、文件监听；最近文件、会话恢复 | 打开目录、多文件编辑、同步滚动对齐、外部修改可检测 | **已完成（Linux 验证）**：文件树、多标签、大纲、查找替换（Editor 内置 Ctrl+F/Ctrl+H）、自动保存、最近文件、会话恢复；同步滚动（编辑区 → 预览按块锚点 + `logical_scroll_top` 轮询反向同步，40ms）；`notify` 9 文件监听（外部修改自动重载 / 冲突提示，文件树自动刷新） |
| **M3 渲染扩展与性能** | 数学公式、Mermaid（通过 Markdown 插件机制）；任务列表交互、Front Matter、脚注、TOC；增量解析、防抖、大文件策略；图片粘贴与资源管理 | 1MB+ 文档编辑不卡顿，公式/图表渲染正确 | **已完成（Linux 验证）**：Front Matter（`FrontmatterPlugin`）、脚注（原生）、TOC（`[TOC]` 可点击目录）、任务列表勾选改写源码、公式（`$...$` / `$$...$$` 轻量 TeX→Unicode 渲染）、Mermaid（`merman` 0.12 纯 Rust 渲染：全部图类型生成 SVG 后经 gpui `SvgRenderer` 光栅化为图片，配色随应用主题编译为 merman Theme v2，后台线程渲染 + 缓存）、1MB+ 大文件降级仅编辑、图片粘贴到 `assets/`；预览保持 120ms 防抖 + `TextView` 增量 `set_text` |
| **M4 导出与可配置** | HTML/PDF 导出；自定义主题与快捷键；设置界面；插件/扩展机制；可选 Git 集成、全文搜索 | 导出 HTML/PDF 正确，设置可持久化 | **已完成（核心，Linux 验证）**：HTML / PDF 导出（PDF 纯 Rust 排版 + 字体子集化）；设置面板（主题/字号/自动保存/同步滚动/自定义主题/快捷键/扩展列表）；自定义主题（`custom_theme`）与快捷键（`keybindings`）；预览插件注册 API（`register_preview_plugin`）；**可选未做**：Git 集成、全文搜索 |

**第一阶段落地顺序**：M1 先做单文件最小闭环（编辑 → 预览 → 保存），但文档模型直接按多文档设计；M2 再接工作区。

**M2 实现备忘**：

- **同步滚动**：`doc.blocks()` 用 pulldown-cmark 给出块级行范围，编辑区顶部可见行 → 所在块 → `ListState::scroll_to` 对齐预览；反向因 `ScrollBounce` 接管滚轮不走 `ListState` 滚动回调，改为 40ms 轮询 `logical_scroll_top()` 取块起始行 → `EditorState::scroll_to_line`（目标行未排版时在 spawn 中迭代逼近）。程序滚动用抑制标记防止两侧互踢；状态栏可开关（配置项 `sync_scroll`）。
- **预览宽度挡位**：`app/mod.rs` 的 `PreviewWidth`（`standard` 900 / `wide` 1200 / `full` 铺满）决定 `app/pane.rs` 预览外层容器的 `max_w`；仅预览模式下状态栏右侧显示「预览宽度」按钮（`app/chrome.rs` 的 `preview_width_selector`，基于 `Popover` 向上展开 900 / 1200 / 铺满菜单），选择后写入 `config.json` 的 `preview_width`；分屏与编辑模式不显示。
- **面板宽度拖动**：`app/pane.rs` 的 `render_body` 用 gpui-kit `h_resizable` + `resizable_panel` 组成三栏（文件栏 / 主区域 / 大纲，两侧面板 `fixed` + `size_range(160..=520)`，隐藏时 `visible(false)`）；拖动结束由 `on_resize` 回调把两侧宽度写回 `MarkReaderApp` 与 `config.json` 的 `sidebar_width` / `outline_width`，启动时恢复。
- **文件监听**：`notify 9` 的 `recommended_watcher`，监听工作区递归 + 已打开但位于工作区外文件的父目录；400ms 轮询合并事件，结构变化刷新文件树，已打开文档匹配后 120ms 防抖并比较统一换行后的文本——无本地修改自动重载，有修改则 `window.prompt` 冲突提示（重新加载 / 保留当前内容）。

**M3 实现备忘**：

- **Markdown 插件**：`preview/extensions.rs` 每次渲染构造 `MarkdownExtensions`（`frontmatter()` + 5 个插件：`FrontmatterPlugin`、`MathInlinePlugin`、`MathBlockPlugin`、`MermaidPlugin`、`TocPlugin`）；`parser_revision` 取标题列表哈希，标题变化才触发重新解析，渲染器每帧刷新不重解析。
- **公式**：不引入 LaTeX 排版引擎，`preview/math.rs` 做 TeX → Unicode 美化转换（符号表、`\frac`、`\sqrt`、上/下标映射、`\text` 等）；未知命令降级为去掉反斜杠的名字。
- **Mermaid**：与 Zed 相同做法——手写绘制全部删除，改用纯 Rust 的 `merman`（0.12，`all-diagrams` + `layout-cytoscape` + `layout-dagre` + `svg`）解析 / 布局 / 生成 SVG；`preview/mermaid/render.rs` 把应用配色编译为 merman Theme v2（`ThemeCompiler::compile_json`，`auto_fix_contrast`）并带上 `SvgPipeline::resvg_safe`，文本宽度由 gpui `SvgRenderer::measure_text_width` 回调提供（`DeterministicTextMeasurer::with_width_callback`）；SVG 经 `SvgRenderer::render_single_frame`（2 倍平滑）光栅化为 `RenderImage`，以 `img(ImageSource::Render(..))` 显示。`mod.rs` 按「源码 + 主题」缓存（`OnceLock` + `Task` 保持后台渲染存活，完成后 `refresh_windows` 重绘，超出 128 张或主题切换时淘汰并 `drop_image`）；渲染中 / 失败时显示源码块。PDF 导出不再解析图，mermaid 代码块按源码文本输出。
- **任务 / TOC**：预览视图通过 `PreviewHooks` 暴露回调：`on_task_toggle` 根据 `TaskToggleEvent::marker_range()` 在编辑器中替换 `[ ]`/`[x]`；`TocPlugin` 的条目点击调用 `jump_to_outline`。任务勾选与图片粘贴后直接同步文档模型并立即刷新预览。
- **大文件策略**：`LARGE_FILE_BYTES = 1_000_000`；超阈值文档预览实体置空，分屏预览区显示降级提示，`refresh_preview_for` / 同步滚动 / 预览轮询均跳过。
- **图片粘贴**：`Editor::on_paste` 拦剪贴板 `Image` 与图片 `ExternalPaths`；`fs/images.rs` 写入文档同级 `assets/image-<时间戳>-<序号>.<扩展名>` 并返回 `![](assets/...)` 链接；未保存文档弹错误提示。
- **块级行范围**：`parse_blocks` 新增 `BlockKind::FrontMatter`，把 YAML front matter 归为单个块，避免与预览项数不一致。

**M4 实现备忘**：

- **PDF 导出**：`export/pdf.rs` 用 `pulldown-cmark`（额外开启 `ENABLE_MATH`）提取块（标题/段落/列表/引用/代码/表格/脚注/front matter），`ttf-parser` 度量字形做 CJK 逐字 + 西文按词换行，`printpdf` 0.7（`font_subsetting` 特性）+ 外部 TTF 字体输出 A4 分页 PDF。字体优先选择同时含拉丁与中文字形且为 TrueType（glyf）轮廓的字体（避开 printpdf 嵌入 CFF 字体时丢非 CJK 字形的问题），可用 `MARKREADER_PDF_FONT` 覆盖；`[TOC]` 展开为标题列表；Mermaid 代码块按源码输出。
- **设置面板**：`app/settings.rs` 在根视图最上层渲染遮罩层（`settings_open` 状态，顶栏齿轮或 `Ctrl+,` 切换），预置主题按钮组 / 字号 / 自动保存 / 同步滚动并即时写入 `config.json`；`config.theme` 保存预置主题 id；顶栏主题选择按钮（`app/chrome.rs` 的 `theme_selector`，基于 gpui-kit `Popover` 下拉）展示当前主题名称并可直接切换，`Ctrl+Shift+T` 在默认浅色 / 深色（GitHub Light ↔ Ayu Dark）之间切换。
- **自定义主题**：`config::CustomThemeConfig`（十六进制颜色字段）叠加到当前预置主题的 `Palette`；设置面板开启时写入当前配色的模板到 `custom_theme`；`theme::apply_theme_with_palette` 把生效配色同步到 gpui-kit 全局 `Theme`。
- **应用图标**：`assets/` 下为图标（Zed 风格炭黑底：中性灰垂直多段渐变 + 右上柔光 + 轻微暗角 + 亮度自适应噪点，逐像素对照 Zed 图标标定 + 白色：`][` 括号 + 上下双 V，上白下灰实心；`icon.svg` 矢量源 + 1024 PNG、多尺寸 ICO、ICNS）；顶栏品牌区与欢迎页通过 `gpui::img` 渲染内嵌 PNG；X11 由 `WindowOptions.icon`（128px）设置，Windows 由 `build.rs` + `embed-resource` 嵌入 `icon.ico`（`LoadImageW(hInstance, 1)`），macOS 由 `[package.metadata.bundle]` 指向 `icon.icns`，Linux 桌面入口模板为 `assets/markreader.desktop`。
- **自定义快捷键**：`config.keybindings` 在 `main::bind_keys` 启动时覆盖默认按键（`KeyBinding` 需要 `'static str`，启动时 `Box::leak`）；设置面板展示生效值。
- **预览插件注册**：`preview/extensions.rs` 维护外部注册器列表（`OnceLock<Mutex<...>>`），`build_extensions` 在内置插件后依次应用，解析器版本哈希包含插件名。

## 8. 风险与缓解

| 风险 | 影响 | 缓解 |
|---|---|---|
| gpui 0.3.0 发布不久，gpui-kit 刚迁移，API 可能变动 | 编译失败 / 返工 | M0 锁定版本；只沿稳定公开 API 封装 |
| `TextView` 增量更新能力未知 | 大文档预览卡顿 | M0 读源码确认；不行则块级缓存 + 防抖 |
| 同步滚动锚点 API 不明确 | 体验缺陷 | 封装层自行维护行号 ↔ 块偏移映射 |
| 公式 / Mermaid 需自写插件 | 工作量增加 | 放 M3，经 `TextView` 插件挂载点接入 |
| PDF 导出无现成能力 | 交付延迟 | M4 再评估 Typst / 外部打印 |
| 原生文件对话框缺失 | 体验不完整 | M0 验证 `rfd` 兼容性，或自绘简单对话框 |

## 9. 默认假设

1. 接受 gpui-kit 作为组件层（longbridge 商业桌面应用验证过的组件库）。
2. M1 只做单文件模式；文档模型按多文档设计，M2 接入工作区。
3. M1 只要求标准 GFM；公式、Mermaid、任务列表等扩展放 M3。
4. 不做 WYSIWYG。
