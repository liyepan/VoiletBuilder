use crate::project::ProjectKind;
use regex::Regex;
use std::env;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DetectedToolchain {
    pub gcc: Option<PathBuf>,
    pub clang: Option<PathBuf>,
    pub cc: Option<PathBuf>,
    pub cmake: Option<PathBuf>,
    pub make: Option<PathBuf>,
    pub ninja: Option<PathBuf>,
    pub gdb: Option<PathBuf>,
    pub clangd: Option<PathBuf>,
}

impl DetectedToolchain {
    pub fn detect() -> Self {
        Self {
            gcc: find_in_path("gcc"),
            clang: find_in_path("clang"),
            cc: find_in_path("cc"),
            cmake: find_in_path("cmake"),
            make: find_in_path("make").or_else(|| find_in_path("mingw32-make")),
            ninja: find_in_path("ninja"),
            gdb: find_in_path("gdb"),
            clangd: find_in_path("clangd"),
        }
    }

    pub fn preferred_compiler(&self, choice: &str) -> String {
        match choice {
            "gcc" => self
                .gcc
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "gcc".to_string()),
            "clang" => self
                .clang
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "clang".to_string()),
            "cc" => self
                .cc
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "cc".to_string()),
            _ => {
                if let Some(p) = &self.gcc {
                    p.to_string_lossy().to_string()
                } else if let Some(p) = &self.clang {
                    p.to_string_lossy().to_string()
                } else if let Some(p) = &self.cc {
                    p.to_string_lossy().to_string()
                } else {
                    "gcc".to_string()
                }
            }
        }
    }

    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.gcc.is_some() {
            parts.push("gcc");
        }
        if self.clang.is_some() {
            parts.push("clang");
        }
        if self.cmake.is_some() {
            parts.push("cmake");
        }
        if self.make.is_some() {
            parts.push("make");
        }
        if self.gdb.is_some() {
            parts.push("gdb");
        }
        if self.clangd.is_some() {
            parts.push("clangd");
        }
        if parts.is_empty() {
            "未检测到 C 工具链".to_string()
        } else {
            parts.join(" · ")
        }
    }
}

