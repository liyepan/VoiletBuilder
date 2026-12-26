package com.voilet.builder.editor

import java.nio.file.Path

data class EditorTab(
    val path: Path,
    val title: String,
    val content: String,
    val savedContent: String,
    val version: Int = 1,
    val cursorLine: Int = 1,
    val cursorColumn: Int = 1,
    val jumpToLine: Int? = null,
    val jumpNonce: Int = 0,
) {
    val isDirty: Boolean get() = content != savedContent
}
