# MarkReader

参考 [Typora](https://typora.io/) 观感的原生 Markdown 编辑器：**Rust + GPUI**（Zed 的 UI 框架）编写，
采用「**源码编辑 + 分栏实时预览**」模式（不做 WYSIWYG）。

> 方案与里程碑见 [`doc/plan.md`](doc/plan.md)；安装包：Windows 由 Inno Setup 6 打包（`installer/build.ps1`）、Linux 由 `installer/build-linux.sh` 生成 `.deb` / 便携 `tar.gz`、macOS 由 `installer/build-macos.sh` 生成 `.app` / `.dmg` / `.zip`，实机验证记录见 [`doc/linux-verification.md`](doc/linux-verification.md)。

![浅色主题 · 分屏预览](doc/screenshots/light-split.png)

## 功能

**编辑与文档**

- 新建 / 打开 / 保存 / 另存为（原子写入：临时文件 + rename），未保存标记（顶栏圆点、标签圆点、状态栏）
- 关闭标签 / 关闭窗口时对未保存文档弹窗确认（保存 / 不保存 / 取消）
- 源码编辑器：gpui-kit `Editor` + tree-sitter Markdown 语法高亮、软换行、无行号（贴近 Typora 观感）；内置查找 / 替换（`Ctrl+F` / `Ctrl+H`）
- 视图模式：**编辑 / 分屏 / 预览**（顶栏分段按钮或快捷键）
- 自动保存（900ms 防抖，状态栏可开关）
- 图片粘贴：编辑器内 `Ctrl+V` 粘贴剪贴板位图或图片文件路径，自动保存到文档旁 `assets/` 并插入 `![](assets/...)`（未保存文档会提示先保存）
- 外部文件监听（`notify` 9）：外部修改已打开文件时，未改动则自动重载并提示，有未保存修改则弹出「重新加载 / 保留当前内容」冲突提示；工作区文件树自动刷新
- 大文件策略：文档超过 1MB 自动降级为纯编辑模式（预览区显示提示，跳过预览解析与同步滚动）

**预览与渲染扩展**

- 实时预览：gpui-kit `TextView` 渲染 GFM（标题、段落、列表、任务列表、引用、表格、代码块高亮、链接、图片、删除线、脚注），输入防抖 120ms
- YAML Front Matter 键值列表；单独一行的 `[TOC]` 渲染为可点击目录；预览中点击复选框直接改写源码的 `[ ]` / `[x]`
- 数学公式：`$...$` 行内与 `$$...$$` 块级公式，原生 TeX → Unicode 轻量渲染（希腊字母、分数、根号、上下标、常见运算符，不依赖外部排版引擎）
- Mermaid：` ```mermaid ` 代码块由纯 Rust 的 [`merman`](https://crates.io/crates/merman) 解析 / 布局并生成 SVG，再经 gpui 的 `SvgRenderer` 光栅化为图片显示（**与 Zed 的做法一致**），不跳转浏览器：
  - 覆盖 merman 支持的全部 34 个 Mermaid 官方图族：`flowchart` / `graph`、`sequenceDiagram`、`classDiagram`、`stateDiagram-v2`、`erDiagram`、`requirementDiagram`、`C4` 系列、`architecture-beta`、`mindmap`、`gantt`、`journey`、`timeline`、`gitGraph`、`kanban`、`packet-beta`、`block-beta`、`pie`、`quadrantChart`、`xychart-beta`、`sankey-beta`、`radar-beta`、`treemap-beta`、`zenuml`，以及 ishikawa、cynefin、venn、wardley、railroad、usecase、swimlane、treeView、eventmodeling、agentflow、info
  - 配色由当前应用配色（7 套预置主题 / 自定义主题的 `Palette`）编译为 merman Theme v2 原生主题，随浅色 / 深色与主题切换自动重绘
  - 渲染在后台线程进行，按「源码 + 主题」缓存（最多 128 张）；渲染完成前或渲染失败时先显示源码占位
- 编辑区 ↔ 预览双向同步滚动（默认开启，状态栏「同步滚动」可切换）：编辑区 → 预览按块锚点对齐；预览 → 编辑区按块起始行对齐
- 预览文档宽度挡位：仅预览模式下状态栏显示「预览宽度」按钮，点击展开 **900 / 1200 / 铺满** 菜单（写入 `config.json` 的 `preview_width`）

**工作区与导航**

- 工作区文件夹 + 文件树（过滤非 Markdown 文件与空目录，目录可展开 / 刷新）
- 多标签页（切换、关闭、`+` 新建、← / → 切到前 / 后一个标签、标签多了可横向滚动）
- 文档大纲（右侧独立面板，可单独开关，点击跳转到编辑器对应行）
- 左侧文件栏与右侧大纲面板可拖动分隔条调整宽度（160–520px，写入 `config.json` 的 `sidebar_width` / `outline_width`）
- 最近文件、会话恢复（工作区、打开的文件、激活项、主题、视图模式、字号）

**外观与可配置**

- 7 套预置主题：GitHub Light（默认浅色）、古籍、Ayu Dark（默认深色，取自 Zed）、One Dark、Nord、Dracula、**RustRover Dark**（JetBrains New UI 深色）；顶栏主题下拉显示当前主题名，配色同步注入 gpui-kit 全局 `Theme`
- 字号缩放（`Ctrl+=` / `Ctrl--` / `Ctrl+0`，编辑器与预览同步）
- 设置面板：顶栏齿轮按钮或 `Ctrl+,` 打开；预置主题、字号、自动保存、同步滚动、自定义主题开关、快捷键与预览扩展列表；面板内容可滚动，滚轮不会穿透到后面的窗体；修改立即生效并写入 `config.json`
- 自定义主题：`config.json` 的 `custom_theme` 字段（十六进制颜色）；设置面板可一键以当前预置主题配色生成模板，修改颜色后重启生效
- 自定义快捷键：`config.json` 的 `keybindings`（动作名 → 按键串），重启生效
- 预览插件注册 API：`preview::register_preview_plugin(name, |extensions| ...)` 可追加自定义 Markdown 插件；`registered_preview_plugins()` 查看已注册的外部插件
- 应用图标：炭黑底色 + 白色「`][` 括号 + 上下双 V」，源文件在 `assets/`（`icon.svg` / `icon.png` / `icon.ico` / `icon.icns` / `icon.rc` / `markreader.desktop`），顶栏品牌区与欢迎页已使用；Windows 由 `build.rs` 把 `.ico` 嵌入 exe、启动时用 `set_app_identity` 设置 AUMID `com.xxyloker.markreader`，X11 由 `WindowOptions.icon` 设置，macOS 走 `[package.metadata.bundle]` 的 `.icns`

**导出**

- **HTML 导出**：独立完整文档，内嵌当前主题 CSS
- **PDF 导出**：纯 Rust 排版与生成（`printpdf` 0.7 + `ttf-parser`），A4 自动分页；支持标题、段落、列表、引用、表格、代码块（Mermaid 按源码文本输出）、脚注、Front Matter、`[TOC]` 展开、公式（美化文本）；自动选择系统中文字体并做字体子集化（可用环境变量 `MARKREADER_PDF_FONT` 指定字体）

**安装包与发布**

- Windows：Inno Setup 6 安装包（`installer/`）：x64，默认按当前用户安装（向导中可切换为所有用户）；开始菜单快捷方式写入 AppUserModelID（与程序内 AUMID 一致，避免任务栏分身）、可选桌面快捷方式与卸载程序；中文安装向导
- Linux：`installer/build-linux.sh` 生成 `.deb`（`/usr/bin/markreader` + `/usr/share/applications/markreader.desktop` + hicolor 各尺寸图标 + 维护脚本）与便携 `tar.gz`
- macOS：`installer/build-macos.sh` 用 cargo-bundle 生成 `MarkReader.app` 并打包为 `.dmg` / `.zip`，默认同时构建 Apple Silicon（`aarch64-apple-darwin`）与 Intel（`x86_64-apple-darwin`）两个架构，ad-hoc 签名
- 推送 `v*` tag 时 `.github/workflows/release.yml` 自动构建三平台安装包并上传到 GitHub Release（Windows **只发布安装包，不提供裸 exe**）

## 截图

| 浅色 · 分屏 | 深色 · 分屏 |
| --- | --- |
| ![light](doc/screenshots/light-split.png) | ![dark](doc/screenshots/dark-split.png) |

| 多标签 + 大纲 | 欢迎页 |
| --- | --- |
| ![tabs](doc/screenshots/tabs-outline.png) | ![welcome](doc/screenshots/welcome.png) |

| 渲染示例 | Mermaid 与任务列表 |
| --- | --- |
| ![render](doc/screenshots/m3-render.png) | ![mermaid](doc/screenshots/m3-mermaid-tasks.png) |

| 设置面板 | 自定义主题 | PDF 导出预览 |
| --- | --- | --- |
| ![settings](doc/screenshots/m4-settings.png) | ![custom theme](doc/screenshots/m4-custom-theme.png) | ![pdf](doc/screenshots/m4-pdf.png) |

同步滚动（编辑区滚动到文末，预览自动跟随）：

![sync scroll](doc/screenshots/sync-scroll.png)

## 快捷键

| 快捷键 | 功能 |
| --- | --- |
| `Ctrl+N` | 新建文档 |
| `Ctrl+O` | 打开文件 |
| `Ctrl+Shift+O` | 打开文件夹 |
| `Ctrl+S` / `Ctrl+Shift+S` | 保存 / 另存为 |
| `Ctrl+W` | 关闭当前标签 |
| `Ctrl+Shift+B` | 显示 / 隐藏左侧文件树侧栏 |
| `Ctrl+Shift+L` | 显示 / 隐藏右侧大纲面板 |
| `Ctrl+Shift+V` | 切换视图模式（编辑 → 分屏 → 预览） |
| `Ctrl+Shift+T` | 切换默认浅色 / 深色主题（GitHub Light ↔ Ayu Dark） |
| `Ctrl+Shift+E` | 导出 HTML |
| `Ctrl+Shift+P` | 导出 PDF |
| `Ctrl+,` | 打开 / 关闭设置面板 |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | 放大 / 缩小 / 重置字号 |
| `Ctrl+F` / `Ctrl+H` | 编辑器内查找 / 替换（gpui-kit 内置） |
| `Ctrl+Q` | 退出 |

## 技术栈

| 能力 | 选型 |
| --- | --- |
| UI / 窗口 | `gpui` 0.3.0（经 `gpui-kit` 1.2 引入） |
| 组件层 | `gpui-kit` 1.2（`Editor`、`TextView::markdown`、可拖动的 `h_resizable` 分栏、按钮 / 图标等 60+ 组件） |
| 语法高亮 | gpui-kit `tree-sitter` 特性：markdown、markdown-inline、rust、python、js、ts、bash、yaml、toml、html、css、go、c |
| 解析 / 导出 | `pulldown-cmark` 0.13（GFM 选项、块级行范围、HTML 导出；预览扩展另用 gpui-kit 的 Markdown 插件机制） |
| Mermaid | `merman` 0.12.5（`all-diagrams` / `layout-dagre` / `layout-cytoscape` / `svg`）解析、布局并生成 SVG；gpui `SvgRenderer`（底层 `resvg` / `usvg`）光栅化 |
| 配置 | `serde` + `serde_json`（`config.json`，字段可选向后兼容） |
| 文件监听 | `notify` 9（`recommended_watcher`，轮询合并事件 + 防抖） |
| 文件对话框 | GPUI 内置 `cx.prompt_for_paths` / `prompt_for_new_path`（Windows 原生对话框，Linux 走 xdg-desktop-portal），不引入 `rfd` |
| 图片（窗口图标等） | `image` 0.25（png） |
| PDF 导出 | `printpdf` 0.7（字体子集化）+ `ttf-parser` 0.25（字形宽度与换行） |
| Windows 打包 | Inno Setup 6（`installer/markreader.iss` + `installer/build.ps1`，中文语言包 `ChineseSimplified.isl`） |
| Linux 打包 | `dpkg-deb`（`installer/build-linux.sh`，生成 `.deb` 与便携 `tar.gz`，依赖仅按二进制实际符号推算） |
| macOS 打包 | `cargo-bundle` + `installer/build-macos.sh`（`.app` → `.dmg` / `.zip`，ad-hoc 签名） |

## 构建与运行

要求：Rust **1.95+**（`merman` 的 MSRV；本机 1.100），Windows 或 Linux 下 GPU / Wayland 或 X11 会话（macOS 未实测）。

```bash
cargo run                      # 启动编辑器（恢复上次会话）
cargo run -- path/to/note.md   # 打开指定文件
cargo run -- path/to/notes/    # 打开文件夹作为工作区
cargo test                     # 单元测试（解析、统计、文档模型、文件树、配置、导出、Mermaid 主题…）
cargo build --release          # 发布构建
```

### Windows 安装包（Inno Setup）

发布构建的 Windows 安装包由 Inno Setup 6 打包，脚本在 `installer/`：

```powershell
cargo build --release
powershell -ExecutionPolicy Bypass -File installer\build.ps1
# → target\installer\MarkReader-Setup-<版本>.exe
```

- 本机需安装 Inno Setup 6（`winget install JRSoftware.InnoSetup`）；版本号默认取 `Cargo.toml` 的 `version`，也可用 `-Version 0.2.0` 指定
- 安装包为 x64（`ArchitecturesInstallIn64BitMode=x64compatible`）；开始菜单快捷方式经 `assets/install-windows-shortcut.ps1` 写入 AppUserModelID
- 发布流程：先把 `Cargo.toml` 的 `version` 与 tag 对齐，再推 `v*` tag；`release.yml` 会校验 tag 与 `Cargo.toml` 版本一致，否则构建失败（`workflow_dispatch` 只上传 artifact）

### Linux 安装包（.deb / tar.gz）

Linux 的 `.deb` 与便携 `tar.gz` 由 `installer/build-linux.sh` 打包（依赖 `dpkg-deb`、`strip`、`objdump`、`python3` + Pillow）：

```bash
cargo build --release
sh installer/build-linux.sh
# → target/installer/markreader_<版本>_amd64.deb
# → target/installer/markreader-v<版本>-linux-x86_64.tar.gz
```

- 版本号默认取 `Cargo.toml` 的 `version`，也可用 `sh installer/build-linux.sh 0.2.0` 指定
- `.deb` 内容：`/usr/bin/markreader`（已 strip）、`markreader.desktop`、hicolor 图标（16–512 px PNG + scalable SVG）、文档与版权；`postinst` / `postrm` 刷新图标缓存与桌面数据库
- 依赖：脚本用 `objdump -T` 读取二进制实际引用的最高 `GLIBC_*` 版本，自动写入 `Depends: libc6 (>= …)`；运行需要 `libxcb1`、`libxcb-xkb1`、`libxkbcommon0`、`libxkbcommon-x11-0`、`libgcc-s1`，`Recommends: fonts-noto-cjk`
- 安装：`sudo apt install ./markreader_<版本>_amd64.deb`（或 `sudo dpkg -i …`）；卸载 `sudo apt remove markreader`
- **glibc 兼容性**：`.deb` 只能安装到 glibc 不低于构建机的系统；在 Ubuntu 26.04（glibc 2.43）本机构建的包需要同等或更新系统，面向更多发行版发布时请在较老基线（如 CI 的 `ubuntu-24.04`，glibc 2.39）上构建；本机也可以用 `MARKREADER_BIN=target/x86_64-unknown-linux-gnu/release/markreader sh installer/build-linux.sh` 指定 `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.39` 交叉编译的低 glibc 二进制
- 便携包 `tar.gz`：解包后得到 `markreader` 可执行文件与 `assets/`（图标、`install-linux-icon.sh`、`markreader.desktop`），运行 `sh assets/install-linux-icon.sh "$(command -v markreader)"` 安装图标与桌面入口

### macOS 安装包（.app / dmg / zip）

macOS 的 `.app` / `.dmg` / `.zip` 由 `installer/build-macos.sh` 打包（需在 macOS 上执行，依赖 Xcode CLT 与 `cargo-bundle`）：

```bash
cargo install cargo-bundle --locked
rustup target add aarch64-apple-darwin x86_64-apple-darwin
sh installer/build-macos.sh
# → target/installer/markreader-<版本>-aarch64-apple-darwin.{dmg,zip}
# → target/installer/markreader-<版本>-x86_64-apple-darwin.{dmg,zip}
```

- 版本号默认取 `Cargo.toml` 的 `version`，也可用 `sh installer/build-macos.sh 0.2.0` 指定；只打单个架构时在后面追加目标，如 `sh installer/build-macos.sh 0.2.0 aarch64-apple-darwin`
- 应用名与图标来自 `Cargo.toml` 的 `[package.metadata.bundle]`（`MarkReader` / `assets/icon.icns`）；脚本会对 `.app` 做 `codesign --force --deep --sign -`（ad-hoc 签名）
- 未做 Developer ID 签名与公证：首次打开需右键「打开」；若提示「已损坏」，执行 `xattr -dr com.apple.quarantine /Applications/MarkReader.app`
- CI：`release.yml` 的 `macos-package` job 在 `macos-latest` 上交叉编译两个架构并串行打包

### Linux 本机说明（无开发包的机器）

本机未安装 fontconfig / libxkbcommon / libxcb 的开发包，仓库通过两层配置解决：

- `.cargo/config.toml`：`RUST_FONTCONFIG_DLOPEN=1`（运行时 dlopen fontconfig）与相对路径 `LIBRARY_PATH=.cargo/lib`
- `.cargo/lib/`：指向系统运行时库的无版本号符号链接（`libxcb.so`、`libxkbcommon.so`、`libxkbcommon-x11.so`，由 `.gitignore` 忽略，不入库）

在装有常规开发包（`libxkbcommon-dev`、`libwayland-dev`、`fontconfig` 等）的机器上无需上述配置，删除 `.cargo/config.toml` 即可。

### 修改应用图标

图标源与生成脚本都在 `assets/`；改图标时按下面顺序一次性更新所有产物：

1. 修改 `assets/gen_icon.py` 并生成资产：
   `python3 assets/gen_icon.py` → 重新生成 `icon.png` / `icon.ico` / `icon.icns` / `icon.svg`
2. 安装桌面图标：
   - Linux：`assets/install-linux-icon.sh [可执行文件路径]`（hicolor 各尺寸 + `markreader.desktop` + 刷新缓存）
   - Windows：`powershell -ExecutionPolicy Bypass -File assets\install-windows-shortcut.ps1`（开始菜单快捷方式 + 图标 + AppUserModelID，默认指向 `target/release/markreader.exe`）
3. 重新编译（图标会嵌入界面品牌区、X11 窗口、exe 与 macOS bundle）：`cargo build --release`、`cargo build --features driver`、`cargo zigbuild --release --target x86_64-pc-windows-gnu`、`cargo zigbuild --target aarch64-apple-darwin`

### 调试 / 自动化验证（gpui-kit driver）

```bash
cargo build --features driver
printf 'windows\nwait 500\nclick id:btn-theme\nwait 300\nclick id:theme-option-dracula\nquit\n' \
  | GPUI_KIT_DRIVER=stdin ./target/debug/markreader path/to/note.md
```

driver 模式可模拟点击、按键、输入、滚动并做元素查询；界面主要元素都带有 `id`（如 `mode-split`、`btn-theme`、`theme-option-<主题 id>`、`btn-preview-width`、`preview-width-option-*`、`tree:<path>`、`tab-close:<id>`）与无障碍标签，便于自动化测试。

## 项目结构

```
MarkReader/
├── Cargo.toml                  # gpui-kit 1.2 + merman + tree-sitter 语言特性 + pulldown-cmark …
├── build.rs                    # 仅 Windows：用 embed-resource 把 assets/icon.ico 嵌入 exe
├── assets/                     # 应用图标与脚本：gen_icon.py / install-linux-icon.sh / install-windows-shortcut.ps1 / icon.svg / icon.png / icon.ico / icon.icns / icon.rc / markreader.desktop
├── installer/                  # 安装包：Windows（markreader.iss / build.ps1 / ChineseSimplified.isl）、Linux（build-linux.sh）、macOS（build-macos.sh）
├── .github/workflows/          # quality.yml（fmt / clippy / test）、release.yml（tag 构建并发布三平台安装包）
├── .cargo/                     # 本机 Linux 构建环境配置（fontconfig dlopen + 库符号链接）
├── doc/
│   ├── plan.md                 # 方案与里程碑
│   ├── linux-verification.md   # Linux 实机验证记录
│   └── screenshots/            # README 截图
├── src/
│   ├── main.rs                 # 入口：窗口、主题初始化、快捷键绑定、AUMID 设置
│   ├── lib.rs                  # 模块声明
│   ├── actions.rs              # 应用级 Action（keymap 分发）
│   ├── app/                    # 根视图、布局、命令分发、窗口状态
│   │   ├── mod.rs              # MarkReaderApp：会话恢复、打开/保存/自动保存/导出、关闭确认
│   │   ├── chrome.rs           # 顶栏、状态栏、欢迎页、窗口控制占位
│   │   ├── settings.rs         # 设置面板（主题/字号/行为/自定义主题/快捷键/扩展）
│   │   ├── sidebar.rs          # 文件树侧栏、右侧大纲、最近文件
│   │   └── pane.rs             # 标签栏、编辑器 / 预览分栏、可拖动分隔条、预览宽度挡位
│   ├── platform/               # 按平台拆分的窗口外观与控件
│   │   ├── mod.rs              # 平台选择与统一接口
│   │   ├── windows.rs          # Windows 自绘标题栏与窗口按钮
│   │   ├── linux.rs            # Linux 客户端装饰与窗口按钮
│   │   └── macos.rs            # macOS 原生红绿灯与标题栏配置
│   ├── workspace/              # 会话：文档集合、文件树、最近文件
│   │   ├── mod.rs
│   │   └── tree.rs
│   ├── document/               # 文档模型：内容、脏标记、行索引、BOM / CRLF
│   ├── editor/                 # gpui-kit Editor 封装（Markdown 模式）
│   ├── parse/                  # GFM 选项、大纲、字数统计、块级行范围
│   ├── preview/                # gpui-kit TextView 封装（相对路径图片解析）
│   │   ├── mod.rs
│   │   ├── extensions.rs       # 预览扩展装配与回调钩子
│   │   ├── math.rs             # LaTeX → Unicode 公式插件
│   │   ├── mermaid/            # Mermaid 渲染（merman 生成 SVG → SvgRenderer 光栅化）
│   │   │   ├── mod.rs          # 插件入口、缓存与后台渲染
│   │   │   └── render.rs       # 主题编译、merman SVG 渲染与光栅化
│   │   └── toc.rs              # [TOC] 目录插件
│   ├── export/                 # 导出：HTML（mod.rs，pulldown-cmark + 主题 CSS）与 PDF（pdf.rs）
│   ├── fs/                     # 文件读写（原子写入）、监听（watcher.rs）、图片资源（images.rs）
│   ├── config/                 # config.json 读写、最近文件
│   ├── theme/                  # 预置主题（presets.rs，7 套）与配色，同步 gpui-kit 全局 Theme
│   └── i18n/                   # 界面文案
```

## 设计要点

- **数据层与视图层分离**：`document` / `workspace` 为纯数据模型（单文件与多文档共用），`app` 负责把文档绑定到 gpui-kit 的 `Editor` / `TextView` 实体并订阅变更事件。
- **预览防抖**：编辑器每次变更同步文档模型（脏标记、大纲、统计），预览以 120ms 防抖调用 `TextViewState::set_text` 重新解析。
- **Markdown 插件**：公式、Mermaid、TOC 都通过 gpui-kit `MarkdownExtensions` 注册为自定义节点解析器 / 渲染器，不修改 TextView 源码；`parser_revision` 只随标题列表变化，避免每帧重新解析。
- **Mermaid 管线**：merman 解析 / 布局 / 出 SVG（后台线程）→ gpui `SvgRenderer` 光栅化 → 以 `RenderImage` 显示；应用 `Palette` 编译为 merman Theme v2，主题切换即触发重渲染；结果按「源码 + 主题」缓存，超出 128 张按最近使用淘汰。
- **原子写入**：保存时写同目录临时文件并 `rename`，避免写入中断损坏原文件；保存后记录写入时的文本快照，自动保存不会误清除之后的新输入。
- **编码 / 换行**：读入时剥离 UTF-8 BOM、统一 LF 处理，写回时恢复原始 BOM 与 CRLF / LF。
- **配置向后兼容**：`config.json` 所有字段均为 `Option` 并带 `serde(default)`，旧配置可直接读取；面板宽度、预览宽度等布局状态也写入其中。
- **导出**：HTML 与 PDF 都使用独立的 `pulldown-cmark` 管线；PDF 不依赖外部排版工具，自行排版并嵌入字体子集。
- **可配置**：7 套预置主题、字号、自动保存、同步滚动、预览宽度挡位、面板宽度即时生效；自定义主题颜色与快捷键通过 `config.json` 配置并在重启后生效。

## 已知限制

- 未做 WYSIWYG（按计划决定）。
- 同步滚动基于块级行范围锚点（源码行 ↔ 预览块），复杂排版下为近似对齐而非像素级对齐；预览 → 编辑区同步通过 40ms 轮询实现。
- 数学公式为轻量 TeX → Unicode 美化渲染（不做专业数学排版）；Mermaid 图以图片形式渲染（merman 生成 SVG 后光栅化），预览中不能直接选中图内文字，需在编辑区查看源码。
- 文档超过 1MB 后预览降级为仅编辑（不再实时渲染）。
- 文件对话框在 Linux 依赖 xdg-desktop-portal：若系统缺少 portal，会在状态栏提示错误。
- 公式、Mermaid、图片粘贴尚未同步到 HTML 导出（导出仍为纯 GFM 管道）。
- PDF 导出采用内置排版（非浏览器级 CSS 排版）：复杂表格列宽不自动对齐，Mermaid 代码块按源码文本输出；需要系统中文字体，找不到时可通过 `MARKREADER_PDF_FONT` 指定 TTF/TTC 字体文件。
- 自定义主题颜色（`custom_theme`）与快捷键（`keybindings`）修改后需重启生效；Git 集成、工作区全文搜索尚未实现。
- Windows 安装包未做代码签名，首次运行可能触发 SmartScreen 提示；安装包按 x64 打包。
- Linux `.deb` 未做签名，且 `Depends: libc6` 按构建机实际引用的 glibc 版本写入：在新系统上构建的包无法安装到老发行版；跨发行版分发建议用 CI（`ubuntu-24.04`）构建或使用便携 `tar.gz`。
- macOS 未实机验证过界面行为（仅交叉编译与打包通过）；macOS 安装包未做 Developer ID 签名与公证（ad-hoc 签名，首次打开需右键「打开」）；Linux 原生 Wayland 下任务栏图标由桌面环境按 `app_id`（`markreader`）匹配 `.desktop` 文件，可安装 `assets/markreader.desktop` 与 `assets/icon.png` 到 `~/.local/share/applications/` 与 `~/.local/share/icons/hicolor/256x256/apps/markreader.png`。
