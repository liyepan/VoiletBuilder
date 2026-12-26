package com.voilet.builder.ui

import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.voilet.builder.debugger.DebugState
import com.voilet.builder.debugger.GdbController
import com.voilet.builder.editor.EditorTab
import com.voilet.builder.lsp.ClangdClient
import com.voilet.builder.lsp.LspCompletionItem
import com.voilet.builder.project.FileNode
import com.voilet.builder.project.ProjectKind
import com.voilet.builder.project.ProjectManager
import com.voilet.builder.project.ProjectTemplate
import com.voilet.builder.terminal.TerminalController
import com.voilet.builder.toolchain.BuildConfig
import com.voilet.builder.toolchain.BuildMode
import com.voilet.builder.toolchain.BuildPlanner
import com.voilet.builder.toolchain.BuildRunner
import com.voilet.builder.toolchain.Diagnostic
import com.voilet.builder.toolchain.ToolchainDetector
import com.voilet.builder.toolchain.ToolchainInfo
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.nio.charset.StandardCharsets
import java.nio.file.Files
import java.nio.file.Path
import kotlin.io.path.exists
import kotlin.io.path.isDirectory
import kotlin.io.path.name
import kotlin.io.path.readText
import kotlin.io.path.writeText

enum class BottomTab(val label: String) {
    BUILD("构建输出"),
    PROBLEMS("问题"),
    TERMINAL("终端"),
}

enum class RightTab(val label: String) {
    DEBUG("调试"),
    CONFIG("构建配置"),
}

sealed interface ActiveDialog {
    data object None : ActiveDialog
    data object NewProject : ActiveDialog
    data class NewFile(val parentDir: Path) : ActiveDialog
    data class NewFolder(val parentDir: Path) : ActiveDialog
    data class Rename(val target: Path) : ActiveDialog
    data class ConfirmDelete(val target: Path) : ActiveDialog
}

class IdeState(private val scope: CoroutineScope) {
    val snackbarHostState = SnackbarHostState()

    var darkTheme by mutableStateOf(true)
    var statusMessage by mutableStateOf("就绪 — VoiletBuilder 0.2.0 (Compose Multiplatform + Material 3)")
    var lspStatus by mutableStateOf("LSP 未启动")

    var workspaceRoot by mutableStateOf<Path?>(null)
    var projectKind by mutableStateOf(ProjectKind.UNKNOWN)
    var fileTree by mutableStateOf<List<FileNode>>(emptyList())
    var selectedTreePath by mutableStateOf<Path?>(null)
    val expandedDirs = mutableStateListOf<Path>()

    val tabs = mutableStateListOf<EditorTab>()
    var activeTabIndex by mutableStateOf(-1)
    var showFindBar by mutableStateOf(false)
    var findQuery by mutableStateOf("")
    var replaceQuery by mutableStateOf("")

    var toolchain by mutableStateOf<ToolchainInfo>(ToolchainDetector.detect())
    var buildConfig by mutableStateOf(BuildConfig())
    var isBuilding by mutableStateOf(false)
    var isRunningBinary by mutableStateOf(false)

    val buildOutput = mutableStateListOf<String>()
    val compilerDiagnostics = mutableStateListOf<Diagnostic>()
    val lspDiagnosticsByFile = mutableMapOf<Path, List<Diagnostic>>()
    var allDiagnostics by mutableStateOf<List<Diagnostic>>(emptyList())

    var lspCompletions by mutableStateOf<List<LspCompletionItem>>(emptyList())
    var lspHoverText by mutableStateOf<String?>(null)

    var breakpoints by mutableStateOf<Map<Path, Set<Int>>>(emptyMap())
    var debugState by mutableStateOf(DebugState())

    val terminalLines = mutableStateListOf<String>()
    var activeBottomTab by mutableStateOf(BottomTab.BUILD)
    var activeRightTab by mutableStateOf(RightTab.DEBUG)
    var showExplorer by mutableStateOf(true)
    var showRightPanel by mutableStateOf(true)
    var showBottomPanel by mutableStateOf(true)

