package com.voilet.builder.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.CreateNewFolder
import androidx.compose.material.icons.rounded.FindReplace
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.SubdirectoryArrowRight
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.voilet.builder.editor.SyntaxVisualTransformation
import com.voilet.builder.theme.LocalIdeColors
import com.voilet.builder.theme.MonoFontFamily

@Composable
fun EditorPanel(state: IdeState, modifier: Modifier = Modifier) {
    val ideColors = LocalIdeColors.current

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(ideColors.editorBackground),
    ) {
        if (state.tabs.isEmpty()) {
            WelcomeView(state)
            return@Column
        }

        // M3 Tab Bar
        Surface(
            color = MaterialTheme.colorScheme.surfaceContainer,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 6.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                state.tabs.forEachIndexed { index, tab ->
                    val active = index == state.activeTabIndex
                    val bg = if (active) {
                        MaterialTheme.colorScheme.primaryContainer
                    } else {
                        MaterialTheme.colorScheme.surfaceContainerHigh
                    }
                    val fg = if (active) {
                        MaterialTheme.colorScheme.onPrimaryContainer
                    } else {
                        MaterialTheme.colorScheme.onSurfaceVariant
                    }

                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(10.dp))
                            .background(bg)
                            .clickable { state.activeTabIndex = index }
                            .padding(start = 10.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = if (tab.isDirty) tab.title + " •" else tab.title,
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                            color = fg,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(Modifier.width(4.dp))
                        IconButton(
                            onClick = { state.closeTab(index) },
                            modifier = Modifier.size(22.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Close,
                                contentDescription = "关闭标签",
                                tint = fg,
                                modifier = Modifier.size(14.dp),
                            )
                        }
                    }
                }

                Spacer(Modifier.weight(1f))

                // Quick Editor Actions: Find, LSP Complete, Hover, Go to Def
                IconButton(
                    onClick = { state.showFindBar = !state.showFindBar },
                    modifier = Modifier.size(28.dp),
                ) {
                    Icon(Icons.Rounded.Search, contentDescription = "查找替换", modifier = Modifier.size(16.dp))
                }
                IconButton(
                    onClick = { state.triggerLspCompletion() },
                    modifier = Modifier.size(28.dp),
                ) {
                    Icon(Icons.Rounded.AutoAwesome, contentDescription = "LSP 代码补全", modifier = Modifier.size(16.dp))
                }
                IconButton(
                    onClick = { state.triggerLspHover() },
                    modifier = Modifier.size(28.dp),
                ) {
                    Icon(Icons.Rounded.Info, contentDescription = "LSP 悬停提示", modifier = Modifier.size(16.dp))
                }
                IconButton(
                    onClick = { state.triggerLspDefinition() },
                    modifier = Modifier.size(28.dp),
                ) {
                    Icon(Icons.Rounded.SubdirectoryArrowRight, contentDescription = "跳转到定义", modifier = Modifier.size(16.dp))
                }
            }
        }

        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)

        // Optional Find & Replace Bar
        if (state.showFindBar) {
            Surface(
                color = MaterialTheme.colorScheme.surfaceContainerLow,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = state.findQuery,
                        onValueChange = { state.findQuery = it },
                        placeholder = { Text("查找内容...", style = MaterialTheme.typography.bodySmall) },
                        singleLine = true,
                        modifier = Modifier.width(200.dp),
                        textStyle = MaterialTheme.typography.bodySmall,
                    )
                    OutlinedTextField(
                        value = state.replaceQuery,
                        onValueChange = { state.replaceQuery = it },
                        placeholder = { Text("替换为...", style = MaterialTheme.typography.bodySmall) },
                        singleLine = true,
                        modifier = Modifier.width(200.dp),
                        textStyle = MaterialTheme.typography.bodySmall,
                    )
                    FilledTonalButton(
                        onClick = { state.findNextInActiveTab() },
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp),
                    ) {
                        Text("查找下一个", style = MaterialTheme.typography.labelMedium)
                    }
                    OutlinedButton(
                        onClick = { state.replaceAllInActiveTab() },
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp),
                    ) {
                        Icon(Icons.Rounded.FindReplace, contentDescription = null, modifier = Modifier.size(15.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("全部替换", style = MaterialTheme.typography.labelMedium)
                    }
                    Spacer(Modifier.weight(1f))
                    IconButton(onClick = { state.showFindBar = false }, modifier = Modifier.size(28.dp)) {
                        Icon(Icons.Rounded.Close, contentDescription = "关闭查找栏", modifier = Modifier.size(16.dp))
                    }
                }
            }
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        }

        // Optional LSP Hover / Completion Strip
        if (state.lspHoverText != null || state.lspCompletions.isNotEmpty()) {
            Surface(
                color = MaterialTheme.colorScheme.secondaryContainer.copy(alpha = 0.7f),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (state.lspHoverText != null) {
                        Text(
                            text = "LSP: " + state.lspHoverText!!.replace("\n", "  "),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSecondaryContainer,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                    } else {
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            state.lspCompletions.take(12).forEach { item ->
                                FilledTonalButton(
                                    onClick = {
                                        val tab = state.activeTab ?: return@FilledTonalButton
                                        state.updateActiveContent(tab.content + item.insertText)
                                        state.lspCompletions = emptyList()
                                    },
                                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                                    modifier = Modifier.height(26.dp),
                                ) {
                                    Text(item.label, style = MaterialTheme.typography.labelSmall)
                                }
                            }
                        }
                    }
                    IconButton(
                        onClick = {
                            state.lspHoverText = null
                            state.lspCompletions = emptyList()
                        },
                        modifier = Modifier.size(24.dp),
                    ) {
                        Icon(Icons.Rounded.Close, contentDescription = "关闭提示", modifier = Modifier.size(14.dp))
                    }
                }
            }
        }

        // Main Code Editor Area
        val tab = state.activeTab ?: return@Column
        val vScroll = rememberScrollState()
        val hScroll = rememberScrollState()
        val lineHeightDp = 21.dp
        val lineHeightSp = 21.sp

        var textFieldValue by remember(tab.path) {
            mutableStateOf(TextFieldValue(text = tab.content, selection = TextRange(0)))
        }

        // Sync external content updates (e.g. replaceAll)
        LaunchedEffect(tab.content) {
            if (textFieldValue.text != tab.content) {
                textFieldValue = textFieldValue.copy(text = tab.content)
            }
        }

        // Handle jump-to-line requests
        LaunchedEffect(tab.jumpNonce) {
            val targetLine = tab.jumpToLine ?: return@LaunchedEffect
            val lines = textFieldValue.text.lines()
            var offset = 0
            for (i in 0 until (targetLine - 1).coerceIn(0, lines.size)) {
                offset += lines[i].length + 1
            }
            val safeOffset = offset.coerceIn(0, textFieldValue.text.length)
            textFieldValue = textFieldValue.copy(selection = TextRange(safeOffset))
            val scrollPx = ((targetLine - 4).coerceAtLeast(0) * 21)
            vScroll.animateScrollTo(scrollPx)
        }

        val lines = remember(textFieldValue.text) {
            textFieldValue.text.split('\n')
        }
        val fileBreakpoints = state.breakpoints[tab.path].orEmpty()
        val stoppedHereLine = if (state.debugState.paused && state.debugState.stoppedFile == tab.path) {
            state.debugState.stoppedLine
        } else {
            null
        }
        val visualTransformation = remember(tab.title, ideColors.syntax) {
            SyntaxVisualTransformation(tab.title, ideColors.syntax)
        }

        Row(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(vScroll),
        ) {
            // Line Number & Breakpoint Gutter
            Column(
                modifier = Modifier
                    .width(64.dp)
                    .background(ideColors.gutterBackground)
                    .padding(vertical = 8.dp),
            ) {
                for (lineNum in 1..lines.size.coerceAtLeast(1)) {
                    val hasBp = lineNum in fileBreakpoints
                    val isDebugLine = stoppedHereLine == lineNum
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(lineHeightDp)
                            .background(
                                if (isDebugLine) ideColors.debugLineBackground else ideColors.gutterBackground,
                            )
                            .clickable { state.toggleBreakpoint(tab.path, lineNum) }
                            .padding(horizontal = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier.size(10.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (hasBp) {
                                Box(
                                    modifier = Modifier
                                        .size(8.dp)
                                        .clip(CircleShape)
                                        .background(ideColors.breakpointColor),
                                )
                            } else if (isDebugLine) {
                                Text("▶", fontSize = 9.sp, color = ideColors.warningColor)
                            }
                        }
                        Spacer(Modifier.width(4.dp))
                        Text(
                            text = lineNum.toString(),
                            style = TextStyle(
                                fontFamily = MonoFontFamily,
                                fontSize = 12.sp,
                                lineHeight = lineHeightSp,
                                color = if (lineNum == tab.cursorLine) {
                                    MaterialTheme.colorScheme.primary
                                } else {
                                    ideColors.gutterText
                                },
                                textAlign = TextAlign.End,
                            ),
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }

            // Code Text Canvas
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .horizontalScroll(hScroll)
                    .padding(horizontal = 12.dp, vertical = 8.dp),
            ) {
                BasicTextField(
                    value = textFieldValue,
                    onValueChange = { next ->
                        textFieldValue = next
                        val cursor = next.selection.start.coerceIn(0, next.text.length)
                        val before = next.text.substring(0, cursor)
                        val ln = before.count { it == '\n' } + 1
                        val col = cursor - (before.lastIndexOf('\n') + 1) + 1
                        if (next.text != tab.content) {
                            state.updateActiveContent(next.text, ln, col)
                        } else {
                            state.updateCursorPosition(ln, col)
                        }
                    },
                    textStyle = TextStyle(
                        fontFamily = MonoFontFamily,
                        fontSize = 13.5.sp,
                        lineHeight = lineHeightSp,
                        color = ideColors.syntax.plain,
                    ),
                    cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                    visualTransformation = visualTransformation,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }
}

@Composable
private fun WelcomeView(state: IdeState) {
    Box(
        modifier = Modifier
            .fillMaxSize()
            .padding(24.dp),
        contentAlignment = Alignment.Center,
    ) {
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
            shape = RoundedCornerShape(24.dp),
            modifier = Modifier.width(500.dp),
        ) {
            Column(
                modifier = Modifier.padding(28.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Text(
                    text = "VoiletBuilder",
                    style = MaterialTheme.typography.headlineSmall,
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.primary,
                )
                Text(
                    text = "基于 Kotlin + JetBrains Compose Multiplatform 与官方 Material Design 3 打造的原生 C 语言 IDE。",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Button(onClick = { state.openWorkspaceDialog() }) {
                        Icon(Icons.Rounded.FolderOpen, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(8.dp))
                        Text("打开项目目录")
                    }
                    FilledTonalButton(onClick = { state.activeDialog = ActiveDialog.NewProject }) {
                        Icon(Icons.Rounded.CreateNewFolder, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(8.dp))
                        Text("新建 C 项目")
                    }
                }
                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                Text(
                    text = "常用快捷键：Ctrl+S 保存 · Ctrl+B 构建 · F5 构建并运行 · F9 断点 · F10 单步跳过 · F11 单步进入 · Ctrl+F 查找替换",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}
