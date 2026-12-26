package com.voilet.builder.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import java.awt.Cursor

@Composable
fun MainIdeScreen(state: IdeState) {
    var explorerWidth by remember { mutableStateOf(240f) }
    var rightPanelWidth by remember { mutableStateOf(300f) }
    var bottomPanelHeight by remember { mutableStateOf(220f) }

    Scaffold(
        topBar = { TopToolbar(state) },
        bottomBar = { StatusBar(state) },
        snackbarHost = { SnackbarHost(state.snackbarHostState) },
        containerColor = MaterialTheme.colorScheme.background,
    ) { innerPadding ->
        Row(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            if (state.showExplorer) {
                ExplorerPanel(
                    state = state,
                    modifier = Modifier.width(explorerWidth.dp),
                )
                VerticalSplitHandle { delta ->
                    explorerWidth = (explorerWidth + delta).coerceIn(170f, 420f)
                }
            }

            Column(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight(),
            ) {
                EditorPanel(
                    state = state,
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f),
                )

                if (state.showBottomPanel) {
                    HorizontalSplitHandle { delta ->
                        bottomPanelHeight = (bottomPanelHeight - delta).coerceIn(130f, 450f)
                    }
                    BottomPanels(
                        state = state,
                        modifier = Modifier.height(bottomPanelHeight.dp),
                    )
                }
            }

            if (state.showRightPanel) {
                VerticalSplitHandle { delta ->
                    rightPanelWidth = (rightPanelWidth - delta).coerceIn(220f, 460f)
                }
                DebugPanel(
                    state = state,
                    modifier = Modifier.width(rightPanelWidth.dp),
                )
            }
        }

        IdeDialogs(state)
    }
}

@Composable
private fun VerticalSplitHandle(onDrag: (Float) -> Unit) {
    Box(
        modifier = Modifier
            .width(4.dp)
            .fillMaxHeight()
            .background(MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.6f))
            .pointerHoverIcon(PointerIcon(Cursor(Cursor.E_RESIZE_CURSOR)))
            .pointerInput(Unit) {
                detectDragGestures { change, dragAmount ->
                    change.consume()
                    onDrag(dragAmount.x)
                }
            },
    )
}

@Composable
private fun HorizontalSplitHandle(onDrag: (Float) -> Unit) {
    Box(
        modifier = Modifier
            .height(4.dp)
            .fillMaxWidth()
            .background(MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.6f))
            .pointerHoverIcon(PointerIcon(Cursor(Cursor.N_RESIZE_CURSOR)))
            .pointerInput(Unit) {
                detectDragGestures { change, dragAmount ->
                    change.consume()
                    onDrag(dragAmount.y)
                }
            },
    )
}
