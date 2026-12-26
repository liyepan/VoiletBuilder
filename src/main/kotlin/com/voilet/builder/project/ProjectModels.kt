package com.voilet.builder.project

import java.nio.file.Path

enum class ProjectKind(val label: String) {
    CMAKE("CMake 项目"),
    MAKEFILE("Makefile 项目"),
    SINGLE_FILE("单文件 C 项目"),
    UNKNOWN("普通目录"),
}

enum class ProjectTemplate(val label: String, val description: String) {
    SINGLE_FILE("单文件 C 项目", "轻量级单文件 C11 工程，直接用 gcc/clang 编译运行"),
    MAKEFILE("Makefile 项目", "标准 GNU Make 工程，支持 Debug/Release 与 clean"),
    CMAKE("CMake 项目", "现代 CMake 工程，自动导出 compile_commands.json 供 clangd 使用"),
}

data class FileNode(
    val path: Path,
    val name: String,
    val isDirectory: Boolean,
    val children: List<FileNode> = emptyList(),
)
