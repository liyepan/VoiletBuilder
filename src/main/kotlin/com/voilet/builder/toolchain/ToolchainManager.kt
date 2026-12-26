package com.voilet.builder.toolchain

import com.voilet.builder.project.ProjectKind
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.io.BufferedReader
import java.io.File
import java.io.InputStreamReader
import java.nio.charset.StandardCharsets
import java.nio.file.Files
import java.nio.file.Path
import kotlin.io.path.exists
import kotlin.io.path.extension
import kotlin.io.path.isDirectory
import kotlin.io.path.listDirectoryEntries
import kotlin.io.path.name
import kotlin.io.path.nameWithoutExtension

enum class BuildMode(val label: String) {
    DEBUG("Debug"),
    RELEASE("Release"),
}

enum class CompilerChoice(val label: String) {
    AUTO("自动"),
    GCC("GCC"),
    CLANG("Clang"),
}

data class BuildConfig(
    val mode: BuildMode = BuildMode.DEBUG,
    val compiler: CompilerChoice = CompilerChoice.AUTO,
    val extraFlags: String = "",
    val outputName: String = "",
)

data class ToolchainInfo(
    val gcc: String? = null,
    val clang: String? = null,
    val cc: String? = null,
    val cmake: String? = null,
    val make: String? = null,
    val ninja: String? = null,
    val gdb: String? = null,
    val clangd: String? = null,
) {
    fun preferredCompiler(choice: CompilerChoice): String? = when (choice) {
        CompilerChoice.GCC -> gcc ?: cc ?: clang
        CompilerChoice.CLANG -> clang ?: gcc ?: cc
        CompilerChoice.AUTO -> gcc ?: clang ?: cc
    }
}

enum class DiagnosticSeverity(val label: String) {
    ERROR("错误"),
    WARNING("警告"),
    NOTE("提示"),
}

data class Diagnostic(
    val file: Path?,
    val fileDisplay: String,
    val line: Int,
    val column: Int,
    val severity: DiagnosticSeverity,
    val message: String,
    val source: String = "compiler",
)

data class CommandStep(
    val command: List<String>,
    val workingDir: Path,
    val description: String,
)

data class BuildPlan(
    val steps: List<CommandStep>,
    val outputBinary: Path?,
)

object ToolchainDetector {
    private val isWindows: Boolean =
        System.getProperty("os.name").lowercase().contains("win")

    fun detect(): ToolchainInfo = ToolchainInfo(
        gcc = findExecutable("gcc"),
        clang = findExecutable("clang"),
        cc = findExecutable("cc"),
        cmake = findExecutable("cmake"),
        make = findExecutable("make") ?: findExecutable("mingw32-make"),
        ninja = findExecutable("ninja"),
        gdb = findExecutable("gdb"),
        clangd = findExecutable("clangd"),
    )

    fun findExecutable(name: String): String? {
        val pathEnv = System.getenv("PATH") ?: return null
        val candidates = if (isWindows) listOf("$name.exe", "$name.cmd", "$name.bat", name) else listOf(name)
        for (dir in pathEnv.split(File.pathSeparatorChar)) {
            if (dir.isBlank()) continue
            for (cand in candidates) {
                val file = File(dir, cand)
                if (file.isFile && file.canExecute()) {
                    return file.absolutePath
                }
            }
        }
        return null
    }
}

object DiagnosticParser {
    private val gccRegex = Regex(
        """^((?:[A-Za-z]:)?[^:\r\n]+):(\d+):(?:(\d+):)?\s*(fatal error|error|warning|note):\s*(.+)$"""
    )

    fun parseLine(line: String, projectRoot: Path? = null): Diagnostic? {
        val match = gccRegex.matchEntire(line.trim()) ?: return null
        val rawPath = match.groupValues[1].trim()
        val lineNum = match.groupValues[2].toIntOrNull() ?: return null
        val colNum = match.groupValues[3].toIntOrNull() ?: 1
        val sevText = match.groupValues[4].lowercase()
        val message = match.groupValues[5].trim()

        val severity = when {
            sevText.contains("error") -> DiagnosticSeverity.ERROR
            sevText == "warning" -> DiagnosticSeverity.WARNING
            else -> DiagnosticSeverity.NOTE
        }

        val resolvedPath = runCatching {
            val p = Path.of(rawPath)
            when {
                p.isAbsolute -> p.normalize()
                projectRoot != null -> projectRoot.resolve(p).normalize()
                else -> p.normalize()
            }
        }.getOrNull()

        return Diagnostic(
            file = resolvedPath,
            fileDisplay = rawPath,
            line = lineNum,
            column = colNum,
            severity = severity,
            message = message,
            source = "compiler",
        )
    }
}