    var activeDialog by mutableStateOf<ActiveDialog>(ActiveDialog.None)

    private var jumpNonceCounter = 0

    private val buildRunner = BuildRunner(scope)
    private val gdbController = GdbController(scope) { nextState ->
        scope.launch(Dispatchers.Main) {
            debugState = nextState
            if (nextState.paused && nextState.stoppedFile != null && nextState.stoppedLine != null) {
                openFileAtLine(nextState.stoppedFile, nextState.stoppedLine)
            }
        }
    }
    private val clangdClient = ClangdClient(
        scope = scope,
        onDiagnostics = { path, diags ->
            scope.launch(Dispatchers.Main) {
                lspDiagnosticsByFile[path] = diags
                rebuildDiagnostics()
            }
        },
        onStatus = { msg ->
            scope.launch(Dispatchers.Main) {
                lspStatus = msg
            }
        },
    )
    private val terminalController = TerminalController(scope) { line ->
        scope.launch(Dispatchers.Main) {
            terminalLines.add(line)
            if (terminalLines.size > 600) {
                terminalLines.removeRange(0, terminalLines.size - 600)
            }
        }
    }

    val activeTab: EditorTab?
        get() = tabs.getOrNull(activeTabIndex)

    val dirtyCount: Int
        get() = tabs.count { it.isDirty }

    fun notify(message: String) {
        statusMessage = message
        scope.launch {
            snackbarHostState.currentSnackbarData?.dismiss()
            snackbarHostState.showSnackbar(message)
        }
    }

    fun toggleTheme() {
        darkTheme = !darkTheme
        statusMessage = if (darkTheme) "已切换至深色 Material 3 主题" else "已切换至浅色 Material 3 主题"
    }

    fun openWorkspaceDialog() {
        scope.launch(Dispatchers.IO) {
            val chosen = ProjectManager.pickDirectory("打开 C 项目目录", workspaceRoot)
            if (chosen != null) {
                withContext(Dispatchers.Main) {
                    openWorkspace(chosen)
                }
            }
        }
    }

    fun openWorkspace(dir: Path) {
        if (!dir.exists() || !dir.isDirectory()) {
            notify("目录不存在: " + dir)
            return
        }
        workspaceRoot = dir.toAbsolutePath().normalize()
        selectedTreePath = workspaceRoot
        expandedDirs.clear()
        refreshTree()
        clangdClient.start(toolchain.clangd, workspaceRoot!!)
        terminalController.start(workspaceRoot!!)

        // Auto-open entry file if no tabs open
        val candidates = listOf(
            workspaceRoot!!.resolve("src/main.c"),
            workspaceRoot!!.resolve("main.c"),
            workspaceRoot!!.resolve("CMakeLists.txt"),
            workspaceRoot!!.resolve("Makefile"),
        )
        candidates.firstOrNull { it.exists() && !it.isDirectory() }?.let { openFile(it) }
        notify("已打开项目: " + workspaceRoot!!.name + " (" + projectKind.label + ")")
    }

    fun refreshTree() {
        val root = workspaceRoot ?: return
        projectKind = ProjectManager.detectProjectKind(root)
        fileTree = ProjectManager.scanFileTree(root)
    }

    fun toggleDirExpanded(dir: Path) {
        if (dir in expandedDirs) expandedDirs.remove(dir) else expandedDirs.add(dir)
    }

    fun createNewProject(parentDir: Path, name: String, template: ProjectTemplate) {
        scope.launch(Dispatchers.IO) {
            runCatching {
                ProjectManager.createProjectFromTemplate(parentDir, name, template)
            }.onSuccess { created ->
                withContext(Dispatchers.Main) {
                    activeDialog = ActiveDialog.None
                    openWorkspace(created)
                    notify("已创建 " + template.label + ": " + created.name)
                }
            }.onFailure { err ->
                withContext(Dispatchers.Main) {
                    notify("创建项目失败: " + err.message)
                }
            }
        }
    }

