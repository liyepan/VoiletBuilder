# VoiletBuilder

原生 **C 语言 IDE**，基于 **Rust + GPUI Kit 1.1.0** 构建，纯 GPU 原生渲染，**零 WebView / Electron 依赖**。

## 核心特性

- **可停靠 IDE 布局**：基于 `gpui-kit` 的 `DockArea`，左侧文件资源管理器、中央多标签代码编辑器、右侧 GDB 调试器与构建配置、底部构建输出 / 问题列表 / 集成终端，采用 **Google Material Design 3（M3）** 紫罗兰色阶与 tonal surface 层次设计，支持深浅色主题一键切换。
- **项目管理与模板**：自动识别 CMake / Makefile / 单文件 C 项目；支持一键创建「单文件 C」「Makefile」「CMake」项目模板，支持文件/目录的新建、重命名与删除。
- **原生代码编辑器**：Tree-sitter C / C++ / CMake / Makefile 语法高亮、行号、代码折叠、搜索替换、多标签脏标记与保存。
- **clangd LSP 集成**：自动检测本机 `clangd`，提供代码补全、悬浮文档、跳转定义与实时诊断（未安装 `clangd` 时自动降级为基础高亮模式）。
- **C 构建与运行系统**：自动检测 `gcc` / `clang` / `cmake` / `make` / `ninja`，支持 Debug / Release 切换、自定义编译参数、实时流式构建日志，**点击编译错误/警告行直接跳转源码对应行列**。
- **GDB/MI2 调试器**：支持行号槽断点标记（`F9`）、当前暂停行高亮、启动/继续/单步跳过（`F10`）/单步进入（`F11`）/跳出（`Shift+F11`）/暂停/停止、调用栈点击跳转、局部变量监视与 GDB 控制台。
- **集成 PTY 终端**：内置真实 Shell 会话（`portable-pty`），工作目录自动同步当前项目。

## 常用快捷键

| 快捷键 | 功能 |
| --- | --- |
| `Ctrl+O` | 打开项目目录 |
| `Ctrl+S` / `Ctrl+Shift+S` | 保存当前文件 / 保存全部 |
| `F7` / `Ctrl+B` | 构建项目 |
| `F5` | 构建并运行 |
| `F9` | 在当前行添加 / 移除断点 |
| `F10` / `F11` / `Shift+F11` | 单步跳过 / 单步进入 / 跳出 |

## CI/CD 与发行包

推送至 Gitea 后通过 Push Mirror 同步到 GitHub，GitHub Actions 自动构建并发布以下产物：

- **Linux amd64**：`.deb` + `.rpm`
- **Linux arm64**：`.deb` + `.rpm`（原生 `ubuntu-24.04-arm` 构建）
- **Windows x86_64**：便携 `.zip` + NSIS 安装包（`.exe`）

## 本地构建

```bash
cargo test
cargo build --release
```