pub fn find_in_path(binary: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    let candidates: Vec<String> = if cfg!(windows) {
        vec![format!("{binary}.exe"), binary.to_string()]
    } else {
        vec![binary.to_string()]
    };
    for dir in env::split_paths(&path_var) {
        for cand in &candidates {
            let full = dir.join(cand);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildMode {
    Debug,
    Release,
}

impl BuildMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Debug => "Debug",
            Self::Release => "Release",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuildConfig {
    pub mode: BuildMode,
    /// "auto", "gcc", "clang", "cc"
    pub compiler: String,
    pub extra_flags: String,
    pub target_override: String,
    pub run_args: String,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            mode: BuildMode::Debug,
            compiler: "auto".to_string(),
            extra_flags: "-Wall -Wextra".to_string(),
            target_override: String::new(),
            run_args: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuildPlan {
    pub steps: Vec<(String, Vec<String>)>,
    pub output_binary: PathBuf,
    pub working_dir: PathBuf,
}

pub fn plan_build(
    root: &Path,
    kind: ProjectKind,
    active_file: Option<&Path>,
    config: &BuildConfig,
    toolchain: &DetectedToolchain,
) -> BuildPlan {
    let exe_suffix = if cfg!(windows) { ".exe" } else { "" };
    let compiler = toolchain.preferred_compiler(&config.compiler);
    let mode_flags = match config.mode {
        BuildMode::Debug => vec!["-g".to_string(), "-O0".to_string()],
        BuildMode::Release => vec!["-O2".to_string(), "-DNDEBUG".to_string()],
    };
    let extra: Vec<String> = config
        .extra_flags
        .split_whitespace()
        .map(String::from)
        .collect();

    let project_name = root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("app")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect::<String>();

    match kind {
        ProjectKind::CMake => {
            let build_dir = root.join("build");
            let cmake_bin = toolchain
                .cmake
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "cmake".to_string());
            let mut cfg_args = vec![
                "-S".to_string(),
                ".".to_string(),
                "-B".to_string(),
                "build".to_string(),
                format!("-DCMAKE_BUILD_TYPE={}", config.mode.label()),
                "-DCMAKE_EXPORT_COMPILE_COMMANDS=ON".to_string(),
            ];
            if toolchain.ninja.is_some() {
                cfg_args.push("-G".to_string());
                cfg_args.push("Ninja".to_string());
            }
            if config.compiler != "auto" {
                cfg_args.push(format!("-DCMAKE_C_COMPILER={compiler}"));
            }
            if !config.extra_flags.trim().is_empty() {
                cfg_args.push(format!("-DCMAKE_C_FLAGS={}", config.extra_flags.trim()));
            }
            let build_args = vec!["--build".to_string(), "build".to_string()];
            let output_binary = if !config.target_override.trim().is_empty() {
                root.join(config.target_override.trim())
            } else {
                build_dir.join(format!("{project_name}{exe_suffix}"))
            };
            BuildPlan {
                steps: vec![(cmake_bin.clone(), cfg_args), (cmake_bin, build_args)],
                output_binary,
                working_dir: root.to_path_buf(),
            }
        }
        ProjectKind::Makefile => {
            let make_bin = toolchain
                .make
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "make".to_string());
            let mut cflags = mode_flags.join(" ");
            if !config.extra_flags.trim().is_empty() {
                cflags.push(' ');
                cflags.push_str(config.extra_flags.trim());
            }
            let args = vec![
                format!("CC={compiler}"),
                format!("CFLAGS=-std=c11 -Iinclude {cflags}"),
            ];
            let output_binary = if !config.target_override.trim().is_empty() {
                root.join(config.target_override.trim())
            } else {
                root.join("build").join(format!("{project_name}{exe_suffix}"))
            };
            BuildPlan {
                steps: vec![(make_bin, args)],
                output_binary,
                working_dir: root.to_path_buf(),
            }
        }
        ProjectKind::SingleFile | ProjectKind::Empty => {
            let source = active_file
                .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("c"))
                .map(Path::to_path_buf)
                .unwrap_or_else(|| root.join("main.c"));
            let stem = source
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("main");
            let output_binary = if !config.target_override.trim().is_empty() {
                root.join(config.target_override.trim())
            } else {
                root.join("build").join(format!("{stem}{exe_suffix}"))
            };
            let mut args = mode_flags;
            args.extend(extra);
            args.push(source.to_string_lossy().to_string());
            args.push("-o".to_string());
            args.push(output_binary.to_string_lossy().to_string());
            BuildPlan {
                steps: vec![(compiler, args)],
                output_binary,
                working_dir: root.to_path_buf(),
            }
        }
    }
}

pub fn plan_clean(_root: &Path, kind: ProjectKind, toolchain: &DetectedToolchain) -> (String, Vec<String>) {
    match kind {
        ProjectKind::Makefile => {
            let make_bin = toolchain
                .make
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "make".to_string());
            (make_bin, vec!["clean".to_string()])
        }
        _ => {
            if cfg!(windows) {
                (
                    "cmd".to_string(),
                    vec!["/C".to_string(), "rmdir /S /Q build".to_string()],
                )
            } else {
                ("rm".to_string(), vec!["-rf".to_string(), "build".to_string()])
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagSeverity {
    Error,
    Warning,
    Note,
}

impl DiagSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "错误",
            Self::Warning => "警告",
            Self::Note => "提示",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilerDiagnostic {
    pub file: PathBuf,
    /// 1-based line number
    pub line: usize,
    /// 1-based column number
    pub column: usize,
    pub severity: DiagSeverity,
    pub message: String,
    pub source: String,
}

/// Parse a single GCC / Clang diagnostic line:
/// e.g. `src/main.c:12:5: error: expected ';' before 'return'`
/// or Windows `C:\proj\main.c:12:5: warning: unused variable 'x'`
pub fn parse_diagnostic_line(line: &str, workspace_root: &Path) -> Option<CompilerDiagnostic> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(
            r"^(?P<file>(?:[A-Za-z]:[\\/])?[^:\r\n]+):(?P<line>\d+):(?P<col>\d+):\s*(?P<sev>fatal error|error|warning|note):\s*(?P<msg>.+)$",
        )
        .expect("valid diagnostic regex")
    });

    let caps = re.captures(line.trim())?;
    let raw_file = caps.name("file")?.as_str().trim();
    let line_num: usize = caps.name("line")?.as_str().parse().ok()?;
    let col_num: usize = caps.name("col")?.as_str().parse().ok()?;
    let sev = match caps.name("sev")?.as_str() {
        "error" | "fatal error" => DiagSeverity::Error,
        "warning" => DiagSeverity::Warning,
        _ => DiagSeverity::Note,
    };
    let msg = caps.name("msg")?.as_str().trim().to_string();

    let file_path = PathBuf::from(raw_file);
    let resolved = if file_path.is_absolute() {
        file_path
    } else {
        workspace_root.join(file_path)
    };

    Some(CompilerDiagnostic {
        file: resolved,
        line: line_num,
        column: col_num,
        severity: sev,
        message: msg,
        source: "compiler".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_gcc_error_unix() {
        let root = Path::new("/tmp/proj");
        let d = parse_diagnostic_line(
            "src/main.c:14:9: error: expected ';' before 'return'",
            root,
        )
        .unwrap();
        assert_eq!(d.file, PathBuf::from("/tmp/proj/src/main.c"));
        assert_eq!(d.line, 14);
        assert_eq!(d.column, 9);
        assert_eq!(d.severity, DiagSeverity::Error);
        assert_eq!(d.message, "expected ';' before 'return'");
    }

    #[test]
    fn test_parse_clang_warning_windows() {
        let root = Path::new(r"C:\proj");
        let d = parse_diagnostic_line(
            r"C:\proj\main.c:8:10: warning: unused variable 'x' [-Wunused-variable]",
            root,
        )
        .unwrap();
        assert_eq!(d.line, 8);
        assert_eq!(d.column, 10);
        assert_eq!(d.severity, DiagSeverity::Warning);
    }

    #[test]
    fn test_plan_single_file_build() {
        let root = Path::new("/tmp/demo");
        let tc = DetectedToolchain::default();
        let cfg = BuildConfig::default();
        let plan = plan_build(
            root,
            ProjectKind::SingleFile,
            Some(Path::new("/tmp/demo/hello.c")),
            &cfg,
            &tc,
        );
        assert_eq!(plan.steps.len(), 1);
        assert!(plan.steps[0].1.contains(&"-g".to_string()));
    }
}
