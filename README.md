# VoiletBuilder

基于 **Rust + [Native Shell](https://nsh.dev/) (NSH) 0.11.1** 打造的原生跨平台 C 语言 IDE。界面完全由 Rust 编写，Linux 使用 GTK 4 原生渲染，**不使用 WebView，也不依赖 WebKitGTK**。界面采用 Material Design 3 风格，参考官方 Material 3 Reply 示例的暖色浅色配色、左侧导航栏和圆角卡片，并支持深色主题切换。

## 核心特性

- **Material Design 3 界面**：默认暖色浅色主题，深色 / 浅色一键切换；左侧导航栏（项目、搜索、调试、终端、主题、关闭项目），圆角分区卡片，没有内容时显示欢迎页。
- **项目管理**：自动识别 CMake / Makefile / 单文件 C 项目，内置三种 C11 新建项目模板；文件树支持展开折叠、新建文件/目录、重命名、删除；支持打开文件夹、打开文件，也可以把路径作为命令行参数打开；项目内全文搜索。
- **多标签代码编辑器**：使用 NSH `Editor`，支持 C / C++ / CMake / Makefile 语法高亮、代码折叠、查找替换（`Ctrl+F`）、点击行号切换断点（或 `F9`）、调试当前行高亮、未保存标记、`Ctrl+S` / `Ctrl+Shift+S` 保存，原生支持中文输入法。
- **C 工具链与诊断**：自动探测 `gcc` / `clang` / `cmake` / `make` / `ninja` / `gdb` / `clangd`；构建（`Ctrl+B` / `F7`）、构建并运行（`F5`）、停止（`Shift+F5`）、清理；可切换 Debug / Release 和 gcc / clang；GCC/Clang 报错进入“问题”列表，点击跳转到对应位置。
- **`clangd` LSP 集成**：JSON-RPC stdio 客户端，提供诊断、代码补全、悬停提示和跳转到定义（`F12` 或 Ctrl+点击）；未安装 `clangd` 时自动降级。
- **GDB/MI2 调试器**：断点同步、继续（`F5`）、暂停、单步跳过（`F10`）、单步进入（`F8`）、单步跳出（`Shift+F8` / `Shift+F11`）、可点击调用栈、局部变量和 GDB 控制台。`F11` 被 NSH 用于切换全屏，因此单步进入改用 `F8`。
- **集成终端**：NSH `Terminal` 组件，后端是真实伪终端（Linux/macOS PTY，Windows ConPTY），工作目录跟随项目。

## 快捷键

| 快捷键 | 功能 |
| --- | --- |
| `Ctrl+O` | 打开文件夹 |
| `Ctrl+S` / `Ctrl+Shift+S` | 保存 / 全部保存 |
| `Ctrl+W` | 关闭当前标签 |
| `Ctrl+B` / `F7` | 构建 |
| `F5` | 构建并运行（调试时为继续） |
| `Shift+F5` | 停止 |
| `F9` | 切换断点 |
| `F10` / `F8` / `Shift+F8` | 单步跳过 / 进入 / 跳出 |
| `Ctrl+F` / `Ctrl+Shift+F` | 查找替换 / 项目搜索 |
| `F12` | 跳转到定义 |
| `Ctrl+J` | 显示 / 隐藏底部面板 |

## 本地开发与构建

需要 Rust stable（edition 2024）。Linux 还需要 GTK 4 开发包（4.14 以上，例如 Ubuntu 24.04 / Debian 13）：

```bash
sudo apt-get install -y build-essential pkg-config libgtk-4-dev

# 运行单元测试
cargo test

# 直接运行
cargo run --release

# 打开指定项目
cargo run --release -- /path/to/c-project
```

## 跨平台打包与 CI/CD

推送 `v*` 标签到 GitHub 后，`.github/workflows/package.yml` 自动构建并发布 Release：

- **Linux amd64 / arm64**：`.deb` 与 `.rpm` 安装包（含 `.desktop` 与图标，运行时依赖 GTK 4）
- **Windows x86_64**：便携 `.zip` 与 NSIS `setup.exe` 安装包
- 自动生成 `SHA256SUMS` 校验文件

Linux 本地打包：

```bash
cargo build --release
mkdir -p build/stage/usr/bin build/stage/usr/share/applications build/stage/usr/share/icons/hicolor/256x256/apps
install -m 0755 target/release/voiletbuilder build/stage/usr/bin/voiletbuilder
install -m 0644 packaging/voiletbuilder.desktop build/stage/usr/share/applications/voiletbuilder.desktop
install -m 0644 packaging/voiletbuilder.png build/stage/usr/share/icons/hicolor/256x256/apps/voiletbuilder.png
./packaging/build-deb.sh build/stage 0.3.0 amd64 dist
./packaging/build-rpm.sh build/stage 0.3.0 x86_64 dist
```

没有使用 `nsh package`，因为它会在 Linux 包里声明 WebKitGTK 6.0 依赖。