    fun openFile(path: Path) {
        val normalized = path.toAbsolutePath().normalize()
        val existingIdx = tabs.indexOfFirst { it.path == normalized }
        if (existingIdx >= 0) {
            activeTabIndex = existingIdx
            return
        }
        runCatching {
            val content = normalized.readText(StandardCharsets.UTF_8)
            val tab = EditorTab(
                path = normalized,
                title = normalized.name,
                content = content,
                savedContent = content,
            )
            tabs.add(tab)
            activeTabIndex = tabs.lastIndex
            clangdClient.didOpen(normalized, content, tab.version)
            statusMessage = "已打开 " + normalized.name
        }.onFailure { err ->
            notify("无法打开文件: " + err.message)
        }
    }

    fun openFileAtLine(path: Path, line: Int) {
        openFile(path)
        val idx = tabs.indexOfFirst { it.path == path.toAbsolutePath().normalize() }
        if (idx >= 0) {
            val tab = tabs[idx]
            jumpNonceCounter++
            tabs[idx] = tab.copy(
                cursorLine = line.coerceAtLeast(1),
                jumpToLine = line.coerceAtLeast(1),
                jumpNonce = jumpNonceCounter,
            )
            activeTabIndex = idx
        }
    }

    fun closeTab(index: Int) {
        if (index !in tabs.indices) return
        tabs.removeAt(index)
        activeTabIndex = when {
            tabs.isEmpty() -> -1
            activeTabIndex >= tabs.size -> tabs.lastIndex
            index < activeTabIndex -> activeTabIndex - 1
            else -> activeTabIndex
        }
    }

    fun updateActiveContent(newContent: String, cursorLine: Int? = null, cursorCol: Int? = null) {
        val idx = activeTabIndex
        if (idx !in tabs.indices) return
        val tab = tabs[idx]
        val nextVersion = tab.version + 1
        tabs[idx] = tab.copy(
            content = newContent,
            version = nextVersion,
            cursorLine = cursorLine ?: tab.cursorLine,
            cursorColumn = cursorCol ?: tab.cursorColumn,
        )
        clangdClient.didChange(tab.path, newContent, nextVersion)
    }

    fun updateCursorPosition(line: Int, col: Int) {
        val idx = activeTabIndex
        if (idx !in tabs.indices) return
        val tab = tabs[idx]
        if (tab.cursorLine != line || tab.cursorColumn != col) {
            tabs[idx] = tab.copy(cursorLine = line, cursorColumn = col)
        }
    }

    fun saveActiveFile(): Boolean {
        val idx = activeTabIndex
        if (idx !in tabs.indices) {
            notify("当前没有可保存的文件")
            return false
        }
        return saveTab(idx)
    }

    fun saveAllFiles(): Boolean {
        if (tabs.isEmpty()) return true
        var ok = true
        for (i in tabs.indices) {
            if (tabs[i].isDirty && !saveTab(i)) ok = false
        }
        if (ok) notify("已保存全部修改")
        return ok
    }

    private fun saveTab(index: Int): Boolean {
        val tab = tabs.getOrNull(index) ?: return false
        return runCatching {
            tab.path.writeText(tab.content, StandardCharsets.UTF_8)
            tabs[index] = tab.copy(savedContent = tab.content)
            clangdClient.didSave(tab.path, tab.content)
            statusMessage = "已保存 " + tab.title
            true
        }.getOrElse { err ->
            notify("保存失败: " + err.message)
            false
        }
    }

