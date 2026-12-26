package com.voilet.builder.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.BugReport
import androidx.compose.material.icons.rounded.Build
import androidx.compose.material.icons.rounded.CleaningServices
import androidx.compose.material.icons.rounded.DarkMode
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.LightMode
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Save
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material.icons.automirrored.rounded.ViewSidebar
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.voilet.builder.toolchain.BuildMode

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TopToolbar(state: IdeState) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainer,
        tonalElevation = 2.dp,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(54.dp)
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            // App Badge & Title
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(MaterialTheme.colorScheme.primaryContainer),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "VB",
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                    )
                }
                Text(
                    text = "VoiletBuilder",
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.onSurface,
                )
            }

            Spacer(Modifier.width(4.dp))

            // Project & File Actions
            FilledTonalButton(
                onClick = { state.openWorkspaceDialog() },
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                modifier = Modifier.height(34.dp),
            ) {
                Icon(Icons.Rounded.FolderOpen, contentDescription = "打开目录", modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text("打开目录", style = MaterialTheme.typography.labelMedium)
            }

            FilledTonalButton(
                onClick = { state.activeDialog = ActiveDialog.NewProject },
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                modifier = Modifier.height(34.dp),
            ) {
                Icon(Icons.Rounded.Add, contentDescription = "新建项目", modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text("新建项目", style = MaterialTheme.typography.labelMedium)
            }

            val dirty = state.dirtyCount
            FilledTonalButton(
                onClick = { state.saveAllFiles() },
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                modifier = Modifier.height(34.dp),
            ) {
                Icon(Icons.Rounded.Save, contentDescription = "保存", modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text(
                    text = if (dirty > 0) "保存 ($dirty)" else "保存",
                    style = MaterialTheme.typography.labelMedium,
                )
            }

            Spacer(Modifier.weight(1f))

            // M3 Segmented Button for Debug | Release
            SingleChoiceSegmentedButtonRow(modifier = Modifier.height(34.dp)) {
                BuildMode.entries.forEachIndexed { index, mode ->
                    SegmentedButton(
                        selected = state.buildConfig.mode == mode,
                        onClick = { state.setBuildMode(mode) },
                        shape = SegmentedButtonDefaults.itemShape(index = index, count = BuildMode.entries.size),
                        icon = {},
                        label = { Text(mode.label, style = MaterialTheme.typography.labelMedium) },
                    )
                }
            }

            // Build / Run / Debug / Clean / Stop
            FilledTonalButton(
                onClick = { state.buildProject(runAfter = false) },
                enabled = !state.isBuilding,
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                modifier = Modifier.height(34.dp),
            ) {
                Icon(Icons.Rounded.Build, contentDescription = "构建", modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text(if (state.isBuilding) "构建中..." else "构建", style = MaterialTheme.typography.labelMedium)
            }

            Button(
                onClick = { state.buildProject(runAfter = true) },
                enabled = !state.isBuilding,
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
                modifier = Modifier.height(34.dp),
            ) {
                Icon(Icons.Rounded.PlayArrow, contentDescription = "运行", modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(4.dp))
                Text("运行", style = MaterialTheme.typography.labelMedium)
            }

            FilledTonalButton(
                onClick = { state.buildProject(debugAfter = true) },
                enabled = !state.isBuilding,
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                modifier = Modifier.height(34.dp),
            ) {
                Icon(Icons.Rounded.BugReport, contentDescription = "调试", modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text("调试", style = MaterialTheme.typography.labelMedium)
            }

            if (state.isBuilding || state.isRunningBinary || state.debugState.active) {
                Button(
                    onClick = { state.stopAll() },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MaterialTheme.colorScheme.errorContainer,
                        contentColor = MaterialTheme.colorScheme.onErrorContainer,
                    ),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                    modifier = Modifier.height(34.dp),
                ) {
                    Icon(Icons.Rounded.Stop, contentDescription = "停止", modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("停止", style = MaterialTheme.typography.labelMedium)
                }
            }

            IconButton(
                onClick = { state.cleanProject() },
                modifier = Modifier.size(34.dp),
            ) {
                Icon(Icons.Rounded.CleaningServices, contentDescription = "清理构建", modifier = Modifier.size(18.dp))
            }

            IconButton(
                onClick = { state.showExplorer = !state.showExplorer },
                modifier = Modifier.size(34.dp),
            ) {
                Icon(Icons.AutoMirrored.Rounded.ViewSidebar, contentDescription = "切换文件树", modifier = Modifier.size(18.dp))
            }

            FilledTonalIconButton(
                onClick = { state.toggleTheme() },
                modifier = Modifier.size(34.dp),
            ) {
                Icon(
                    imageVector = if (state.darkTheme) Icons.Rounded.LightMode else Icons.Rounded.DarkMode,
                    contentDescription = "切换深浅色主题",
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}
