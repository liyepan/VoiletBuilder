# VoiletBuilder

基于 **Kotlin + JetBrains Compose Multiplatform (Desktop)** 与官方 **Google Material Design 3 (`material3`)** 打造的原生跨平台 C 语言 IDE（零 WebView 依赖，内置精简 Java 21 运行时）。

## 核心特性

- **官方 Material Design 3 界面**：深色 / 浅色双主题一键切换，Violet/Indigo 色板，标准 M3 胶囊按钮、分段切换（`Debug | Release`）、过滤芯片、弹窗向导与 Snackbar 即时反馈，支持可拖拽分栏布局。
- **项目管理**：自动识别 CMake / Makefile / 单文件 C 项目，内置三种 C11 新建项目模板；支持递归文件树、新建文件/目录、重命名、删除及目录选择器。
- **多标签代码编辑器**：C / C++ / CMake / Makefile 语法高亮、行号槽点击打断点（`F9`）、调试当前执行行高亮、查找替换（`Ctrl+F`）、跳转行号、未保存状态标记与 `Ctrl+S` / `Ctrl+Shift+S` 保存。
- **C 工具链与诊断**：自动探测 `gcc` / `clang` / `cmake` / `make` / `ninja` / `gdb` / `clangd`；一键构建（`Ctrl+B` / `F7`）、构建并运行（`F5`）、清理构建；实时解析 GCC/Clang 报错并支持点击跳转。
- **`clangd` LSP 集成**：标准 JSON-RPC 2.0 stdio 客户端，支持诊断、代码补全、悬停提示与跳转到定义（未安装 `clangd` 时自动优雅降级）。
- **GDB/MI2 调试器**：断点同步、继续 / 暂停 / 单步跳过（`F10`）/ 单步进入（`F11`）/ 单步跳出（`Shift+F11`）、可点击调用栈、局部变量视图与交互式 GDB 控制台。
- **集成终端**：跨平台内置 Shell 终端，工作目录自动与项目同步，支持命令执行、中断、清屏与重启。

## 本地开发与构建

需要 JDK 21：

```bash
# 运行单元测试
./gradlew test

# 直接运行桌面应用
./gradlew run

# 生成自包含应用镜像（内置精简 JRE 21）
./gradlew createDistributable
```

## 跨平台打包与 CI/CD

推送 `v*` 标签到 GitHub 后，`.github/workflows/package.yml` 自动构建并发布 Release：

- **Linux amd64 / arm64**：`.deb` 与 `.rpm` 安装包（含 `.desktop` 与图标，内置 JRE 21）
- **Windows x86_64**：便携 `.zip` 与 NSIS `setup.exe` 安装包（内置 JRE 21）
- 自动生成 `SHA256SUMS` 校验文件