object BuildPlanner {
    private val isWindows: Boolean =
        System.getProperty("os.name").lowercase().contains("win")

    private fun exeSuffix(): String = if (isWindows) ".exe" else ""

    fun planBuild(
        root: Path,
        kind: ProjectKind,
        config: BuildConfig,
        tools: ToolchainInfo,
        activeFile: Path? = null,
    ): BuildPlan {
        val extraArgs = config.extraFlags.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
        val compiler = tools.preferredCompiler(config.compiler)

        return when (kind) {
            ProjectKind.CMAKE -> {
                val cmake = tools.cmake ?: error("未检测到 cmake，请先安装 CMake")
                val buildDir = root.resolve("build").resolve(config.mode.label.lowercase())
                val cfgArgs = mutableListOf(
                    cmake,
                    "-S", root.toString(),
                    "-B", buildDir.toString(),
                    "-DCMAKE_BUILD_TYPE=" + config.mode.label,
                    "-DCMAKE_EXPORT_COMPILE_COMMANDS=ON",
                )
                if (tools.ninja != null) {
                    cfgArgs += listOf("-G", "Ninja")
                }
                if (compiler != null) {
                    cfgArgs += "-DCMAKE_C_COMPILER=" + compiler
                }
                if (extraArgs.isNotEmpty()) {
                    cfgArgs += "-DCMAKE_C_FLAGS=" + extraArgs.joinToString(" ")
                }

                val buildArgs = listOf(cmake, "--build", buildDir.toString(), "--parallel")
                val targetName = config.outputName.ifBlank { root.name } + exeSuffix()
                BuildPlan(
                    steps = listOf(
                        CommandStep(cfgArgs, root, "CMake 配置 (" + config.mode.label + ")"),
                        CommandStep(buildArgs, root, "CMake 编译"),
                    ),
                    outputBinary = buildDir.resolve(targetName),
                )
            }

            ProjectKind.MAKEFILE -> {
                val make = tools.make ?: error("未检测到 make，请先安装 GNU Make")
                val args = mutableListOf(make)
                if (compiler != null) {
                    args += "CC=" + compiler
                }
                val optFlag = if (config.mode == BuildMode.DEBUG) "-g -O0" else "-O2"
                val cflags = listOf("-std=c11 -Wall -Wextra", optFlag, config.extraFlags.trim())
                    .filter { it.isNotEmpty() }
                    .joinToString(" ")
                args += "CFLAGS=" + cflags
                val targetName = config.outputName.ifBlank { root.name } + exeSuffix()
                BuildPlan(
                    steps = listOf(CommandStep(args, root, "Make 编译 (" + config.mode.label + ")")),
                    outputBinary = root.resolve(targetName),
                )
            }

            ProjectKind.SINGLE_FILE, ProjectKind.UNKNOWN -> {
                val cc = compiler ?: error("未检测到 C 编译器 (gcc / clang / cc)")
                val sourceFile = when {
                    activeFile != null && activeFile.exists() && activeFile.extension.lowercase() == "c" -> activeFile
                    root.resolve("main.c").exists() -> root.resolve("main.c")
                    else -> root.listDirectoryEntries()
                        .firstOrNull { !it.isDirectory() && it.extension.lowercase() == "c" }
                        ?: error("当前目录未找到可编译的 .c 源文件")
                }
                val buildDir = root.resolve("build")
                val outName = (config.outputName.ifBlank { sourceFile.nameWithoutExtension }) + exeSuffix()
                val outBin = buildDir.resolve(outName)
                val args = mutableListOf(cc, "-std=c11", "-Wall", "-Wextra")
                if (config.mode == BuildMode.DEBUG) {
                    args += listOf("-g", "-O0")
                } else {
                    args += "-O2"
                }
                args += extraArgs
                args += listOf(sourceFile.toString(), "-o", outBin.toString())
                BuildPlan(
                    steps = listOf(CommandStep(args, root, "编译 " + sourceFile.name)),
                    outputBinary = outBin,
                )
            }
        }
    }

