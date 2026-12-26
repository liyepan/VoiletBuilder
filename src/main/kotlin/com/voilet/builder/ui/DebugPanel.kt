package com.voilet.builder.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Send
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.automirrored.rounded.Redo
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material.icons.rounded.SubdirectoryArrowLeft
import androidx.compose.material.icons.rounded.SubdirectoryArrowRight
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.voilet.builder.theme.LocalIdeColors
import com.voilet.builder.theme.MonoFontFamily
import com.voilet.builder.toolchain.CompilerChoice
import kotlin.io.path.name

@Composable
fun DebugPanel(state: IdeState, modifier: Modifier = Modifier) {
    val ideColors = LocalIdeColors.current

    Surface(
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        modifier = modifier.fillMaxHeight(),
    ) {
        Column(modifier = Modifier.fillMaxHeight()) {
            // Right Panel Tab Selector
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(40.dp)
                    .padding(horizontal = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                RightTab.entries.forEach { tab ->
                    FilterChip(
                        selected = state.activeRightTab == tab,
                        onClick = { state.activeRightTab = tab },
                        label = { Text(tab.label, style = MaterialTheme.typography.labelMedium) },
                        modifier = Modifier.height(30.dp),
                    )
                }
            }

            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)

            when (state.activeRightTab) {
                RightTab.DEBUG -> {
                    var gdbInput by remember { mutableStateOf("") }
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .weight(1f)
                            .verticalScroll(rememberScrollState())
                            .padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        // Debugger Controls
                        Card(
                            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
                            shape = RoundedCornerShape(14.dp),
                        ) {
                            Column(
                                modifier = Modifier.padding(10.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Text(
                                    text = if (state.debugState.active) {
                                        if (state.debugState.paused) "GDB 已暂停" else "GDB 运行中"
                                    } else {
                                        "GDB 调试器 (未运行)"
                                    },
                                    style = MaterialTheme.typography.titleSmall,
                                    color = MaterialTheme.colorScheme.primary,
                                )
                                Row(
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    FilledTonalIconButton(
                                        onClick = {
                                            if (state.debugState.active) state.debugContinue()
                                            else state.buildProject(debugAfter = true)
                                        },
                                        modifier = Modifier.size(32.dp),
                                    ) {
                                        Icon(Icons.Rounded.PlayArrow, contentDescription = "启动/继续", modifier = Modifier.size(18.dp))
                                    }
                                    FilledTonalIconButton(
                                        onClick = { state.debugPause() },
                                        enabled = state.debugState.active && !state.debugState.paused,
                                        modifier = Modifier.size(32.dp),
                                    ) {
                                        Icon(Icons.Rounded.Pause, contentDescription = "暂停", modifier = Modifier.size(16.dp))
                                    }
                                    FilledTonalIconButton(
                                        onClick = { state.debugStepOver() },
                                        enabled = state.debugState.paused,
                                        modifier = Modifier.size(32.dp),
                                    ) {
                                        Icon(Icons.AutoMirrored.Rounded.Redo, contentDescription = "单步跳过 (F10)", modifier = Modifier.size(16.dp))
                                    }
                                    FilledTonalIconButton(
                                        onClick = { state.debugStepInto() },
                                        enabled = state.debugState.paused,
                                        modifier = Modifier.size(32.dp),
                                    ) {
                                        Icon(Icons.Rounded.SubdirectoryArrowRight, contentDescription = "单步进入 (F11)", modifier = Modifier.size(16.dp))
                                    }
                                    FilledTonalIconButton(
                                        onClick = { state.debugStepOut() },
                                        enabled = state.debugState.paused,
                                        modifier = Modifier.size(32.dp),
                                    ) {
                                        Icon(Icons.Rounded.SubdirectoryArrowLeft, contentDescription = "单步跳出", modifier = Modifier.size(16.dp))
                                    }
                                    FilledTonalIconButton(
                                        onClick = { state.debugStop() },
                                        enabled = state.debugState.active,
                                        modifier = Modifier.size(32.dp),
                                    ) {
                                        Icon(Icons.Rounded.Stop, contentDescription = "停止调试", modifier = Modifier.size(16.dp))
                                    }
                                }
                            }
                        }

                        // Breakpoints
                        SectionCard("断点") {
                            val bpEntries = state.breakpoints.entries.flatMap { (p, lines) ->
                                lines.sorted().map { ln -> p to ln }
                            }
                            if (bpEntries.isEmpty()) {
                                Text(
                                    text = "点击行号槽或按 F9 添加断点",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            } else {
                                bpEntries.forEach { (path, line) ->
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(8.dp))
                                            .clickable { state.openFileAtLine(path, line) }
                                            .padding(horizontal = 6.dp, vertical = 4.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Text(
                                            text = "● " + path.name + ":" + line,
                                            style = MaterialTheme.typography.bodySmall,
                                            fontFamily = MonoFontFamily,
                                            color = MaterialTheme.colorScheme.onSurface,
                                            modifier = Modifier.weight(1f),
                                        )
                                        IconButton(
                                            onClick = { state.removeBreakpoint(path, line) },
                                            modifier = Modifier.size(22.dp),
                                        ) {
                                            Icon(Icons.Rounded.Close, contentDescription = "删除断点", modifier = Modifier.size(14.dp))
                                        }
                                    }
                                }
                            }
                        }

                        // Call Stack
                        SectionCard("调用栈") {
                            if (state.debugState.frames.isEmpty()) {
                                Text(
                                    text = "暂停时显示调用栈",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            } else {
                                state.debugState.frames.forEach { frame ->
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clip(RoundedCornerShape(8.dp))
                                            .clickable {
                                                frame.fullPath?.let { p ->
                                                    if (frame.line > 0) state.openFileAtLine(p, frame.line)
                                                }
                                            }
                                            .padding(horizontal = 6.dp, vertical = 4.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Text(
                                            text = "#" + frame.level + " " + frame.function + " (" + frame.file + ":" + frame.line + ")",
                                            style = MaterialTheme.typography.bodySmall,
                                            fontFamily = MonoFontFamily,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                        }

                        // Locals
                        SectionCard("局部变量") {
                            if (state.debugState.locals.isEmpty()) {
                                Text(
                                    text = "暂停时显示局部变量",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            } else {
                                state.debugState.locals.forEach { v ->
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(vertical = 2.dp),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                    ) {
                                        Text(
                                            text = v.name,
                                            style = MaterialTheme.typography.bodySmall,
                                            fontWeight = FontWeight.SemiBold,
                                            fontFamily = MonoFontFamily,
                                            color = MaterialTheme.colorScheme.primary,
                                        )
                                        Text(
                                            text = v.value,
                                            style = MaterialTheme.typography.bodySmall,
                                            fontFamily = MonoFontFamily,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                        }

                        // GDB Console
                        SectionCard("GDB 控制台") {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(110.dp)
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(ideColors.terminalBackground)
                                    .verticalScroll(rememberScrollState())
                                    .padding(6.dp),
                            ) {
                                val lines = state.debugState.consoleLines
                                if (lines.isEmpty()) {
                                    Text(
                                        text = "GDB 输出将显示在此处",
                                        color = ideColors.terminalText.copy(alpha = 0.6f),
                                        fontFamily = MonoFontFamily,
                                        fontSize = 11.sp,
                                    )
                                } else {
                                    lines.takeLast(80).forEach { line ->
                                        Text(
                                            text = line,
                                            color = ideColors.terminalText,
                                            fontFamily = MonoFontFamily,
                                            fontSize = 11.sp,
                                            lineHeight = 15.sp,
                                        )
                                    }
                                }
                            }
                            Spacer(Modifier.height(6.dp))
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                OutlinedTextField(
                                    value = gdbInput,
                                    onValueChange = { gdbInput = it },
                                    placeholder = { Text("GDB 命令...", style = MaterialTheme.typography.bodySmall) },
                                    singleLine = true,
                                    textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = MonoFontFamily),
                                    modifier = Modifier
                                        .weight(1f)
                                        .onPreviewKeyEvent { ev ->
                                            if (ev.type == KeyEventType.KeyDown && ev.key == Key.Enter) {
                                                if (gdbInput.isNotBlank()) {
                                                    state.sendGdbCommand(gdbInput)
                                                    gdbInput = ""
                                                }
                                                true
                                            } else {
                                                false
                                            }
                                        },
                                )
                                FilledTonalButton(
                                    onClick = {
                                        if (gdbInput.isNotBlank()) {
                                            state.sendGdbCommand(gdbInput)
                                            gdbInput = ""
                                        }
                                    },
                                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 8.dp),
                                ) {
                                    Icon(Icons.AutoMirrored.Rounded.Send, contentDescription = "发送", modifier = Modifier.size(15.dp))
                                }
                            }
                        }
                    }
                }

                RightTab.CONFIG -> {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .weight(1f)
                            .verticalScroll(rememberScrollState())
                            .padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        SectionCard("编译器选择") {
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                CompilerChoice.entries.forEach { choice ->
                                    FilterChip(
                                        selected = state.buildConfig.compiler == choice,
                                        onClick = {
                                            state.buildConfig = state.buildConfig.copy(compiler = choice)
                                            state.statusMessage = "编译器已设为 " + choice.label
                                        },
                                        label = { Text(choice.label, style = MaterialTheme.typography.labelMedium) },
                                    )
                                }
                            }
                        }

                        SectionCard("附加编译参数 (CFLAGS)") {
                            OutlinedTextField(
                                value = state.buildConfig.extraFlags,
                                onValueChange = { state.buildConfig = state.buildConfig.copy(extraFlags = it) },
                                placeholder = { Text("例如 -lm -pthread -fsanitize=address", style = MaterialTheme.typography.bodySmall) },
                                singleLine = true,
                                textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = MonoFontFamily),
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }

                        SectionCard("输出可执行文件名 (可选)") {
                            OutlinedTextField(
                                value = state.buildConfig.outputName,
                                onValueChange = { state.buildConfig = state.buildConfig.copy(outputName = it) },
                                placeholder = { Text("留空则自动推断", style = MaterialTheme.typography.bodySmall) },
                                singleLine = true,
                                textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = MonoFontFamily),
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }

                        SectionCard("已探测工具链") {
                            val tc = state.toolchain
                            ToolchainRow("GCC", tc.gcc)
                            ToolchainRow("Clang", tc.clang)
                            ToolchainRow("CMake", tc.cmake)
                            ToolchainRow("Make", tc.make)
                            ToolchainRow("Ninja", tc.ninja)
                            ToolchainRow("GDB", tc.gdb)
                            ToolchainRow("clangd", tc.clangd)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SectionCard(title: String, content: @Composable () -> Unit) {
    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(10.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleSmall,
                color = MaterialTheme.colorScheme.onSurface,
            )
            content()
        }
    }
}

@Composable
private fun ToolchainRow(name: String, path: String?) {
    val ideColors = LocalIdeColors.current
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(name, style = MaterialTheme.typography.bodySmall, fontWeight = FontWeight.Medium)
        Text(
            text = if (path != null) "已就绪" else "未安装",
            style = MaterialTheme.typography.labelSmall,
            color = if (path != null) ideColors.successColor else MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
