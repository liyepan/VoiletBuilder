package com.voilet.builder.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.voilet.builder.project.ProjectManager
import com.voilet.builder.project.ProjectTemplate
import java.nio.file.Path
import kotlin.io.path.name

@Composable
fun IdeDialogs(state: IdeState) {
    when (val dialog = state.activeDialog) {
        ActiveDialog.None -> Unit

        ActiveDialog.NewProject -> {
            var projectName by remember { mutableStateOf("hello_c") }
            var parentPath by remember {
                mutableStateOf(
                    (state.workspaceRoot?.parent ?: Path.of(System.getProperty("user.home"))).toString()
                )
            }
            var template by remember { mutableStateOf(ProjectTemplate.CMAKE) }

            AlertDialog(
                onDismissRequest = { state.activeDialog = ActiveDialog.None },
                title = { Text("新建 C 语言项目") },
                text = {
                    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        OutlinedTextField(
                            value = projectName,
                            onValueChange = { projectName = it },
                            label = { Text("项目名称") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            OutlinedTextField(
                                value = parentPath,
                                onValueChange = { parentPath = it },
                                label = { Text("父目录") },
                                singleLine = true,
                                modifier = Modifier.weight(1f),
                            )
                            OutlinedButton(
                                onClick = {
                                    ProjectManager.pickDirectory("选择项目父目录", runCatching { Path.of(parentPath) }.getOrNull())
                                        ?.let { parentPath = it.toString() }
                                },
                            ) {
                                Text("浏览")
                            }
                        }
                        Text("项目模板", style = MaterialTheme.typography.labelLarge)
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            ProjectTemplate.entries.forEach { tpl ->
                                FilterChip(
                                    selected = template == tpl,
                                    onClick = { template = tpl },
                                    label = { Text(tpl.label, style = MaterialTheme.typography.labelSmall) },
                                )
                            }
                        }
                        Text(
                            text = template.description,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                },
                confirmButton = {
                    Button(
                        onClick = {
                            state.createNewProject(Path.of(parentPath), projectName, template)
                        },
                        enabled = projectName.isNotBlank() && parentPath.isNotBlank(),
                    ) {
                        Text("创建")
                    }
                },
                dismissButton = {
                    TextButton(onClick = { state.activeDialog = ActiveDialog.None }) {
                        Text("取消")
                    }
                },
            )
        }

        is ActiveDialog.NewFile -> {
            var fileName by remember(dialog) { mutableStateOf("new_file.c") }
            AlertDialog(
                onDismissRequest = { state.activeDialog = ActiveDialog.None },
                title = { Text("新建文件") },
                text = {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            text = "目录: " + dialog.parentDir,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        OutlinedTextField(
                            value = fileName,
                            onValueChange = { fileName = it },
                            label = { Text("文件名") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                },
                confirmButton = {
                    Button(
                        onClick = { state.confirmCreateFile(dialog.parentDir, fileName) },
                        enabled = fileName.isNotBlank(),
                    ) {
                        Text("确定")
                    }
                },
                dismissButton = {
                    TextButton(onClick = { state.activeDialog = ActiveDialog.None }) {
                        Text("取消")
                    }
                },
            )
        }

        is ActiveDialog.NewFolder -> {
            var dirName by remember(dialog) { mutableStateOf("include") }
            AlertDialog(
                onDismissRequest = { state.activeDialog = ActiveDialog.None },
                title = { Text("新建目录") },
                text = {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            text = "父目录: " + dialog.parentDir,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        OutlinedTextField(
                            value = dirName,
                            onValueChange = { dirName = it },
                            label = { Text("目录名") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                },
                confirmButton = {
                    Button(
                        onClick = { state.confirmCreateFolder(dialog.parentDir, dirName) },
                        enabled = dirName.isNotBlank(),
                    ) {
                        Text("确定")
                    }
                },
                dismissButton = {
                    TextButton(onClick = { state.activeDialog = ActiveDialog.None }) {
                        Text("取消")
                    }
                },
            )
        }

        is ActiveDialog.Rename -> {
            var newName by remember(dialog) { mutableStateOf(dialog.target.name) }
            AlertDialog(
                onDismissRequest = { state.activeDialog = ActiveDialog.None },
                title = { Text("重命名") },
                text = {
                    OutlinedTextField(
                        value = newName,
                        onValueChange = { newName = it },
                        label = { Text("新名称") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                },
                confirmButton = {
                    Button(
                        onClick = { state.confirmRename(dialog.target, newName) },
                        enabled = newName.isNotBlank(),
                    ) {
                        Text("确定")
                    }
                },
                dismissButton = {
                    TextButton(onClick = { state.activeDialog = ActiveDialog.None }) {
                        Text("取消")
                    }
                },
            )
        }

        is ActiveDialog.ConfirmDelete -> {
            AlertDialog(
                onDismissRequest = { state.activeDialog = ActiveDialog.None },
                title = { Text("确认删除") },
                text = { Text("确定要永久删除 \"" + dialog.target.name + "\" 吗？此操作无法撤销。") },
                confirmButton = {
                    Button(
                        onClick = { state.confirmDelete(dialog.target) },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = MaterialTheme.colorScheme.error,
                            contentColor = MaterialTheme.colorScheme.onError,
                        ),
                    ) {
                        Text("删除")
                    }
                },
                dismissButton = {
                    TextButton(onClick = { state.activeDialog = ActiveDialog.None }) {
                        Text("取消")
                    }
                },
            )
        }
    }
}
