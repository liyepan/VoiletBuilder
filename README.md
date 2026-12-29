# VoiletBuilder

基于 **Rust + [Native Shell](https://nsh.dev/) (NSH) 0.11.1** 打造的原生跨平台 C 语言 IDE。界面完全由 Rust 编写，Linux 使用 GTK 4 原生渲染，**不使用 WebView，也不依赖 WebKitGTK**。界面采用紧凑的桌面布局，默认使用深色主题，并可切换到浅色主题。

## 核心特性

- **TOML 工程与虚拟文件夹（`voilet.toml`）**：
  - 项目树采用虚拟文件夹管理，每个条目指向磁盘上的真实文件（可位于工程目录之外）；新建、重命名、删除虚拟文件夹以及增删工程文件都不会移动或删除磁盘文件。
  - 新建项目按平台和目标分类：本机程序仅展示当前宿主系统类别（Windows / Darwin / Linux），同时提供 Linux 交叉编译与单片机（ARM / RISC-V / 8051）。
  - 支持多构建配置（默认创建 `Debug` 和 `Release`，可随时新建配置），输出类型为可执行文件。
  - 继续兼容直接打开原有的 CMake / Makefile / 单文件 C 项目。
- **手动多版本编译器管理与 JSON 编译器描述**：
  - 编译器全部手动添加（选择类型与路径，不做自动扫描），支持同一类型多版本共存，添加时读取并记录版本号，保存在应用设置中。
  - 每个构建配置按“类型 + 版本”绑定编译器；若绑定版本不存在，构建时弹窗提示选择替代编译器。
  - 编译器选项分为通用层（优化、调试信息、警告、C 标准、头文件路径、宏定义、库路径、库、额外参数）和由 `compilers/*.json` 定义的编译器专用层，构建设置界面根据 JSON 描述动态生成，且按编译器类型分别保存专用选项。
  - **支持的目标与编译器**：
    - **Windows 本机**：`clang-msvc`、`clang-mingw`（使用 Clang 编译，可配置 MSVC/Windows SDK 或 MinGW 路径，支持 32/64 位输出并检查缺失库）
    - **Linux 本机**：`linux-gcc`、`linux-clang`
    - **Darwin 本机**：系统 `darwin-clang`
    - **Linux 交叉编译**：支持 x86 / ARM / RISC-V（32/64 位），使用交叉 GCC 或 Clang + 目标 Sysroot
    - **单片机**：ARM（`arm-none-eabi-gcc`，默认开启 `nosys.specs`）、RISC-V（`riscv-none-elf-gcc` / `riscv64-unknown-elf-gcc`，自动适配 newlib 或 picolibc）、8051（`sdcc`，内置 `sdcc_compat.h` 供 `clangd` 解析扩展关键字）
- **内置 Ninja 增量构建与 `clangd` 集成**：
  - 自动生成 `build/<配置>/build.ninja` 与 `build/<配置>/compile_commands.json`，不污染工程根目录。
  - 发行包内置 Ninja（附带 Apache-2.0 许可证），支持头文件依赖跟踪增量构建（GCC/Clang 使用 `-MD -MF`，SDCC 自动扫描包含关系生成依赖文件）。
  - 支持命令行无头构建：`voiletbuilder --build|--rebuild|--clean <工程目录> [--config 名称]`。
  - `clangd` LSP 自动指向当前配置的构建目录（`--compile-commands-dir`），提供诊断、补全、悬停提示与跳转到定义（`F12`）。
- **多标签代码编辑器、GDB/MI2 调试器与集成终端**：
  - NSH `Editor` 支持 C / C++ / CMake / Makefile 语法高亮、代码折叠、查找替换（`Ctrl+F`）、断点与调试行高亮，原生支持中文输入法。
  - GDB/MI2 调试器支持断点同步、继续（`F5`）、单步跳过（`F10`）、单步进入（`F8`）、单步跳出（`Shift+F8`）、调用栈、局部变量与 GDB 控制台。
  - NSH `Terminal` 提供真实伪终端（Linux/macOS PTY，Windows ConPTY）。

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

需要 Rust stable（edition 2024）。Linux 还需要 GTK 4 开发包（4.14 以上，例如 Ubuntu 24.04 / Debian 13）以及 `ninja-build`：

```bash
sudo apt-get install -y build-essential pkg-config libgtk-4-dev ninja-build

# 运行单元测试
cargo test

# 直接运行
cargo run --release

# 打开指定项目
cargo run --release -- /path/to/c-project

# 无头构建 TOML 工程
cargo run --release -- --build /path/to/vb-project --config Debug
```

## 跨平台打包与 CI/CD

推送 `v*` 标签到 GitHub 后，`.github/workflows/package.yml` 自动构建并发布 Release（均内置 Ninja 及其 Apache-2.0 许可证）：

- **Linux amd64 / arm64**：`.deb` 与 `.rpm` 安装包（含 `.desktop`、图标、`/usr/lib/voiletbuilder/ninja` 与许可证，运行时依赖 GTK 4，不含 WebKitGTK）
- **Windows x86_64**：便携 `.zip` 与 NSIS `setup.exe` 安装包（含 `tools/ninja.exe` 与许可证）
- 自动生成 `SHA256SUMS` 校验文件

Linux 本地打包：

```bash
cargo build --release
mkdir -p build/stage/usr/bin build/stage/usr/lib/voiletbuilder build/stage/usr/share/doc/voiletbuilder \
         build/stage/usr/share/applications build/stage/usr/share/icons/hicolor/256x256/apps
install -m 0755 target/release/voiletbuilder build/stage/usr/bin/voiletbuilder
install -m 0755 "$(command -v ninja)" build/stage/usr/lib/voiletbuilder/ninja
install -m 0644 packaging/THIRD_PARTY_LICENSES/NINJA-LICENSE.txt build/stage/usr/share/doc/voiletbuilder/NINJA-LICENSE.txt
install -m 0644 packaging/voiletbuilder.desktop build/stage/usr/share/applications/voiletbuilder.desktop
install -m 0644 packaging/voiletbuilder.png build/stage/usr/share/icons/hicolor/256x256/apps/voiletbuilder.png
./packaging/build-deb.sh build/stage 0.4.0 amd64 dist
./packaging/build-rpm.sh build/stage 0.4.0 x86_64 dist
```

没有使用 `nsh package`，因为它会在 Linux 包里声明 WebKitGTK 6.0 依赖。
