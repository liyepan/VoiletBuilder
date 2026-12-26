package com.voilet.builder.debugger

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.nio.charset.StandardCharsets
import java.nio.file.Path

data class StackFrame(
    val level: Int,
    val function: String,
    val file: String,
    val fullPath: Path?,
    val line: Int,
)

data class LocalVar(
    val name: String,
    val value: String,
)

data class DebugState(
    val active: Boolean = false,
    val paused: Boolean = false,
    val stoppedFile: Path? = null,
    val stoppedLine: Int? = null,
    val frames: List<StackFrame> = emptyList(),
    val locals: List<LocalVar> = emptyList(),
    val consoleLines: List<String> = emptyList(),
)

sealed interface GdbMiRecord {
    data class Result(val token: Int?, val resultClass: String, val body: String) : GdbMiRecord
    data class ExecAsync(val eventClass: String, val body: String) : GdbMiRecord
    data class ConsoleStream(val text: String) : GdbMiRecord
    data class LogStream(val text: String) : GdbMiRecord
    data class Other(val raw: String) : GdbMiRecord
}

object GdbMiParser {
    private val resultRegex = Regex("""^(\d+)?\^([a-zA-Z0-9_-]+)(?:,(.*))?$""")
    private val execRegex = Regex("""^(?:\d+)?\*([a-zA-Z0-9_-]+)(?:,(.*))?$""")

    fun parseLine(line: String): GdbMiRecord {
        val trimmed = line.trimEnd()
        if (trimmed.startsWith("~\"") && trimmed.endsWith("\"")) {
            return GdbMiRecord.ConsoleStream(unescapeMiString(trimmed.substring(2, trimmed.length - 1)))
        }
        if (trimmed.startsWith("&\"") && trimmed.endsWith("\"")) {
            return GdbMiRecord.LogStream(unescapeMiString(trimmed.substring(2, trimmed.length - 1)))
        }
        resultRegex.matchEntire(trimmed)?.let { m ->
            return GdbMiRecord.Result(
                token = m.groupValues[1].toIntOrNull(),
                resultClass = m.groupValues[2],
                body = m.groupValues[3],
            )
        }
        execRegex.matchEntire(trimmed)?.let { m ->
            return GdbMiRecord.ExecAsync(
                eventClass = m.groupValues[1],
                body = m.groupValues[2],
            )
        }
        return GdbMiRecord.Other(trimmed)
    }

    fun extractField(body: String, key: String): String? {
        val regex = Regex("\\b" + Regex.escape(key) + "=\"((?:[^\"\\\\]|\\\\.)*)\"")
        return regex.find(body)?.groupValues?.get(1)?.let(::unescapeMiString)
    }

    fun parseStackFrames(body: String): List<StackFrame> {
        val frameRegex = Regex("""frame=\{([^}]*)\}""")
        return frameRegex.findAll(body).map { m ->
            val chunk = m.groupValues[1]
            val level = extractField(chunk, "level")?.toIntOrNull() ?: 0
            val func = extractField(chunk, "func") ?: "<unknown>"
            val file = extractField(chunk, "file") ?: ""
            val fullname = extractField(chunk, "fullname")
            val line = extractField(chunk, "line")?.toIntOrNull() ?: 0
            StackFrame(
                level = level,
                function = func,
                file = file,
                fullPath = fullname?.let { runCatching { Path.of(it).normalize() }.getOrNull() },
                line = line,
            )
        }.toList()
    }

    fun parseLocals(body: String): List<LocalVar> {
        val varRegex = Regex("""\{name="((?:[^"\\]|\\.)*)",value="((?:[^"\\]|\\.)*)"\}""")
        return varRegex.findAll(body).map { m ->
            LocalVar(
                name = unescapeMiString(m.groupValues[1]),
                value = unescapeMiString(m.groupValues[2]),
            )
        }.toList()
    }

    fun unescapeMiString(raw: String): String = raw
        .replace("\\n", "\n")
        .replace("\\r", "")
        .replace("\\t", "\t")
        .replace("\\\"", "\"")
        .replace("\\\\", "\\")
}