    fun toggleBreakpoint(path: Path, line: Int) {
        val normalized = path.toAbsolutePath().normalize()
        val current = breakpoints[normalized].orEmpty().toMutableSet()
        val added = if (line in current) {
            current.remove(line)
            false
        } else {
            current.add(line)
            true
        }
        val next = breakpoints.toMutableMap()
        if (current.isEmpty()) next.remove(normalized) else next[normalized] = current
        breakpoints = next
        if (added && debugState.active) {
            gdbController.insertBreakpoint(normalized, line)
        }
        statusMessage = if (added) {
            "已在 " + normalized.name + ":" + line + " 添加断点"
        } else {
            "已移除 " + normalized.name + ":" + line + " 断点"
        }
    }

    fun removeBreakpoint(path: Path, line: Int) {
        val normalized = path.toAbsolutePath().normalize()
        val current = breakpoints[normalized].orEmpty().toMutableSet()
        current.remove(line)
        val next = breakpoints.toMutableMap()
        if (current.isEmpty()) next.remove(normalized) else next[normalized] = current
        breakpoints = next
    }

    fun toggleBreakpointAtCursor() {
        val tab = activeTab ?: run {
            notify("请先打开一个源文件")
            return
        }
        toggleBreakpoint(tab.path, tab.cursorLine)
    }

    fun setBuildMode(mode: BuildMode) {
        buildConfig = buildConfig.copy(mode = mode)
        statusMessage = "构建模式已切换为 " + mode.label
    }

    fun buildProject(runAfter: Boolean = false, debugAfter: Boolean = false) {
        val root = workspaceRoot ?: run {
            notify("请先打开或新建一个 C 项目")
            return
        }
        saveAllFiles()
        showBottomPanel = true
        activeBottomTab = BottomTab.BUILD
        buildOutput.clear()
        compilerDiagnostics.clear()
        rebuildDiagnostics()

        val plan = runCatching {
            BuildPlanner.planBuild(root, projectKind, buildConfig, toolchain, activeTab?.path)
        }.getOrElse { err ->
            buildOutput.add("✖ " + err.message)
            notify(err.message ?: "无法规划构建命令")
            return
        }

        isBuilding = true
        statusMessage = "正在构建 (" + buildConfig.mode.label + ")..."
        buildRunner.runSteps(
            steps = plan.steps,
            projectRoot = root,
            onLine = { line ->
                scope.launch(Dispatchers.Main) {
                    buildOutput.add(line)
                    if (buildOutput.size > 1500) buildOutput.removeRange(0, buildOutput.size - 1500)
                }
            },
            onDiagnostic = { diag ->
                scope.launch(Dispatchers.Main) {
                    compilerDiagnostics.add(diag)
                    rebuildDiagnostics()
                }
            },
            onFinished = { ok ->
                scope.launch(Dispatchers.Main) {
                    isBuilding = false
                    if (!ok) {
                        statusMessage = "构建失败，请查看构建输出或问题面板"
                        if (compilerDiagnostics.isNotEmpty()) {
                            activeBottomTab = BottomTab.PROBLEMS
                        }
                        return@launch
                    }
                    buildOutput.add("✔ 构建成功")
                    statusMessage = "构建成功"
                    val binary = BuildPlanner.resolveExecutable(root, plan)
                    if (debugAfter) {
                        startDebugging(binary)
                    } else if (runAfter) {
                        runBinary(binary)
                    }
                }
            },
        )
    }

    fun cleanProject() {
        val root = workspaceRoot ?: run {
            notify("请先打开一个项目")
            return
        }
        showBottomPanel = true
        activeBottomTab = BottomTab.BUILD
        val steps = BuildPlanner.planClean(root, projectKind, toolchain)
        if (steps.isNotEmpty()) {
            buildRunner.runSteps(
                steps = steps,
                projectRoot = root,
                onLine = { line -> scope.launch(Dispatchers.Main) { buildOutput.add(line) } },
                onDiagnostic = {},
                onFinished = { ok ->
                    scope.launch(Dispatchers.Main) {
                        notify(if (ok) "清理完成" else "清理失败")
                        refreshTree()
                    }
                },
            )
        } else {
            val buildDir = root.resolve("build")
            if (buildDir.exists()) {
                buildDir.toFile().deleteRecursively()
                buildOutput.add("✔ 已清理构建目录: " + buildDir)
                notify("已清理 build 目录")
                refreshTree()
            } else {
                notify("当前没有需要清理的构建产物")
            }
        }
    }

