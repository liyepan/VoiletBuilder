use anyhow::{Context, Result};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectKind {
    CMake,
    Makefile,
    SingleFile,
    Empty,
}

impl ProjectKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::CMake => "CMake",
            Self::Makefile => "Makefile",
            Self::SingleFile => "单文件 C",
            Self::Empty => "空目录",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectTemplate {
    SingleFile,
    Makefile,
    CMake,
}

impl ProjectTemplate {
    pub fn label(self) -> &'static str {
        match self {
            Self::SingleFile => "单文件 C 项目",
            Self::Makefile => "Makefile 项目",
            Self::CMake => "CMake 项目",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TreeEntry {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
    pub is_expanded: bool,
    /// For files shown inside a virtual folder: the id of that folder and the
    /// path exactly as stored in the project, so removal targets the row acted on.
    pub virt_folder: Option<String>,
    pub virt_stored: Option<String>,
}

/// Detect the C project kind from a workspace directory.
pub fn detect_project_kind(root: &Path) -> ProjectKind {
    if root.join("CMakeLists.txt").is_file() {
        return ProjectKind::CMake;
    }
    if root.join("Makefile").is_file() || root.join("makefile").is_file() || root.join("GNUmakefile").is_file() {
        return ProjectKind::Makefile;
    }
    if has_c_source_files(root, 2) {
        return ProjectKind::SingleFile;
    }
    ProjectKind::Empty
}

fn has_c_source_files(dir: &Path, max_depth: usize) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if should_skip_dir(&name_str) {
            continue;
        }
        if path.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if matches!(ext.to_ascii_lowercase().as_str(), "c" | "h") {
                    return true;
                }
            }
        } else if path.is_dir() && max_depth > 0 && has_c_source_files(&path, max_depth - 1) {
            return true;
        }
    }
    false
}

fn should_skip_dir(name: &str) -> bool {
    matches!(name, ".git" | ".svn" | ".hg" | "node_modules" | "target" | ".cache" | ".idea" | ".vscode")
}

/// Build a flattened visible file tree for rendering in the Explorer panel.
pub fn collect_tree_entries(root: &Path, expanded: &HashSet<PathBuf>) -> Vec<TreeEntry> {
    let mut out = Vec::new();
    collect_dir_recursive(root, 0, expanded, &mut out);
    out
}

fn collect_dir_recursive(
    dir: &Path,
    depth: usize,
    expanded: &HashSet<PathBuf>,
    out: &mut Vec<TreeEntry>,
) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    let mut items: Vec<(bool, String, PathBuf)> = read_dir
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let path = e.path();
            let is_dir = path.is_dir();
            if is_dir && should_skip_dir(&name) {
                return None;
            }
            Some((is_dir, name, path))
        })
        .collect();

    // Sort directories first, then case-insensitive filename
    items.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.to_ascii_lowercase().cmp(&b.1.to_ascii_lowercase()))
    });

    for (is_dir, name, path) in items {
        let is_expanded = is_dir && expanded.contains(&path);
        out.push(TreeEntry {
            path: path.clone(),
            name,
            depth,
            is_dir,
            is_expanded,
            virt_folder: None,
            virt_stored: None,
        });
        if is_expanded && depth < 12 {
            collect_dir_recursive(&path, depth + 1, expanded, out);
        }
    }
}

/// Detect gpui-kit Tree-sitter language name from a file path.
pub fn language_for_path(path: &Path) -> &'static str {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let lower_name = file_name.to_ascii_lowercase();
    if lower_name == "cmakelists.txt" {
        return "cmake";
    }
    if matches!(lower_name.as_str(), "makefile" | "gnumakefile") {
        return "make";
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("c") | Some("h") => "c",
        Some("cpp") | Some("cc") | Some("cxx") | Some("hpp") | Some("hh") | Some("hxx") => "cpp",
        Some("cmake") => "cmake",
        Some("mk") | Some("mak") => "make",
        Some("sh") | Some("bash") | Some("zsh") => "bash",
        Some("md") | Some("markdown") => "markdown",
        _ => "c",
    }
}

