package com.voilet.builder.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ClearAll
import androidx.compose.material.icons.rounded.Error
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.voilet.builder.theme.LocalIdeColors
import com.voilet.builder.theme.MonoFontFamily
import com.voilet.builder.toolchain.DiagnosticSeverity

@Composable
fun BottomPanels(state: IdeState, modifier: Modifier = Modifier) {
    val ideColors = LocalIdeColors.current
    val errorCount = state.allDiagnostics.count { it.severity == DiagnosticSeverity.ERROR }
    val warnCount = state.allDiagnostics.count { it.severity == DiagnosticSeverity.WARNING }

    Surface(
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            // Bottom Tab Header
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(40.dp)
                    .padding(horizontal = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                BottomTab.entries.forEach { tab ->
                    val label = when (tab) {
                        BottomTab.PROBLEMS -> {
                            val total = errorCount + warnCount
                            if (total > 0) tab.label + " (" + total + ")" else tab.label
                        }
                        else -> tab.label
                    }
                    FilterChip(
                        selected = state.activeBottomTab == tab,
                        onClick = { state.activeBottomTab = tab },
                        label = { Text(label, style = MaterialTheme.typography.labelMedium) },
                        modifier = Modifier.height(30.dp),
                    )
                }

                Spacer(Modifier.weight(1f))

                when (state.activeBottomTab) {
                    BottomTab.BUILD -> {
                        IconButton(
                            onClick = { state.buildOutput.clear() },
                            modifier = Modifier.size(28.dp),
                        ) {
                            Icon(Icons.Rounded.ClearAll, contentDescription = "清空构建输出", modifier = Modifier.size(16.dp))
                        }
                    }

                    BottomTab.TERMINAL -> {
                        IconButton(
                            onClick = { state.interruptTerminal() },
                            modifier = Modifier.size(28.dp),
                        ) {
                            Icon(Icons.Rounded.Stop, contentDescription = "中断 (Ctrl+C)", modifier = Modifier.size(16.dp))
                        }
                        IconButton(
                            onClick = { state.clearTerminal() },
                            modifier = Modifier.size(28.dp),
                        ) {
                            Icon(Icons.Rounded.ClearAll, contentDescription = "清屏", modifier = Modifier.size(16.dp))
                        }
                        IconButton(
                            onClick = { state.restartTerminal() },
                            modifier = Modifier.size(28.dp),
                        ) {
                            Icon(Icons.Rounded.Refresh, contentDescription = "重启终端", modifier = Modifier.size(16.dp))
                        }
                    }

                    BottomTab.PROBLEMS -> Unit
                }
            }

            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)

            when (state.activeBottomTab) {
                BottomTab.BUILD -> {
                    val listState = rememberLazyListState()
                    LaunchedEffect(state.buildOutput.size) {
                        if (state.buildOutput.isNotEmpty()) {
                            listState.animateScrollToItem(state.buildOutput.lastIndex)
                        }
                    }
                    LazyColumn(
                        state = listState,
                        modifier = Modifier
                            .fillMaxSize()
                            .background(ideColors.terminalBackground)
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        if (state.buildOutput.isEmpty()) {
                            item {
                                Text(
                                    text = "点击顶部「构建」或按 Ctrl+B 编译项目，输出将实时显示在这里。",
                                    color = ideColors.terminalText.copy(alpha = 0.6f),
                                    fontFamily = MonoFontFamily,
                                    fontSize = 12.sp,
                                )
                            }
                        } else {
                            items(state.buildOutput) { line ->
                                val color = when {
                                    line.startsWith("✖") || line.contains(": error:") -> ideColors.errorColor
                                    line.contains(": warning:") -> ideColors.warningColor
                                    line.startsWith("✔") -> ideColors.successColor
                                    line.startsWith("▶") -> ideColors.infoColor
                                    else -> ideColors.terminalText
                                }
                                Text(
                                    text = line,
                                    color = color,
                                    fontFamily = MonoFontFamily,
                                    fontSize = 12.sp,
                                    lineHeight = 17.sp,
                                )
                            }
                        }
                    }
                }

                BottomTab.PROBLEMS -> {
                    if (state.allDiagnostics.isEmpty()) {
                        Row(
                            modifier = Modifier
                                .fillMaxSize()
                                .padding(14.dp),
                            verticalAlignment = Alignment.Top,
                        ) {
                            Text(
                                text = "当前没有编译错误或警告。",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    } else {
                        LazyColumn(
                            modifier = Modifier
                                .fillMaxSize()
                                .padding(6.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            items(state.allDiagnostics) { diag ->
                                val (icon, tint) = when (diag.severity) {
                                    DiagnosticSeverity.ERROR -> Icons.Rounded.Error to ideColors.errorColor
                                    DiagnosticSeverity.WARNING -> Icons.Rounded.Warning to ideColors.warningColor
                                    DiagnosticSeverity.NOTE -> Icons.Rounded.Info to ideColors.infoColor
                                }
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(MaterialTheme.colorScheme.surfaceContainer)
                                        .clickable {
                                            diag.file?.let { p -> state.openFileAtLine(p, diag.line) }
                                        }
                                        .padding(horizontal = 10.dp, vertical = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Icon(icon, contentDescription = diag.severity.label, tint = tint, modifier = Modifier.size(16.dp))
                                    Text(
                                        text = diag.message,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurface,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Text(
                                        text = diag.fileDisplay + ":" + diag.line + ":" + diag.column + " [" + diag.source + "]",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        fontFamily = MonoFontFamily,
                                    )
                                }
                            }
                        }
                    }
                }

                BottomTab.TERMINAL -> {
                    var cmdInput by remember { mutableStateOf("") }
                    val listState = rememberLazyListState()
                    LaunchedEffect(state.terminalLines.size) {
                        if (state.terminalLines.isNotEmpty()) {
                            listState.animateScrollToItem(state.terminalLines.lastIndex)
                        }
                    }
                    Column(modifier = Modifier.fillMaxSize()) {
                        LazyColumn(
                            state = listState,
                            modifier = Modifier
                                .fillMaxWidth()
                                .weight(1f)
                                .background(ideColors.terminalBackground)
                                .padding(horizontal = 10.dp, vertical = 6.dp),
                            verticalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            if (state.terminalLines.isEmpty()) {
                                item {
                                    Text(
                                        text = "在下方输入命令并回车，或点击「运行」执行。",
                                        color = ideColors.terminalText.copy(alpha = 0.6f),
                                        fontFamily = MonoFontFamily,
                                        fontSize = 12.sp,
                                    )
                                }
                            } else {
                                items(state.terminalLines) { line ->
                                    Text(
                                        text = line,
                                        color = ideColors.terminalText,
                                        fontFamily = MonoFontFamily,
                                        fontSize = 12.sp,
                                        lineHeight = 17.sp,
                                    )
                                }
                            }
                        }
                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 8.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            OutlinedTextField(
                                value = cmdInput,
                                onValueChange = { cmdInput = it },
                                placeholder = { Text("输入 Shell 命令 (例如 ls -la / gcc --version)...", style = MaterialTheme.typography.bodySmall) },
                                singleLine = true,
                                textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = MonoFontFamily),
                                modifier = Modifier
                                    .weight(1f)
                                    .onPreviewKeyEvent { ev ->
                                        if (ev.type == KeyEventType.KeyDown && ev.key == Key.Enter) {
                                            if (cmdInput.isNotBlank()) {
                                                state.sendTerminalCommand(cmdInput)
                                                cmdInput = ""
                                            }
                                            true
                                        } else {
                                            false
                                        }
                                    },
                            )
                            FilledTonalButton(
                                onClick = {
                                    if (cmdInput.isNotBlank()) {
                                        state.sendTerminalCommand(cmdInput)
                                        cmdInput = ""
                                    }
                                },
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
                            ) {
                                Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(4.dp))
                                Text("运行", style = MaterialTheme.typography.labelMedium)
                            }
                        }
                    }
                }
            }
        }
    }
}
