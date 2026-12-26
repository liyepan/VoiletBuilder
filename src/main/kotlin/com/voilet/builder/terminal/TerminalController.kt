package com.voilet.builder.terminal

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.File
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.nio.charset.StandardCharsets
import java.nio.file.Path

class TerminalController(
    private val scope: CoroutineScope,
    private val onOutput: (String) -> Unit,
) {
    private val isWindows = System.getProperty("os.name").lowercase().contains("win")

    @Volatile
    private var process: Process? = null
    @Volatile
    private var writer: BufferedWriter? = null
    private var readerJob: Job? = null
    private var currentDir: Path = Path.of(System.getProperty("user.home"))

    val isRunning: Boolean
        get() = process?.isAlive == true

    fun start(workingDir: Path) {
        stop()
        currentDir = workingDir
        val shellCmd = if (isWindows) {
            listOf("cmd.exe")
        } else if (File("/bin/bash").canExecute()) {
            listOf("/bin/bash")
        } else {
            listOf("/bin/sh")
        }

        runCatching {
            val pb = ProcessBuilder(shellCmd)
                .directory(workingDir.toFile())
                .redirectErrorStream(true)
            val proc = pb.start()
            process = proc
            writer = BufferedWriter(OutputStreamWriter(proc.outputStream, StandardCharsets.UTF_8))
            onOutput("▶ 终端已启动 (" + shellCmd.first() + ") — 工作目录: " + workingDir)

            readerJob = scope.launch(Dispatchers.IO) {
                BufferedReader(InputStreamReader(proc.inputStream, StandardCharsets.UTF_8)).use { reader ->
                    while (isActive) {
                        val line = reader.readLine() ?: break
                        onOutput(line)
                    }
                }
                onOutput("■ 终端进程已退出")
            }
        }.onFailure { err ->
            onOutput("✖ 终端启动失败: " + err.message)
        }
    }

    fun sendCommand(command: String) {
        if (!isRunning) {
            start(currentDir)
        }
        onOutput("$ " + command)
        runCatching {
            writer?.apply {
                write(command)
                newLine()
                flush()
            }
        }.onFailure { err ->
            onOutput("✖ 发送命令失败: " + err.message)
        }
    }

    fun interrupt() {
        if (!isRunning) return
        onOutput("^C (重启终端会话以中断当前任务)")
        start(currentDir)
    }

    fun restart(workingDir: Path = currentDir) {
        start(workingDir)
    }

    fun stop() {
        readerJob?.cancel()
        readerJob = null
        runCatching { writer?.close() }
        writer = null
        runCatching { process?.destroyForcibly() }
        process = null
    }
}