    private fun runBinary(binary: Path?) {
        val root = workspaceRoot ?: return
        if (binary == null || !binary.exists()) {
            notify("未找到可执行文件，请检查构建输出")
            return
        }
        isRunningBinary = true
        statusMessage = "正在运行 " + binary.name
        buildRunner.runBinary(
            binary = binary,
            workingDir = root,
            onLine = { line -> scope.launch(Dispatchers.Main) { buildOutput.add(line) } },
            onFinished = { code ->
                scope.launch(Dispatchers.Main) {
                    isRunningBinary = false
                    statusMessage = "运行结束 (退出码 " + code + ")"
                }
            },
        )
    }

    private fun startDebugging(binary: Path?) {
        val root = workspaceRoot ?: return
        val gdb = toolchain.gdb
        if (gdb == null) {
            notify("未检测到 gdb，请先安装 GDB 调试器")
            return
        }
        if (binary == null || !binary.exists()) {
            notify("未找到可调试的可执行文件")
            return
        }
        showRightPanel = true
        activeRightTab = RightTab.DEBUG
        gdbController.start(gdb, binary, root, breakpoints)
        statusMessage = "GDB 调试中: " + binary.name
    }

    fun stopAll() {
        buildRunner.stop()
        gdbController.stop()
        isBuilding = false
        isRunningBinary = false
        statusMessage = "已停止构建与调试任务"
    }

    fun debugContinue() = gdbController.continueExecution()
    fun debugPause() = gdbController.pause()
    fun debugStepOver() = gdbController.stepOver()
    fun debugStepInto() = gdbController.stepInto()
    fun debugStepOut() = gdbController.stepOut()
    fun debugStop() = gdbController.stop()
    fun sendGdbCommand(cmd: String) = gdbController.sendConsoleCommand(cmd)

    fun sendTerminalCommand(cmd: String) {
        terminalController.sendCommand(cmd)
    }

    fun interruptTerminal() {
        terminalController.interrupt()
    }

    fun clearTerminal() {
        terminalLines.clear()
    }

    fun restartTerminal() {
        terminalController.restart(workspaceRoot ?: Path.of(System.getProperty("user.home")))
    }

    fun triggerLspCompletion() {
        val tab = activeTab ?: return
        if (!clangdClient.isRunning) {
            notify("clangd 未运行，无法提供 LSP 补全")
            return
        }
        scope.launch {
            val items = clangdClient.requestCompletion(tab.path, tab.cursorLine - 1, tab.cursorColumn - 1)
            lspCompletions = items
            if (items.isEmpty()) notify("当前位置没有可用的补全项")
        }
    }

    fun triggerLspHover() {
        val tab = activeTab ?: return
        if (!clangdClient.isRunning) {
            notify("clangd 未运行，无法获取悬停提示")
            return
        }
        scope.launch {
            val info = clangdClient.requestHover(tab.path, tab.cursorLine - 1, tab.cursorColumn - 1)
            lspHoverText = info
            if (info.isNullOrBlank()) notify("当前位置没有悬停符号信息")
        }
    }

    fun triggerLspDefinition() {
        val tab = activeTab ?: return
        if (!clangdClient.isRunning) {
            notify("clangd 未运行，无法跳转到定义")
            return
        }
        scope.launch {
            val loc = clangdClient.requestDefinition(tab.path, tab.cursorLine - 1, tab.cursorColumn - 1)
            if (loc != null) {
                openFileAtLine(loc.path, loc.line)
                notify("已跳转到 " + loc.path.name + ":" + loc.line)
            } else {
                notify("未找到符号定义")
            }
        }
    }

