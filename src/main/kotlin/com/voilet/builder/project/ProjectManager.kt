package com.voilet.builder.project

import java.io.File
import java.nio.charset.StandardCharsets
import java.nio.file.Files
import java.nio.file.Path
import javax.swing.JFileChooser
import javax.swing.SwingUtilities
import kotlin.io.path.exists
import kotlin.io.path.extension
import kotlin.io.path.isDirectory
import kotlin.io.path.listDirectoryEntries
import kotlin.io.path.name
import kotlin.io.path.writeText

object ProjectManager {
    private val ignoredDirs = setOf(
        ".git",
        ".gradle",
        ".idea",
        ".cache",
        "build",
        "target",
        "dist",
        "out",
        "CMakeFiles",
        "node_modules",
    )

    fun detectProjectKind(root: Path): ProjectKind {
        if (!root.exists() || !root.isDirectory()) return ProjectKind.UNKNOWN
        if (root.resolve("CMakeLists.txt").exists()) return ProjectKind.CMAKE
        if (root.resolve("Makefile").exists() || root.resolve("makefile").exists() || root.resolve("GNUmakefile").exists()) {
            return ProjectKind.MAKEFILE
        }
        val hasCFiles = runCatching {
            root.listDirectoryEntries().any { !it.isDirectory() && it.extension.lowercase() in setOf("c", "h") }
        }.getOrDefault(false)
        return if (hasCFiles) ProjectKind.SINGLE_FILE else ProjectKind.UNKNOWN
    }

    fun scanFileTree(root: Path, maxDepth: Int = 8): List<FileNode> {
        if (!root.exists() || !root.isDirectory()) return emptyList()
        return scanDir(root, 0, maxDepth)
    }

    private fun scanDir(dir: Path, depth: Int, maxDepth: Int): List<FileNode> {
        if (depth > maxDepth) return emptyList()
        val entries = runCatching { dir.listDirectoryEntries() }.getOrElse { return emptyList() }
        return entries
            .filter { entry ->
                val name = entry.name
                !(entry.isDirectory() && (name in ignoredDirs || name.startsWith(".")))
            }
            .sortedWith(compareBy<Path>({ !it.isDirectory() }, { it.name.lowercase() }))
            .map { entry ->
                val isDir = entry.isDirectory()
                FileNode(
                    path = entry,
                    name = entry.name,
                    isDirectory = isDir,
                    children = if (isDir) scanDir(entry, depth + 1, maxDepth) else emptyList(),
                )
            }
    }

    fun createProjectFromTemplate(
        parentDir: Path,
        projectName: String,
        template: ProjectTemplate,
    ): Path {
        val cleanName = projectName.trim().replace(Regex("[^A-Za-z0-9._-]"), "_")
        require(cleanName.isNotEmpty()) { "项目名称不能为空" }
        val projectDir = parentDir.resolve(cleanName)
        Files.createDirectories(projectDir)

        val mainC = listOf(
            "#include <stdio.h>",
            "",
            "int add(int a, int b) {",
            "    return a + b;",
            "}",
            "",
            "int main(void) {",
            "    int x = 18;",
            "    int y = 24;",
            "    int sum = add(x, y);",
            "    printf(\"Hello from " + cleanName + "! %d + %d = %d\\n\", x, y, sum);",
            "    return 0;",
            "}",
            "",
        ).joinToString("\n")

        when (template) {
            ProjectTemplate.SINGLE_FILE -> {
                projectDir.resolve("main.c").writeText(mainC, StandardCharsets.UTF_8)
            }

            ProjectTemplate.MAKEFILE -> {
                val srcDir = projectDir.resolve("src")
                Files.createDirectories(srcDir)
                srcDir.resolve("main.c").writeText(mainC, StandardCharsets.UTF_8)
                val makefile = listOf(
                    "CC ?= gcc",
                    "CFLAGS ?= -std=c11 -Wall -Wextra -g",
                    "TARGET := " + cleanName,
                    "SRCS := src/main.c",
                    "",
                    ".PHONY: all clean run",
                    "",
                    "all: $(TARGET)",
                    "",
                    "$(TARGET): $(SRCS)",
                    "\t$(CC) $(CFLAGS) -o $(TARGET) $(SRCS)",
                    "",
                    "run: all",
                    "\t./$(TARGET)",
                    "",
                    "clean:",
                    "\trm -f $(TARGET) $(TARGET).exe",
                    "",
                ).joinToString("\n")
                projectDir.resolve("Makefile").writeText(makefile, StandardCharsets.UTF_8)
            }

            ProjectTemplate.CMAKE -> {
                val srcDir = projectDir.resolve("src")
                Files.createDirectories(srcDir)
                srcDir.resolve("main.c").writeText(mainC, StandardCharsets.UTF_8)
                val cmake = listOf(
                    "cmake_minimum_required(VERSION 3.16)",
                    "project(" + cleanName + " LANGUAGES C)",
                    "",
                    "set(CMAKE_C_STANDARD 11)",
                    "set(CMAKE_C_STANDARD_REQUIRED ON)",
                    "set(CMAKE_EXPORT_COMPILE_COMMANDS ON)",
                    "",
                    "add_executable(" + cleanName + " src/main.c)",
                    "if(CMAKE_C_COMPILER_ID MATCHES \"GNU|Clang\")",
                    "    target_compile_options(" + cleanName + " PRIVATE -Wall -Wextra)",
                    "endif()",
                    "",
                ).joinToString("\n")
                projectDir.resolve("CMakeLists.txt").writeText(cmake, StandardCharsets.UTF_8)
            }
        }
        return projectDir
    }

    fun createFile(parentDir: Path, fileName: String): Path {
        val clean = fileName.trim()
        require(clean.isNotEmpty() && !clean.contains('/') && !clean.contains('\\')) { "文件名无效" }
        val target = parentDir.resolve(clean)
        if (!target.exists()) {
            Files.createFile(target)
        }
        return target
    }

    fun createDirectory(parentDir: Path, dirName: String): Path {
        val clean = dirName.trim()
        require(clean.isNotEmpty() && !clean.contains('/') && !clean.contains('\\')) { "目录名无效" }
        val target = parentDir.resolve(clean)
        Files.createDirectories(target)
        return target
    }

    fun renameEntry(path: Path, newName: String): Path {
        val clean = newName.trim()
        require(clean.isNotEmpty() && !clean.contains('/') && !clean.contains('\\')) { "新名称无效" }
        val target = path.parent.resolve(clean)
        return Files.move(path, target)
    }

    fun deleteEntry(path: Path) {
        if (!path.exists()) return
        path.toFile().deleteRecursively()
    }

    fun pickDirectory(title: String = "选择项目目录", initialDir: Path? = null): Path? {
        var chosen: File? = null
        val runner = Runnable {
            val chooser = JFileChooser(initialDir?.toFile() ?: File(System.getProperty("user.home")))
            chooser.dialogTitle = title
            chooser.fileSelectionMode = JFileChooser.DIRECTORIES_ONLY
            chooser.isAcceptAllFileFilterUsed = false
            val result = chooser.showOpenDialog(null)
            if (result == JFileChooser.APPROVE_OPTION) {
                chosen = chooser.selectedFile
            }
        }
        if (SwingUtilities.isEventDispatchThread()) {
            runner.run()
        } else {
            SwingUtilities.invokeAndWait(runner)
        }
        return chosen?.toPath()
    }
}
