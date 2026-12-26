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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Code
import androidx.compose.material.icons.rounded.CreateNewFolder
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.DriveFileRenameOutline
import androidx.compose.material.icons.rounded.ExpandLess
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.automirrored.rounded.NoteAdd
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.voilet.builder.project.FileNode
import kotlin.io.path.name

private data class FlatTreeRow(
    val node: FileNode,
    val depth: Int,
)

private fun flattenTree(nodes: List<FileNode>, expanded: Set<java.nio.file.Path>, depth: Int = 0): List<FlatTreeRow> {
    val result = mutableListOf<FlatTreeRow>()
    for (node in nodes) {
        result += FlatTreeRow(node, depth)
        if (node.isDirectory && node.path in expanded) {
            result += flattenTree(node.children, expanded, depth + 1)
        }
    }
    return result
}

@Composable
fun ExplorerPanel(state: IdeState, modifier: Modifier = Modifier) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        modifier = modifier.fillMaxHeight(),
    ) {
        Column(modifier = Modifier.fillMaxHeight()) {
            // Header
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(40.dp)
                    .padding(horizontal = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = state.workspaceRoot?.name ?: "资源管理器",
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                IconButton(onClick = { state.requestNewFile() }, modifier = Modifier.size(28.dp)) {
                    Icon(Icons.AutoMirrored.Rounded.NoteAdd, contentDescription = "新建文件", modifier = Modifier.size(16.dp))
                }
                IconButton(onClick = { state.requestNewFolder() }, modifier = Modifier.size(28.dp)) {
                    Icon(Icons.Rounded.CreateNewFolder, contentDescription = "新建目录", modifier = Modifier.size(16.dp))
                }
                IconButton(onClick = { state.requestRenameSelected() }, modifier = Modifier.size(28.dp)) {
                    Icon(Icons.Rounded.DriveFileRenameOutline, contentDescription = "重命名", modifier = Modifier.size(16.dp))
                }
                IconButton(onClick = { state.requestDeleteSelected() }, modifier = Modifier.size(28.dp)) {
                    Icon(Icons.Rounded.Delete, contentDescription = "删除", modifier = Modifier.size(16.dp))
                }
                IconButton(onClick = { state.refreshTree() }, modifier = Modifier.size(28.dp)) {
                    Icon(Icons.Rounded.Refresh, contentDescription = "刷新", modifier = Modifier.size(16.dp))
                }
            }

            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)

            if (state.workspaceRoot == null) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text(
                        text = "尚未打开项目目录",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    FilledTonalButton(
                        onClick = { state.openWorkspaceDialog() },
                        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(Icons.Rounded.FolderOpen, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(8.dp))
                        Text("打开项目目录")
                    }
                    FilledTonalButton(
                        onClick = { state.activeDialog = ActiveDialog.NewProject },
                        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(Icons.Rounded.CreateNewFolder, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(8.dp))
                        Text("新建 C 项目")
                    }
                }
            } else {
                val flatRows = flattenTree(state.fileTree, state.expandedDirs.toSet())
                LazyColumn(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f)
                        .padding(vertical = 4.dp),
                ) {
                    items(flatRows, key = { it.node.path.toString() }) { row ->
                        val node = row.node
                        val isSelected = state.selectedTreePath == node.path
                        val isExpanded = node.path in state.expandedDirs
                        val bgColor = if (isSelected) {
                            MaterialTheme.colorScheme.secondaryContainer
                        } else {
                            MaterialTheme.colorScheme.surfaceContainerLow
                        }
                        val fgColor = if (isSelected) {
                            MaterialTheme.colorScheme.onSecondaryContainer
                        } else {
                            MaterialTheme.colorScheme.onSurface
                        }

                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 6.dp, vertical = 1.dp)
                                .clip(RoundedCornerShape(8.dp))
                                .background(bgColor)
                                .clickable {
                                    state.selectedTreePath = node.path
                                    if (node.isDirectory) {
                                        state.toggleDirExpanded(node.path)
                                    } else {
                                        state.openFile(node.path)
                                    }
                                }
                                .padding(
                                    start = (8 + row.depth * 14).dp,
                                    end = 8.dp,
                                    top = 5.dp,
                                    bottom = 5.dp,
                                ),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            if (node.isDirectory) {
                                Icon(
                                    imageVector = if (isExpanded) Icons.Rounded.ExpandLess else Icons.Rounded.ExpandMore,
                                    contentDescription = null,
                                    tint = fgColor.copy(alpha = 0.7f),
                                    modifier = Modifier.size(16.dp),
                                )
                                Spacer(Modifier.width(2.dp))
                                Icon(
                                    imageVector = if (isExpanded) Icons.Rounded.FolderOpen else Icons.Rounded.Folder,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.primary,
                                    modifier = Modifier.size(16.dp),
                                )
                            } else {
                                Spacer(Modifier.width(18.dp))
                                val lower = node.name.lowercase()
                                val isCode = lower.endsWith(".c") || lower.endsWith(".h") ||
                                    lower.endsWith(".cpp") || lower.endsWith(".hpp") ||
                                    lower == "cmakelists.txt" || lower == "makefile"
                                Icon(
                                    imageVector = if (isCode) Icons.Rounded.Code else Icons.Rounded.Description,
                                    contentDescription = null,
                                    tint = if (isCode) MaterialTheme.colorScheme.tertiary else fgColor.copy(alpha = 0.75f),
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                            Spacer(Modifier.width(6.dp))
                            Text(
                                text = node.name,
                                style = MaterialTheme.typography.bodySmall,
                                color = fgColor,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
    }
}
