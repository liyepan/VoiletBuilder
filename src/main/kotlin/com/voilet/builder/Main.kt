package com.voilet.builder

import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.graphics.toPainter
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.type
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import com.voilet.builder.theme.VoiletTheme
import com.voilet.builder.ui.IdeState
import com.voilet.builder.ui.MainIdeScreen
import java.nio.file.Path
import javax.imageio.ImageIO
import kotlin.io.path.exists
import kotlin.io.path.isDirectory

fun main(args: Array<String>) = application {
    val scope = rememberCoroutineScope()
    val state = remember { IdeState(scope) }

    val initialPath = remember(args) {
        args.firstOrNull()?.let { runCatching { Path.of(it) }.getOrNull() }
    }

    LaunchedEffect(initialPath) {
        if (initialPath != null && initialPath.exists()) {
            if (initialPath.isDirectory()) {
                state.openWorkspace(initialPath)
            } else {
                initialPath.parent?.let { state.openWorkspace(it) }
                state.openFile(initialPath)
            }
        }
    }

    DisposableEffect(Unit) {
        onDispose { state.shutdown() }
    }

    val iconPainter = remember {
        runCatching {
            val stream = Thread.currentThread().contextClassLoader.getResourceAsStream("voiletbuilder.png")
            stream?.use { ImageIO.read(it)?.toPainter() }
        }.getOrNull()
    }

    Window(
        onCloseRequest = {
            state.shutdown()
            exitApplication()
        },
        title = "VoiletBuilder 0.2.0 — C 语言 IDE",
        icon = iconPainter,
        state = rememberWindowState(size = DpSize(1360.dp, 860.dp)),
        onPreviewKeyEvent = { ev ->
            if (ev.type != KeyEventType.KeyDown) return@Window false
            val mod = ev.isCtrlPressed || ev.isMetaPressed
            when {
                mod && ev.isShiftPressed && ev.key == Key.S -> {
                    state.saveAllFiles()
                    true
                }
                mod && ev.key == Key.S -> {
                    state.saveActiveFile()
                    true
                }
                mod && ev.key == Key.B -> {
                    state.buildProject(runAfter = false)
                    true
                }
                mod && ev.key == Key.F -> {
                    state.showFindBar = !state.showFindBar
                    true
                }
                ev.key == Key.F7 -> {
                    state.buildProject(runAfter = false)
                    true
                }
                ev.key == Key.F5 -> {
                    state.buildProject(runAfter = true)
                    true
                }
                ev.key == Key.F9 -> {
                    state.toggleBreakpointAtCursor()
                    true
                }
                ev.key == Key.F10 -> {
                    if (state.debugState.paused) state.debugStepOver()
                    true
                }
                ev.key == Key.F11 -> {
                    if (state.debugState.paused) {
                        if (ev.isShiftPressed) state.debugStepOut() else state.debugStepInto()
                    }
                    true
                }
                else -> false
            }
        },
    ) {
        VoiletTheme(darkTheme = state.darkTheme) {
            MainIdeScreen(state)
        }
    }
}