class GdbController(
    private val scope: CoroutineScope,
    private val onStateChange: (DebugState) -> Unit,
) {
    @Volatile
    private var process: Process? = null
    @Volatile
    private var writer: BufferedWriter? = null
    private var readerJob: Job? = null
    private val writeLock = Any()

    @Volatile
    private var state = DebugState()

    private fun updateState(transform: (DebugState) -> DebugState) {
        state = transform(state)
        onStateChange(state)
    }

    fun start(
        gdbPath: String,
        binary: Path,
        workingDir: Path,
        breakpoints: Map<Path, Set<Int>>,
    ) {
        stop()
        runCatching {
            val pb = ProcessBuilder(gdbPath, "--interpreter=mi2", "--quiet", binary.toString())
                .directory(workingDir.toFile())
                .redirectErrorStream(true)
            val proc = pb.start()
            process = proc
            writer = BufferedWriter(OutputStreamWriter(proc.outputStream, StandardCharsets.UTF_8))

            updateState {
                DebugState(
                    active = true,
                    paused = false,
                    consoleLines = listOf("▶ 已启动 GDB: " + binary),
                )
            }

            readerJob = scope.launch(Dispatchers.IO) {
                BufferedReader(InputStreamReader(proc.inputStream, StandardCharsets.UTF_8)).use { reader ->
                    while (isActive) {
                        val line = reader.readLine() ?: break
                        handleLine(line)
                    }
                }
                updateState {
                    it.copy(
                        active = false,
                        paused = false,
                        stoppedFile = null,
                        stoppedLine = null,
                        consoleLines = (it.consoleLines + "■ GDB 会话已结束").takeLast(400),
                    )
                }
            }

            for ((path, lines) in breakpoints) {
                for (ln in lines.sorted()) {
                    sendMi("-break-insert \"" + path.toAbsolutePath() + ":" + ln + "\"")
                }
            }
            sendMi("-exec-run")
        }.onFailure { err ->
            updateState {
                it.copy(
                    active = false,
                    consoleLines = (it.consoleLines + ("✖ GDB 启动失败: " + err.message)).takeLast(400),
                )
            }
        }
    }

    fun continueExecution() = sendMi("-exec-continue")
    fun stepOver() = sendMi("-exec-next")
    fun stepInto() = sendMi("-exec-step")
    fun stepOut() = sendMi("-exec-finish")
    fun pause() = sendMi("-exec-interrupt")

    fun insertBreakpoint(path: Path, line: Int) {
        if (process?.isAlive == true) {
            sendMi("-break-insert \"" + path.toAbsolutePath() + ":" + line + "\"")
        }
    }

    fun sendConsoleCommand(command: String) {
        val trimmed = command.trim()
        if (trimmed.isEmpty()) return
        updateState { it.copy(consoleLines = (it.consoleLines + ("(gdb) " + trimmed)).takeLast(400)) }
        if (trimmed.startsWith("-")) {
            sendMi(trimmed)
        } else {
            val escaped = trimmed.replace("\\", "\\\\").replace("\"", "\\\"")
            sendMi("-interpreter-exec console \"" + escaped + "\"")
        }
    }

    private fun sendMi(cmd: String) {
        val w = writer ?: return
        synchronized(writeLock) {
            runCatching {
                w.write(cmd)
                w.newLine()
                w.flush()
            }
        }
    }

    private fun handleLine(line: String) {
        when (val rec = GdbMiParser.parseLine(line)) {
            is GdbMiRecord.ConsoleStream -> {
                val lines = rec.text.trimEnd('\n').split('\n').filter { it.isNotEmpty() }
                if (lines.isNotEmpty()) {
                    updateState { it.copy(consoleLines = (it.consoleLines + lines).takeLast(400)) }
                }
            }

            is GdbMiRecord.ExecAsync -> {
                when (rec.eventClass) {
                    "stopped" -> {
                        val reason = GdbMiParser.extractField(rec.body, "reason") ?: ""
                        if (reason.startsWith("exited")) {
                            updateState {
                                it.copy(
                                    active = false,
                                    paused = false,
                                    stoppedFile = null,
                                    stoppedLine = null,
                                    consoleLines = (it.consoleLines + ("■ 程序已退出 (" + reason + ")")).takeLast(400),
                                )
                            }
                        } else {
                            val fullname = GdbMiParser.extractField(rec.body, "fullname")
                            val lineNum = GdbMiParser.extractField(rec.body, "line")?.toIntOrNull()
                            val path = fullname?.let { runCatching { Path.of(it).normalize() }.getOrNull() }
                            updateState {
                                it.copy(
                                    paused = true,
                                    stoppedFile = path,
                                    stoppedLine = lineNum,
                                )
                            }
                            sendMi("101-stack-list-frames")
                            sendMi("102-stack-list-variables --simple-values")
                        }
                    }

                    "running" -> {
                        updateState { it.copy(paused = false, stoppedLine = null) }
                    }
                }
            }

            is GdbMiRecord.Result -> {
                when {
                    rec.token == 101 && rec.resultClass == "done" -> {
                        val frames = GdbMiParser.parseStackFrames(rec.body)
                        updateState { it.copy(frames = frames) }
                    }
                    rec.token == 102 && rec.resultClass == "done" -> {
                        val locals = GdbMiParser.parseLocals(rec.body)
                        updateState { it.copy(locals = locals) }
                    }
                    rec.resultClass == "error" -> {
                        val msg = GdbMiParser.extractField(rec.body, "msg") ?: rec.body
                        updateState { it.copy(consoleLines = (it.consoleLines + ("✖ " + msg)).takeLast(400)) }
                    }
                }
            }

            else -> Unit
        }
    }

    fun stop() {
        runCatching { sendMi("-gdb-exit") }
        readerJob?.cancel()
        readerJob = null
        runCatching { writer?.close() }
        writer = null
        runCatching { process?.destroyForcibly() }
        process = null
        if (state.active || state.paused) {
            updateState {
                it.copy(
                    active = false,
                    paused = false,
                    stoppedFile = null,
                    stoppedLine = null,
                )
            }
        }
    }
}