    fun planClean(root: Path, kind: ProjectKind, tools: ToolchainInfo): List<CommandStep> = when (kind) {
        ProjectKind.MAKEFILE -> {
            val make = tools.make
            if (make != null) listOf(CommandStep(listOf(make, "clean"), root, "Make 清理")) else emptyList()
        }
        else -> emptyList()
    }

    fun resolveExecutable(root: Path, plan: BuildPlan): Path? {
        val primary = plan.outputBinary
        if (primary != null && primary.exists() && !primary.isDirectory()) return primary
        val buildDir = root.resolve("build")
        if (buildDir.exists() && buildDir.isDirectory()) {
            Files.walk(buildDir, 3).use { stream ->
                val found = stream
                    .filter { Files.isRegularFile(it) }
                    .filter { p ->
                        val n = p.name.lowercase()
                        !n.endsWith(".o") && !n.endsWith(".obj") && !n.endsWith(".a") &&
                            !n.endsWith(".cmake") && !n.endsWith(".json") && !n.endsWith(".txt") &&
                            !n.endsWith(".ninja") && !n.contains("cmake") &&
                            (if (isWindows) n.endsWith(".exe") else Files.isExecutable(p))
                    }
                    .findFirst()
                if (found.isPresent) return found.get()
            }
        }
        return primary
    }
}

class BuildRunner(private val scope: CoroutineScope) {
    @Volatile
    private var currentProcess: Process? = null
    private var currentJob: Job? = null

    fun runSteps(
        steps: List<CommandStep>,
        projectRoot: Path,
        onLine: (String) -> Unit,
        onDiagnostic: (Diagnostic) -> Unit,
        onFinished: (Boolean) -> Unit,
    ) {
        stop()
        currentJob = scope.launch(Dispatchers.IO) {
            var allOk = true
            try {
                for (step in steps) {
                    if (!isActive) {
                        allOk = false
                        break
                    }
                    val outIdx = step.command.indexOf("-o")
                    if (outIdx >= 0 && outIdx + 1 < step.command.size) {
                        runCatching { Files.createDirectories(Path.of(step.command[outIdx + 1]).parent) }
                    }
                    onLine("▶ " + step.description + ": " + step.command.joinToString(" "))
                    val pb = ProcessBuilder(step.command)
                        .directory(step.workingDir.toFile())
                        .redirectErrorStream(true)
                    val proc = pb.start()
                    currentProcess = proc
                    BufferedReader(InputStreamReader(proc.inputStream, StandardCharsets.UTF_8)).use { reader ->
                        var line: String?
                        while (reader.readLine().also { line = it } != null) {
                            val text = line!!
                            onLine(text)
                            DiagnosticParser.parseLine(text, projectRoot)?.let(onDiagnostic)
                        }
                    }
                    val exit = proc.waitFor()
                    currentProcess = null
                    if (exit != 0) {
                        onLine("✖ 命令退出码: " + exit)
                        allOk = false
                        break
                    }
                }
            } catch (e: Exception) {
                onLine("✖ 执行失败: " + e.message)
                allOk = false
            } finally {
                currentProcess = null
                onFinished(allOk)
            }
        }
    }

    fun runBinary(
        binary: Path,
        workingDir: Path,
        onLine: (String) -> Unit,
        onFinished: (Int) -> Unit,
    ) {
        stop()
        currentJob = scope.launch(Dispatchers.IO) {
            var code = -1
            try {
                onLine("▶ 运行: " + binary)
                val pb = ProcessBuilder(binary.toString())
                    .directory(workingDir.toFile())
                    .redirectErrorStream(true)
                val proc = pb.start()
                currentProcess = proc
                BufferedReader(InputStreamReader(proc.inputStream, StandardCharsets.UTF_8)).use { reader ->
                    var line: String?
                    while (reader.readLine().also { line = it } != null) {
                        onLine(line!!)
                    }
                }
                code = proc.waitFor()
                onLine("■ 进程结束，退出码: " + code)
            } catch (e: Exception) {
                onLine("✖ 运行失败: " + e.message)
            } finally {
                currentProcess = null
                onFinished(code)
            }
        }
    }

    fun stop() {
        runCatching { currentProcess?.destroyForcibly() }
        currentProcess = null
        currentJob?.cancel()
        currentJob = null
    }
}