/// Create a starter C project from template in `target_dir`. Returns the primary file to open.
pub fn create_project_template(target_dir: &Path, template: ProjectTemplate) -> Result<PathBuf> {
    fs::create_dir_all(target_dir)
        .with_context(|| format!("无法创建目录: {}", target_dir.display()))?;

    let project_name = target_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("voilet_app")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect::<String>();
    let project_name = if project_name.is_empty() {
        "voilet_app".to_string()
    } else {
        project_name
    };

    match template {
        ProjectTemplate::SingleFile => {
            let main_c = target_dir.join("main.c");
            fs::write(
                &main_c,
                r#"#include <stdio.h>

int add(int a, int b) {
    return a + b;
}

int main(void) {
    int x = 19;
    int y = 23;
    int sum = add(x, y);
    printf("Hello from VoiletBuilder! %d + %d = %d\n", x, y, sum);
    return 0;
}
"#,
            )?;
            Ok(main_c)
        }
        ProjectTemplate::Makefile => {
            let src_dir = target_dir.join("src");
            let inc_dir = target_dir.join("include");
            fs::create_dir_all(&src_dir)?;
            fs::create_dir_all(&inc_dir)?;

            fs::write(
                inc_dir.join("app.h"),
                r#"#ifndef VOILET_APP_H
#define VOILET_APP_H

int compute_sum(int n);

#endif
"#,
            )?;

            fs::write(
                src_dir.join("app.c"),
                r#"#include "app.h"

int compute_sum(int n) {
    int total = 0;
    for (int i = 1; i <= n; ++i) {
        total += i;
    }
    return total;
}
"#,
            )?;

            let main_c = src_dir.join("main.c");
            fs::write(
                &main_c,
                r#"#include <stdio.h>
#include "app.h"

int main(void) {
    int n = 10;
    printf("VoiletBuilder Makefile Project\n");
    printf("1..%d sum = %d\n", n, compute_sum(n));
    return 0;
}
"#,
            )?;

            let makefile = format!(
                r#"CC ?= gcc
CFLAGS ?= -std=c11 -Wall -Wextra -Iinclude
LDFLAGS ?=
TARGET := build/{project_name}
SRCS := src/main.c src/app.c
OBJS := $(patsubst src/%.c,build/%.o,$(SRCS))

.PHONY: all clean run

all: $(TARGET)

$(TARGET): $(OBJS)
	@mkdir -p build
	$(CC) $(CFLAGS) -o $@ $^ $(LDFLAGS)

build/%.o: src/%.c
	@mkdir -p build
	$(CC) $(CFLAGS) -c $< -o $@

run: all
	./$(TARGET)

clean:
	rm -rf build
"#
            );
            fs::write(target_dir.join("Makefile"), makefile)?;
            Ok(main_c)
        }
        ProjectTemplate::CMake => {
            let src_dir = target_dir.join("src");
            let inc_dir = target_dir.join("include");
            fs::create_dir_all(&src_dir)?;
            fs::create_dir_all(&inc_dir)?;

            fs::write(
                inc_dir.join("app.h"),
                r#"#ifndef VOILET_APP_H
#define VOILET_APP_H

int compute_sum(int n);

#endif
"#,
            )?;

            fs::write(
                src_dir.join("app.c"),
                r#"#include "app.h"

int compute_sum(int n) {
    int total = 0;
    for (int i = 1; i <= n; ++i) {
        total += i;
    }
    return total;
}
"#,
            )?;

            let main_c = src_dir.join("main.c");
            fs::write(
                &main_c,
                r#"#include <stdio.h>
#include "app.h"

int main(void) {
    int n = 10;
    printf("VoiletBuilder CMake Project\n");
    printf("1..%d sum = %d\n", n, compute_sum(n));
    return 0;
}
"#,
            )?;

            let cmake = format!(
                r#"cmake_minimum_required(VERSION 3.16)
project({project_name} LANGUAGES C)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

add_executable({project_name}
    src/main.c
    src/app.c
)
target_include_directories({project_name} PRIVATE include)
"#
            );
            fs::write(target_dir.join("CMakeLists.txt"), cmake)?;
            Ok(main_c)
        }
    }
}

pub fn create_file(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, "")?;
    Ok(())
}

pub fn create_folder(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    Ok(())
}

pub fn rename_entry(from: &Path, to: &Path) -> Result<()> {
    fs::rename(from, to)?;
    Ok(())
}

pub fn delete_entry(path: &Path) -> Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)?;
    } else if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_detection() {
        assert_eq!(language_for_path(Path::new("src/main.c")), "c");
        assert_eq!(language_for_path(Path::new("include/foo.h")), "c");
        assert_eq!(language_for_path(Path::new("CMakeLists.txt")), "cmake");
        assert_eq!(language_for_path(Path::new("Makefile")), "make");
        assert_eq!(language_for_path(Path::new("demo.cpp")), "cpp");
        assert_eq!(language_for_path(Path::new("README.md")), "markdown");
    }

    #[test]
    fn test_template_and_detection() {
        let base = std::env::temp_dir().join(format!("voiletbuilder_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);

        let cmake_dir = base.join("cmake_proj");
        let main_c = create_project_template(&cmake_dir, ProjectTemplate::CMake).unwrap();
        assert!(main_c.is_file());
        assert_eq!(detect_project_kind(&cmake_dir), ProjectKind::CMake);

        let mk_dir = base.join("mk_proj");
        create_project_template(&mk_dir, ProjectTemplate::Makefile).unwrap();
        assert_eq!(detect_project_kind(&mk_dir), ProjectKind::Makefile);

        let single_dir = base.join("single_proj");
        create_project_template(&single_dir, ProjectTemplate::SingleFile).unwrap();
        assert_eq!(detect_project_kind(&single_dir), ProjectKind::SingleFile);

        let _ = fs::remove_dir_all(&base);
    }
}