    fun requestNewFile() {
        val root = workspaceRoot ?: run {
            notify("请先打开一个项目目录")
            return
        }
        val targetDir = selectedTreePath?.let { if (it.isDirectory()) it else it.parent } ?: root
        activeDialog = ActiveDialog.NewFile(targetDir)
    }

    fun requestNewFolder() {
        val root = workspaceRoot ?: run {
            notify("请先打开一个项目目录")
            return
        }
        val targetDir = selectedTreePath?.let { if (it.isDirectory()) it else it.parent } ?: root
        activeDialog = ActiveDialog.NewFolder(targetDir)
    }

    fun requestRenameSelected() {
        val target = selectedTreePath
        if (target == null || target == workspaceRoot) {
            notify("请先在文件树中选择要重命名的文件或目录")
            return
        }
        activeDialog = ActiveDialog.Rename(target)
    }

    fun requestDeleteSelected() {
        val target = selectedTreePath
        if (target == null || target == workspaceRoot) {
            notify("请先在文件树中选择要删除的文件或目录")
            return
        }
        activeDialog = ActiveDialog.ConfirmDelete(target)
    }

    fun confirmCreateFile(parentDir: Path, name: String) {
        runCatching {
            val created = ProjectManager.createFile(parentDir, name)
            activeDialog = ActiveDialog.None
            refreshTree()
            openFile(created)
            notify("已创建文件: " + created.name)
        }.onFailure { notify("创建文件失败: " + it.message) }
    }

    fun confirmCreateFolder(parentDir: Path, name: String) {
        runCatching {
            val created = ProjectManager.createDirectory(parentDir, name)
            activeDialog = ActiveDialog.None
            refreshTree()
            notify("已创建目录: " + created.name)
        }.onFailure { notify("创建目录失败: " + it.message) }
    }

    fun confirmRename(target: Path, newName: String) {
        runCatching {
            val renamed = ProjectManager.renameEntry(target, newName)
            val idx = tabs.indexOfFirst { it.path == target }
            if (idx >= 0) {
                tabs[idx] = tabs[idx].copy(path = renamed, title = renamed.name)
            }
            selectedTreePath = renamed
            activeDialog = ActiveDialog.None
            refreshTree()
            notify("已重命名为: " + renamed.name)
        }.onFailure { notify("重命名失败: " + it.message) }
    }

    fun confirmDelete(target: Path) {
        runCatching {
            val idx = tabs.indexOfFirst { it.path == target }
            if (idx >= 0) closeTab(idx)
            ProjectManager.deleteEntry(target)
            selectedTreePath = workspaceRoot
            activeDialog = ActiveDialog.None
            refreshTree()
            notify("已删除: " + target.name)
        }.onFailure { notify("删除失败: " + it.message) }
    }

    fun findNextInActiveTab(): Boolean {
        val tab = activeTab ?: return false
        if (findQuery.isEmpty()) return false
        val lines = tab.content.lines()
        val startLine = (tab.cursorLine).coerceIn(1, lines.size.coerceAtLeast(1))
        for (offset in 0 until lines.size) {
            val idx = (startLine - 1 + offset) % lines.size
            if (lines[idx].contains(findQuery, ignoreCase = true)) {
                openFileAtLine(tab.path, idx + 1)
                return true
            }
        }
        notify("未找到匹配项: " + findQuery)
        return false
    }

    fun replaceAllInActiveTab() {
        val tab = activeTab ?: return
        if (findQuery.isEmpty()) return
        val updated = tab.content.replace(findQuery, replaceQuery)
        if (updated != tab.content) {
            updateActiveContent(updated)
            notify("已完成全部替换")
        } else {
            notify("未找到可替换的内容")
        }
    }

    private fun rebuildDiagnostics() {
        val lspAll = lspDiagnosticsByFile.values.flatten()
        allDiagnostics = compilerDiagnostics.toList() + lspAll
    }

    fun shutdown() {
        buildRunner.stop()
        gdbController.stop()
        clangdClient.stop()
        terminalController.stop()
    }
}
