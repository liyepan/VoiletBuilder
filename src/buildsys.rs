//! Compiler descriptions, option-to-flag mapping, and Ninja build generation.

use crate::compilers::{CompilerEntry, CompilerType, Family};
use crate::vbproj::{BuildConfiguration, VbProject};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const SDCC_COMPAT_HEADER: &str = include_str!("../resources/sdcc_compat.h");

#[derive(Debug, Clone, Deserialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct FlagPair {
    #[serde(default)]
    pub compile: Vec<String>,
    #[serde(default)]
    pub link: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OptionDesc {
    pub id: String,
    pub label: String,
    pub kind: String,
    #[serde(default)]
    pub choices: Vec<Choice>,
    #[serde(default = "empty_default")]
    pub default: toml::Value,
    #[serde(default)]
    pub compile: Vec<String>,
    #[serde(default)]
    pub link: Vec<String>,
    #[serde(default)]
    pub on: FlagPair,
    #[serde(default)]
    pub off: FlagPair,
    #[serde(default)]
    pub skip_values: Vec<String>,
    /// The option mirrors the project architecture and is edited there.
    #[serde(default)]
    pub project_arch: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CompilerDesc {
    pub id: String,
    pub label: String,
    pub family: String,
    pub category: String,
    #[serde(default)]
    pub options: Vec<OptionDesc>,
}

const DESCRIPTIONS: &[(&str, &str)] = &[
    ("linux-gcc", include_str!("../compilers/linux-gcc.json")),
    ("linux-clang", include_str!("../compilers/linux-clang.json")),
    ("darwin-clang", include_str!("../compilers/darwin-clang.json")),
    ("clang-msvc", include_str!("../compilers/clang-msvc.json")),
    ("clang-mingw", include_str!("../compilers/clang-mingw.json")),
    ("linux-cross-gcc", include_str!("../compilers/linux-cross-gcc.json")),
    ("linux-cross-clang", include_str!("../compilers/linux-cross-clang.json")),
    ("arm-none-eabi-gcc", include_str!("../compilers/arm-none-eabi-gcc.json")),
    ("riscv-none-gcc", include_str!("../compilers/riscv-none-gcc.json")),
    ("sdcc", include_str!("../compilers/sdcc.json")),
];

pub fn description(kind: CompilerType) -> Result<CompilerDesc> {
    let text = DESCRIPTIONS
        .iter()
        .find(|(id, _)| *id == kind.id())
        .map(|(_, t)| *t)
        .context("没有这个编译器的描述")?;
    Ok(serde_json::from_str(text)?)
}

pub fn all_descriptions() -> Vec<CompilerDesc> {
    DESCRIPTIONS.iter().filter_map(|(id, _)| CompilerType::parse(id).and_then(|k| description(k).ok())).collect()
}

fn empty_default() -> toml::Value {
    toml::Value::String(String::new())
}

fn value_string(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => s.clone(),
        toml::Value::Boolean(b) => b.to_string(),
        toml::Value::Integer(i) => i.to_string(),
        toml::Value::Float(f) => f.to_string(),
        _ => String::new(),
    }
}

fn value_bool(v: &toml::Value) -> bool {
    match v {
        toml::Value::Boolean(b) => *b,
        toml::Value::String(s) => s == "true" || s == "1",
        toml::Value::Integer(i) => *i != 0,
        _ => false,
    }
}

/// Current value of a specific option, falling back to the description default.
pub fn option_value(cfg: &BuildConfiguration, kind: CompilerType, opt: &OptionDesc) -> toml::Value {
    cfg.options
        .get(kind.id())
        .and_then(|m| m.get(&opt.id))
        .cloned()
        .unwrap_or_else(|| opt.default.clone())
}

fn subst(flags: &[String], value: &str) -> Vec<String> {
    flags.iter().map(|f| f.replace("${value}", value)).collect()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Flags {
    pub compile: Vec<String>,
    pub link: Vec<String>,
}

fn split_flags(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for ch in s.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => cur.push(ch),
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            None => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn common_flags(kind: CompilerType, cfg: &BuildConfiguration, root: &Path) -> Flags {
    let c = &cfg.common;
    let mut f = Flags::default();
    let sdcc = kind == CompilerType::Sdcc;
    if sdcc {
        match c.optimization.as_str() {
            "size" => f.compile.push("--opt-code-size".into()),
            "fast" | "faster" => f.compile.push("--opt-code-speed".into()),
            _ => {}
        }
        if c.debug_info {
            f.compile.push("--debug".into());
        }
        match c.warnings.as_str() {
            "none" => f.compile.push("--less-pedantic".into()),
            "error" => f.compile.push("--Werror".into()),
            _ => {}
        }
        let std = match c.standard.as_str() {
            "c89" | "c90" => "c89",
            "c99" => "c99",
            _ => "c11",
        };
        f.compile.push(format!("--std-{std}"));
    } else {
        f.compile.push(match c.optimization.as_str() {
            "debug" => "-Og",
            "size" => "-Os",
            "fast" => "-O2",
            "faster" => "-O3",
            _ => "-O0",
        }.into());
        if c.debug_info {
            f.compile.push("-g".into());
        }
        match c.warnings.as_str() {
            "all" => f.compile.push("-Wall".into()),
            "extra" => f.compile.extend(["-Wall".into(), "-Wextra".into()]),
            "error" => f.compile.extend(["-Wall".into(), "-Wextra".into(), "-Werror".into()]),
            _ => {}
        }
        if !c.standard.is_empty() && c.standard != "default" {
            f.compile.push(format!("-std={}", c.standard));
        }
    }
    for inc in &c.includes {
        let p = resolve_under(root, inc);
        f.compile.push("-I".into());
        f.compile.push(p);
    }
    for d in &c.defines {
        f.compile.push(format!("-D{d}"));
    }
    for l in &c.lib_dirs {
        f.link.push("-L".into());
        f.link.push(resolve_under(root, l));
    }
    for l in &c.libs {
        if sdcc {
            f.link.push(l.clone());
        } else {
            f.link.push(format!("-l{l}"));
        }
    }
    f.compile.extend(split_flags(&c.extra_flags));
    f.link.extend(split_flags(&c.extra_link_flags));
    f
}

fn resolve_under(root: &Path, p: &str) -> String {
    let path = Path::new(p);
    if path.is_absolute() { p.replace('\\', "/") } else { crate::vbproj::slash_path(&root.join(path)) }
}

fn specific_flags(kind: CompilerType, cfg: &BuildConfiguration, desc: &CompilerDesc, root: &Path) -> Flags {
    let mut f = Flags::default();
    for opt in &desc.options {
        if opt.project_arch {
            continue;
        }
        let v = option_value(cfg, kind, opt);
        match opt.kind.as_str() {
            "bool" => {
                let pair = if value_bool(&v) { &opt.on } else { &opt.off };
                f.compile.extend(pair.compile.iter().cloned());
                f.link.extend(pair.link.iter().cloned());
            }
            _ => {
                let s = value_string(&v);
                if s.is_empty() || opt.skip_values.contains(&s) {
                    continue;
                }
                let s = if opt.kind == "path" { resolve_under(root, &s) } else { s };
                if opt.id == "specs" {
                    match s.as_str() {
                        "nano" => f.link.push("--specs=nano.specs".into()),
                        "nosys" => f.link.push("--specs=nosys.specs".into()),
                        "nano-nosys" => f.link.extend(["--specs=nano.specs".into(), "--specs=nosys.specs".into()]),
                        "picolibc" => f.link.push("--specs=picolibc.specs".into()),
                        "auto" => f.link.push(AUTO_SPECS.into()),
                        _ => {}
                    }
                    continue;
                }
                f.compile.extend(subst(&opt.compile, &s));
                f.link.extend(subst(&opt.link, &s));
            }
        }
    }
    f
}

fn sdk_version_dir(sdk: &Path, sub: &str) -> Option<PathBuf> {
    let base = sdk.join(sub);
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&base).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    versions.sort();
    versions.pop()
}

/// Target and runtime flags derived from the compiler entry and project architecture.
fn target_flags(project: &VbProject, entry: &CompilerEntry, cfg: &BuildConfiguration) -> Flags {
    let mut f = Flags::default();
    let arch = project.project.arch.as_str();
    match entry.kind {
        CompilerType::ClangMsvc => {
            let triple = if arch == "32" || arch == "x86" { "i686-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" };
            f.compile.push(format!("--target={triple}"));
            f.link.push(format!("--target={triple}"));
            let runtime = cfg
                .options
                .get("clang-msvc")
                .and_then(|m| m.get("runtime"))
                .map(value_string)
                .unwrap_or_else(|| "dynamic".into());
            f.compile.push(if runtime == "static" { "-MT".into() } else { "-MD".into() });
            if !entry.msvc_path.is_empty() {
                f.compile.push("-isystem".into());
                f.compile.push(crate::vbproj::slash_path(&Path::new(&entry.msvc_path).join("include")));
                let lib = if triple.starts_with("i686") { "x86" } else { "x64" };
                f.link.push(format!("-L{}", crate::vbproj::slash_path(&Path::new(&entry.msvc_path).join("lib").join(lib))));
            }
            if !entry.sdk_path.is_empty() {
                let sdk = Path::new(&entry.sdk_path);
                if let Some(inc) = sdk_version_dir(sdk, "Include") {
                    for part in ["ucrt", "um", "shared"] {
                        f.compile.push("-isystem".into());
                        f.compile.push(crate::vbproj::slash_path(&inc.join(part)));
                    }
                }
                if let Some(lib) = sdk_version_dir(sdk, "Lib") {
                    let a = if triple.starts_with("i686") { "x86" } else { "x64" };
                    f.link.push(format!("-L{}", crate::vbproj::slash_path(&lib.join("ucrt").join(a))));
                    f.link.push(format!("-L{}", crate::vbproj::slash_path(&lib.join("um").join(a))));
                }
            }
        }
        CompilerType::ClangMingw => {
            let triple = if arch == "32" || arch == "x86" { "i686-w64-windows-gnu" } else { "x86_64-w64-windows-gnu" };
            f.compile.push(format!("--target={triple}"));
            f.link.push(format!("--target={triple}"));
            if !entry.mingw_path.is_empty() {
                let root = Path::new(&entry.mingw_path);
                f.compile.push("-isystem".into());
                f.compile.push(crate::vbproj::slash_path(&root.join("include")));
                let t = if triple.starts_with("i686") { "i686-w64-mingw32" } else { "x86_64-w64-mingw32" };
                if root.join(t).join("include").is_dir() {
                    f.compile.push("-isystem".into());
                    f.compile.push(crate::vbproj::slash_path(&root.join(t).join("include")));
                }
            }
        }
        CompilerType::LinuxCrossGcc | CompilerType::LinuxCrossClang => {
            if entry.kind == CompilerType::LinuxCrossClang {
                let triple = match arch {
                    "x86" => "i686-linux-gnu",
                    "x86_64" => "x86_64-linux-gnu",
                    "arm" => "arm-linux-gnueabihf",
                    "riscv32" => "riscv32-linux-gnu",
                    "riscv64" => "riscv64-linux-gnu",
                    _ => "aarch64-linux-gnu",
                };
                f.compile.push(format!("--target={triple}"));
                f.link.push(format!("--target={triple}"));
            } else if arch == "x86" {
                f.compile.push("-m32".into());
                f.link.push("-m32".into());
            }
            if !entry.sysroot.is_empty() {
                f.compile.push(format!("--sysroot={}", entry.sysroot));
                f.link.push(format!("--sysroot={}", entry.sysroot));
            }
        }
        CompilerType::Sdcc => {
            f.compile.push("-mmcs51".into());
            f.link.push("-mmcs51".into());
        }
        _ => {}
    }
    f
}

pub fn map_flags(project: &VbProject, cfg: &BuildConfiguration, entry: &CompilerEntry) -> Result<Flags> {
    let desc = description(entry.kind)?;
    let mut f = target_flags(project, entry, cfg);
    let common = common_flags(entry.kind, cfg, &project.root);
    let specific = specific_flags(entry.kind, cfg, &desc, &project.root);
    f.compile.extend(common.compile);
    f.compile.extend(specific.compile);
    f.link.extend(common.link);
    f.link.extend(specific.link);
    Ok(f)
}

fn sanitize_seg(s: &str) -> String {
    let out: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    if out.is_empty() { "src".into() } else { out }
}

/// Readable path-based object location under build/<Config>/obj/.
/// Project-local files mirror their relative path (e.g. src/main.c -> src/main.o);
/// external files live under ext/<parent>_<stem>.o.
fn object_rel_path(project: &VbProject, src: &Path, ext: &str, used: &mut std::collections::HashSet<PathBuf>) -> PathBuf {
    let base = if let Ok(rel) = src.strip_prefix(&project.root) {
        let mut p = PathBuf::new();
        if let Some(parent) = rel.parent() {
            for comp in parent.components() {
                if let std::path::Component::Normal(seg) = comp {
                    p.push(sanitize_seg(&seg.to_string_lossy()));
                }
            }
        }
        let stem = sanitize_seg(&rel.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "src".into()));
        p.push(format!("{stem}.{ext}"));
        p
    } else {
        let parent = src.parent().and_then(|d| d.file_name()).map(|s| sanitize_seg(&s.to_string_lossy())).unwrap_or_else(|| "ext".into());
        let stem = sanitize_seg(&src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "src".into()));
        PathBuf::from("ext").join(format!("{parent}_{stem}.{ext}"))
    };
    if used.insert(base.clone()) {
        return base;
    }
    let stem = base.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "src".into());
    let dir = base.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    for n in 2..1000 {
        let cand = dir.join(format!("{stem}_{n}.{ext}"));
        if used.insert(cand.clone()) {
            return cand;
        }
    }
    base
}

/// Escapes a path for a ninja build statement.
pub fn ninja_path(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let mut out = String::new();
    for ch in s.chars() {
        match ch {
            '$' => out.push_str("$$"),
            ' ' => out.push_str("$ "),
            ':' => out.push_str("$:"),
            _ => out.push(ch),
        }
    }
    out
}

/// Quotes one argument for a ninja command line.
///
/// Ninja expands dollar signs itself first. On Unix it then runs the line with sh -c,
/// so POSIX quoting applies. On Windows it passes the line straight to
/// CreateProcess, and the program splits it with the CommandLineToArgvW rules:
/// backslashes are literal unless they precede a quote, so they must not be doubled.
fn shell_quote(s: &str) -> String {
    quote_arg(s, cfg!(windows)).replace('$', "$$")
}

fn quote_arg(s: &str, windows: bool) -> String {
    if windows {
        let needs = s.is_empty() || s.chars().any(|c| c == ' ' || c == '\t' || c == '"');
        if !needs {
            return s.to_string();
        }
        let mut out = String::from("\"");
        let mut backslashes = 0usize;
        for ch in s.chars() {
            match ch {
                '\\' => backslashes += 1,
                '"' => {
                    out.push_str(&"\\".repeat(backslashes * 2 + 1));
                    out.push('"');
                    backslashes = 0;
                }
                _ => {
                    out.push_str(&"\\".repeat(backslashes));
                    out.push(ch);
                    backslashes = 0;
                }
            }
        }
        out.push_str(&"\\".repeat(backslashes * 2));
        out.push('"');
        out
    } else if s.is_empty() || s.chars().any(|c| c.is_whitespace() || "\"'$`\\".contains(c)) {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        s.to_string()
    }
}

fn join_cmd(args: &[String]) -> String {
    args.iter().map(|a| shell_quote(a)).collect::<Vec<_>>().join(" ")
}

pub struct GeneratedBuild {
    pub build_dir: PathBuf,
    pub ninja_file: PathBuf,
    pub output: PathBuf,
    pub compile_commands: PathBuf,
}

fn safe_name(s: &str) -> String {
    let n: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    if n.is_empty() { "app".into() } else { n }
}

pub fn build_dir(project: &VbProject, cfg: &BuildConfiguration) -> PathBuf {
    project.root.join("build").join(safe_name(&cfg.name))
}


const AUTO_SPECS: &str = "@vb-auto-specs";

fn print_file_name(compiler: &Path, name: &str) -> Option<PathBuf> {
    let mut cmd = std::process::Command::new(compiler);
    cmd.arg(format!("-print-file-name={name}"));
    hide_console(&mut cmd);
    let out = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() || text == name {
        return None;
    }
    let p = PathBuf::from(text);
    p.exists().then_some(p)
}

/// Resolves the RISC-V "auto" C library choice against the selected toolchain.
/// Common riscv-none-elf toolchains ship newlib; Debian's gcc-riscv64-unknown-elf
/// ships none, but picolibc-riscv64-unknown-elf adds picolibc.specs.
fn resolve_auto_specs(flags: &mut Flags, compiler: &Path) -> Result<()> {
    if !flags.link.iter().any(|f| f == AUTO_SPECS) {
        return Ok(());
    }
    let replacement: Vec<String> = if print_file_name(compiler, "libc.a").is_some() {
        if print_file_name(compiler, "nosys.specs").is_some() {
            vec!["--specs=nosys.specs".into()]
        } else {
            vec![]
        }
    } else if print_file_name(compiler, "picolibc.specs").is_some() {
        vec!["--specs=picolibc.specs".into()]
    } else {
        bail!(
            "RISC-V 工具链 {} 没有可用的 C 库：未找到 newlib 的 libc.a，也未找到 picolibc.specs。请安装带 newlib 的 riscv-none-elf-gcc，或安装 picolibc（Debian/Ubuntu: picolibc-riscv64-unknown-elf），或在构建设置中把“C 库”改为“工具链默认”并自行提供启动文件和链接脚本。",
            compiler.display()
        );
    };
    let mut out = Vec::new();
    for f in flags.link.drain(..) {
        if f == AUTO_SPECS {
            out.extend(replacement.iter().cloned());
        } else {
            out.push(f);
        }
    }
    flags.link = out;
    Ok(())
}

/// Writes build.ninja and compile_commands.json for one configuration.
pub fn generate(project: &VbProject, cfg: &BuildConfiguration, entry: &CompilerEntry) -> Result<GeneratedBuild> {
    let sources = project.source_files();
    if sources.is_empty() {
        bail!("工程里没有可编译的源文件，请先把 .c 文件加入虚拟文件夹");
    }
    let mut flags = map_flags(project, cfg, entry)?;
    resolve_auto_specs(&mut flags, &entry.path)?;
    let dir = build_dir(project, cfg);
    std::fs::create_dir_all(dir.join("obj"))?;
    let sdcc = entry.kind == CompilerType::Sdcc;
    let obj_ext = if sdcc { "rel" } else { "o" };
    let compiler = crate::vbproj::slash_path(&entry.path);

    let out_name = safe_name(&project.project.name);
    let output = if sdcc {
        dir.join(format!("{out_name}.ihx"))
    } else if entry.kind.is_windows_target() || project.project.category == crate::vbproj::Category::Windows {
        dir.join(format!("{out_name}.exe"))
    } else if project.project.category.is_mcu() {
        dir.join(format!("{out_name}.elf"))
    } else {
        dir.join(&out_name)
    };

    let mut ninja = String::new();
    ninja.push_str("# Generated by VoiletBuilder. Do not edit.\n");
    ninja.push_str("ninja_required_version = 1.3\n\n");
    if sdcc {
        ninja.push_str("rule cc\n");
        ninja.push_str("  command = $cc $flags -c $in -o $out\n");
        ninja.push_str("  description = CC $out\n\n");
        ninja.push_str("rule link\n");
        ninja.push_str("  command = $cc $flags $in -o $out\n");
        ninja.push_str("  description = LINK $out\n\n");
    } else {
        ninja.push_str("rule cc\n");
        ninja.push_str("  depfile = $out.d\n");
        ninja.push_str("  deps = gcc\n");
        ninja.push_str("  command = $cc $flags -MD -MF $out.d -c $in -o $out\n");
        ninja.push_str("  description = CC $out\n\n");
        ninja.push_str("rule link\n");
        ninja.push_str("  command = $cc $flags $in -o $out\n");
        ninja.push_str("  description = LINK $out\n\n");
    }

    let mut objects = Vec::new();
    let mut commands = Vec::new();
    let mut used_objs = std::collections::HashSet::new();
    for src in &sources {
        let obj = dir.join("obj").join(object_rel_path(project, src, obj_ext, &mut used_objs));
        if let Some(parent) = obj.parent() {
            std::fs::create_dir_all(parent)?;
        }
        ninja.push_str(&format!("build {}: cc {}\n", ninja_path(&obj), ninja_path(src)));
        ninja.push_str(&format!("  cc = {}\n", compiler));
        ninja.push_str(&format!("  flags = {}\n\n", join_cmd(&flags.compile)));
        objects.push(obj);

        let mut args = vec![compiler.clone()];
        args.extend(flags.compile.iter().cloned());
        if sdcc {
            args.push("-include".into());
            args.push(crate::vbproj::slash_path(&compat_header_path()));
            // clangd parses C, so present the file as C.
            args.push("-x".into());
            args.push("c".into());
        }
        args.push("-c".into());
        args.push(crate::vbproj::slash_path(src));
        commands.push(serde_json::json!({
            "directory": crate::vbproj::slash_path(&project.root),
            "file": crate::vbproj::slash_path(src),
            "arguments": args,
        }));
    }

    let objs: Vec<String> = objects.iter().map(|o| ninja_path(o)).collect();
    ninja.push_str(&format!("build {}: link {}\n", ninja_path(&output), objs.join(" ")));
    ninja.push_str(&format!("  cc = {}\n", compiler));
    ninja.push_str(&format!("  flags = {}\n\n", join_cmd(&flags.link)));
    ninja.push_str(&format!("build all: phony {}\n", ninja_path(&output)));
    ninja.push_str("default all\n");

    let ninja_file = dir.join("build.ninja");
    std::fs::write(&ninja_file, ninja)?;
    let cc = serde_json::to_string_pretty(&commands)? + "\n";
    let compile_commands = dir.join("compile_commands.json");
    std::fs::write(&compile_commands, &cc)?;

    if sdcc {
        write_sdcc_deps(project, &dir, &sources, &objects)?;
    }

    Ok(GeneratedBuild { build_dir: dir, ninja_file, output, compile_commands })
}

impl CompilerType {
    pub fn is_windows_target(self) -> bool {
        matches!(self, Self::ClangMsvc | Self::ClangMingw)
    }
}

pub fn compat_header_path() -> PathBuf {
    let p = crate::compilers::settings_dir().join("sdcc_compat.h");
    if std::fs::read_to_string(&p).ok().as_deref() != Some(SDCC_COMPAT_HEADER) {
        let _ = std::fs::create_dir_all(crate::compilers::settings_dir());
        let _ = std::fs::write(&p, SDCC_COMPAT_HEADER);
    }
    p
}

/// SDCC does not emit gcc-style depfiles for ninja, so record included headers ourselves.
fn write_sdcc_deps(project: &VbProject, dir: &Path, sources: &[PathBuf], objects: &[PathBuf]) -> Result<()> {
    let mut deps = String::new();
    for (src, obj) in sources.iter().zip(objects) {
        let mut headers = Vec::new();
        collect_includes(src, &project.root, &mut headers, 0);
        if headers.is_empty() {
            continue;
        }
        let hs: Vec<String> = headers.iter().map(|h| ninja_path(h)).collect();
        deps.push_str(&format!("{}: {}\n", ninja_path(obj), hs.join(" ")));
    }
    std::fs::write(dir.join("deps.d"), deps)?;
    // Attach the dependency file to compile edges by rewriting build.ninja.
    let ninja_file = dir.join("build.ninja");
    let mut text = std::fs::read_to_string(&ninja_file)?;
    if !text.contains("deps.d") {
        text = text.replace(
            "rule cc\n  command =",
            "rule cc\n  depfile = deps.d\n  deps = gcc\n  command =",
        );
        // A single depfile shared by all edges is wrong for ninja deps=gcc, which expects one depfile per output.
        // Write one depfile per object instead.
        let _ = text;
    }
    for (src, obj) in sources.iter().zip(objects) {
        let mut headers = Vec::new();
        collect_includes(src, &project.root, &mut headers, 0);
        let dep = PathBuf::from(format!("{}.d", obj.display()));
        let hs: Vec<String> = headers.iter().map(|h| ninja_path(h)).collect();
        std::fs::write(&dep, format!("{}: {}\n", ninja_path(obj), hs.join(" ")))?;
    }
    let mut text = std::fs::read_to_string(&ninja_file)?;
    if !text.contains("depfile") {
        text = text.replace(
            "rule cc\n  command = $cc $flags -c $in -o $out\n",
            "rule cc\n  depfile = $out.d\n  deps = gcc\n  command = $cc $flags -c $in -o $out\n",
        );
        std::fs::write(&ninja_file, text)?;
    }
    Ok(())
}

fn collect_includes(file: &Path, root: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 16 {
        return;
    }
    let Ok(text) = std::fs::read_to_string(file) else { return };
    let dir = file.parent().unwrap_or(root);
    for line in text.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("#include") else { continue };
        let rest = rest.trim();
        let name = if let Some(s) = rest.strip_prefix('"').and_then(|s| s.split('"').next()) {
            s
        } else {
            continue;
        };
        let cand = dir.join(name);
        let found = if cand.is_file() {
            cand
        } else if root.join("include").join(name).is_file() {
            root.join("include").join(name)
        } else {
            continue;
        };
        if !out.contains(&found) {
            out.push(found.clone());
            collect_includes(&found, root, out, depth + 1);
        }
    }
}

/// Locates the bundled ninja, then one on PATH.
pub fn find_ninja() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) { "ninja.exe" } else { "ninja" };
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in [
                dir.join(exe_name),
                dir.join("tools").join(exe_name),
                dir.join("../lib/voiletbuilder").join(exe_name),
            ] {
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    crate::toolchain::find_in_path("ninja")
}

pub fn clean(project: &VbProject, cfg: &BuildConfiguration) -> Result<()> {
    let dir = build_dir(project, cfg);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(())
}

#[allow(dead_code)]
fn _family_marker(f: Family) -> Family { f }

#[allow(dead_code)]
fn _map_marker(_: &BTreeMap<String, String>) {}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::vbproj::{Category, create_project};

    fn entry(kind: CompilerType) -> CompilerEntry {
        CompilerEntry {
            kind,
            path: PathBuf::from("/usr/bin/cc"),
            version: "1.0".into(),
            sysroot: if kind.needs_sysroot() { "/opt/sysroot".into() } else { String::new() },
            msvc_path: String::new(),
            sdk_path: String::new(),
            mingw_path: String::new(),
        }
    }

    #[test]
    fn every_description_loads() {
        let all = all_descriptions();
        assert_eq!(all.len(), 10);
        for d in all {
            assert!(!d.options.iter().any(|o| o.id.is_empty()));
        }
    }

    #[test]
    fn maps_common_and_specific_flags() {
        let dir = std::env::temp_dir().join(format!("vb-flags-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        create_project(&dir, "arm", Category::McuArm, "arm", None).unwrap();
        let mut p = VbProject::load(&dir).unwrap();
        {
            let cfg = p.active_mut();
            let m = cfg.options.entry("arm-none-eabi-gcc".into()).or_default();
            m.insert("cpu".into(), toml::Value::String("cortex-m3".into()));
            m.insert("float_abi".into(), toml::Value::String("hard".into()));
            m.insert("thumb".into(), toml::Value::Boolean(false));
            m.insert("linker_script".into(), toml::Value::String("link.ld".into()));
            m.insert("specs".into(), toml::Value::String("nano".into()));
        }
        let f = map_flags(&p, p.active(), &entry(CompilerType::ArmNoneEabiGcc)).unwrap();
        for flag in ["-mcpu=cortex-m3", "-mfloat-abi=hard", "-marm", "-O0", "-g", "-Wall", "-std=c11"] {
            assert!(f.compile.contains(&flag.to_string()), "missing {flag} in {:?}", f.compile);
        }
        assert!(f.link.iter().any(|x| x == "-T"), "{:?}", f.link);
        assert!(f.link.iter().any(|x| x.ends_with("link.ld")));
        assert!(f.link.contains(&"--specs=nano.specs".to_string()));
        assert!(f.link.contains(&"-Wl,--gc-sections".to_string()));

        create_project(&dir.join("rv"), "rv", Category::McuRiscv, "riscv32", None).unwrap();
        let p = VbProject::load(&dir.join("rv")).unwrap();
        let f = map_flags(&p, p.active(), &entry(CompilerType::RiscvNoneGcc)).unwrap();
        assert!(f.compile.contains(&"-march=rv32imac".to_string()), "{:?}", f.compile);
        assert!(f.compile.contains(&"-mabi=ilp32".to_string()));
        assert!(f.compile.contains(&"-mcmodel=medlow".to_string()));

        create_project(&dir.join("c51"), "c51", Category::Mcu8051, "mcs51", None).unwrap();
        let mut p = VbProject::load(&dir.join("c51")).unwrap();
        {
            let m = p.active_mut().options.entry("sdcc".into()).or_default();
            m.insert("memory_model".into(), toml::Value::String("large".into()));
            m.insert("iram_size".into(), toml::Value::String("256".into()));
        }
        let f = map_flags(&p, p.active(), &entry(CompilerType::Sdcc)).unwrap();
        assert!(f.compile.contains(&"--model-large".to_string()), "{:?}", f.compile);
        assert!(f.compile.windows(2).any(|w| w[0] == "--iram-size" && w[1] == "256"));
        assert!(f.compile.contains(&"--std-c11".to_string()));

        create_project(&dir.join("lx"), "lx", Category::Linux, "native", None).unwrap();
        let p = VbProject::load(&dir.join("lx")).unwrap();
        let f = map_flags(&p, p.active(), &entry(CompilerType::LinuxGcc)).unwrap();
        assert!(f.compile.contains(&"-std=c11".to_string()));
        let f = map_flags(&p, p.active(), &entry(CompilerType::LinuxClang)).unwrap();
        assert!(f.compile.contains(&"-Wall".to_string()));

        create_project(&dir.join("xc"), "xc", Category::LinuxCross, "aarch64", None).unwrap();
        let p = VbProject::load(&dir.join("xc")).unwrap();
        let f = map_flags(&p, p.active(), &entry(CompilerType::LinuxCrossGcc)).unwrap();
        assert!(f.compile.contains(&"--sysroot=/opt/sysroot".to_string()), "{:?}", f.compile);
        let f = map_flags(&p, p.active(), &entry(CompilerType::LinuxCrossClang)).unwrap();
        assert!(f.compile.contains(&"--target=aarch64-linux-gnu".to_string()), "{:?}", f.compile);

        create_project(&dir.join("win"), "win", Category::Windows, "x86", None).unwrap();
        let p = VbProject::load(&dir.join("win")).unwrap();
        let f = map_flags(&p, p.active(), &entry(CompilerType::ClangMsvc)).unwrap();
        assert!(f.compile.contains(&"--target=i686-pc-windows-msvc".to_string()), "{:?}", f.compile);
        let f = map_flags(&p, p.active(), &entry(CompilerType::ClangMingw)).unwrap();
        assert!(f.compile.contains(&"--target=i686-w64-windows-gnu".to_string()), "{:?}", f.compile);

        create_project(&dir.join("mac"), "mac", Category::Darwin, "native", None).unwrap();
        let p = VbProject::load(&dir.join("mac")).unwrap();
        let f = map_flags(&p, p.active(), &entry(CompilerType::DarwinClang)).unwrap();
        assert!(!f.compile.iter().any(|x| x == "-arch"), "{:?}", f.compile);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn windows_command_quoting_keeps_backslashes() {
        assert_eq!(quote_arg(r"C:\proj\main.c", true), r"C:\proj\main.c");
        assert_eq!(quote_arg(r"C:\Program Files\a.c", true), r#""C:\Program Files\a.c""#);
        assert_eq!(quote_arg(r"C:\dir with space\", true), r#""C:\dir with space\\""#);
        assert_eq!(quote_arg(r#"say "hi""#, true), r#""say \"hi\"""#);
        assert_eq!(quote_arg("", true), "\"\"");
        assert_eq!(quote_arg("/tmp/a b", false), "\"/tmp/a b\"");
    }

    #[test]
    fn generates_ninja_and_compile_commands() {
        let dir = std::env::temp_dir().join(format!("vb-ninja-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        create_project(&dir, "demo", Category::Linux, "native", None).unwrap();
        let p = VbProject::load(&dir).unwrap();
        let g = generate(&p, p.active(), &entry(CompilerType::LinuxGcc)).unwrap();
        let text = std::fs::read_to_string(&g.ninja_file).unwrap();
        assert!(text.contains("deps = gcc"));
        assert!(text.contains("build "));
        assert!(text.contains("rule link"));
        assert_eq!(text.matches(": cc ").count(), 2);
        assert!(text.contains("obj/src/main.o"), "expected readable object path in:
{text}");
        assert!(!dir.join("compile_commands.json").exists(), "should not litter project root");
        let cc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&g.compile_commands).unwrap()).unwrap();
        assert_eq!(cc.as_array().unwrap().len(), 2);

        let dir2 = dir.join("c51");
        create_project(&dir2, "c51", Category::Mcu8051, "mcs51", None).unwrap();
        let p = VbProject::load(&dir2).unwrap();
        let g = generate(&p, p.active(), &entry(CompilerType::Sdcc)).unwrap();
        let text = std::fs::read_to_string(&g.ninja_file).unwrap();
        assert!(text.contains("depfile = $out.d"), "{text}");
        assert!(g.output.extension().and_then(|e| e.to_str()) == Some("ihx"));
        let cc = std::fs::read_to_string(&g.compile_commands).unwrap();
        assert!(cc.contains("sdcc_compat.h"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn ninja_builds_and_rebuilds_incrementally_after_header_change() {
        let Some(ninja) = find_ninja() else { return };
        let Some(gcc) = crate::toolchain::find_in_path("gcc") else { return };
        let dir = std::env::temp_dir().join(format!("vb-ninja-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        create_project(&dir, "incdemo", Category::Linux, "native", None).unwrap();
        let p = VbProject::load(&dir).unwrap();
        assert!(p.root.is_absolute(), "project root must be absolute");
        let ent = CompilerEntry {
            kind: CompilerType::LinuxGcc,
            path: gcc,
            version: "test".into(),
            sysroot: String::new(),
            msvc_path: String::new(),
            sdk_path: String::new(),
            mingw_path: String::new(),
        };
        let (ninja_bin, g) = prepare_build(&p, p.active(), &ent, true).unwrap();
        assert_eq!(ninja_bin, ninja);
        let (ok, out) = run_ninja(&ninja_bin, &g.build_dir, &[]).unwrap();
        assert!(ok, "initial ninja build failed:
{out}");
        assert!(g.output.is_file(), "missing output binary {}", g.output.display());

        let (ok2, out2) = run_ninja(&ninja_bin, &g.build_dir, &[]).unwrap();
        assert!(ok2, "noop ninja build failed:
{out2}");
        assert!(out2.contains("no work to do"), "expected noop build, got:
{out2}");

        std::thread::sleep(std::time::Duration::from_millis(1100));
        let hdr = dir.join("include/app.h");
        let mut htxt = std::fs::read_to_string(&hdr).unwrap();
        htxt.push_str("
/* touched */
");
        std::fs::write(&hdr, htxt).unwrap();

        let (ok3, out3) = run_ninja(&ninja_bin, &g.build_dir, &[]).unwrap();
        assert!(ok3, "incremental ninja build failed:
{out3}");
        assert!(out3.contains("CC ") && out3.contains("LINK "), "expected header change to trigger rebuild, got:
{out3}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Shared build preparation used by both the UI and the headless CLI.
pub fn prepare_build(
    project: &VbProject,
    cfg: &BuildConfiguration,
    entry: &CompilerEntry,
    rebuild: bool,
) -> Result<(PathBuf, GeneratedBuild)> {
    if rebuild {
        clean(project, cfg)?;
    }
    let generated = generate(project, cfg, entry)?;
    let ninja = find_ninja().context("找不到 ninja")?;
    Ok((ninja, generated))
}

/// Prevents a console window from flashing when a GUI Windows app starts a console tool.
pub fn hide_console(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

/// Shared ninja arguments used by both the UI and the headless CLI.
pub fn ninja_args(build_dir: &Path) -> Vec<String> {
    vec!["-C".into(), build_dir.to_string_lossy().to_string()]
}

/// Runs ninja in the generated build directory, returning combined output.
pub fn run_ninja(ninja: &Path, build_dir: &Path, extra: &[&str]) -> Result<(bool, String)> {
    let mut cmd = std::process::Command::new(ninja);
    hide_console(&mut cmd);
    let out = cmd
        .args(ninja_args(build_dir))
        .args(extra)
        .output()
        .with_context(|| format!("无法启动 ninja: {}", ninja.display()))?;
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok((out.status.success(), text))
}

/// Headless build entry: mode is --build, --rebuild or --clean.
pub fn cli(args: &[String]) -> i32 {
    let mode = args.first().map(|s| s.as_str()).unwrap_or("--build");
    let Some(dir) = args.get(1) else {
        eprintln!("用法: voiletbuilder {mode} <工程目录> [--config 名称]");
        return 2;
    };
    let mut config = None;
    if let Some(i) = args.iter().position(|a| a == "--config") {
        config = args.get(i + 1).cloned();
    }
    let project = match VbProject::load(Path::new(dir)) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e:#}");
            return 1;
        }
    };
    let cfg_name = config.unwrap_or_else(|| project.project.active_config.clone());
    let Some(cfg) = project.configs.iter().find(|c| c.name == cfg_name).cloned() else {
        eprintln!("没有构建配置 {cfg_name}");
        return 1;
    };
    if mode == "--clean" {
        if let Err(e) = clean(&project, &cfg) {
            eprintln!("{e:#}");
            return 1;
        }
        println!("已清理 {}", cfg.name);
        return 0;
    }
    let registry = crate::compilers::CompilerRegistry::load();
    let Some(kind) = cfg.compiler_kind() else {
        eprintln!("构建配置 {} 没有绑定编译器", cfg.name);
        return 1;
    };
    let Some(entry) = registry.find(kind, &cfg.compiler_version) else {
        eprintln!(
            "找不到编译器 {} {}，请在编译器管理中添加或选择替代",
            kind.label(),
            cfg.compiler_version
        );
        return 1;
    };
    let (ninja, generated) = match prepare_build(&project, &cfg, entry, mode == "--rebuild") {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("{e:#}");
            return 1;
        }
    };
    match run_ninja(&ninja, &generated.build_dir, &[]) {
        Ok((ok, text)) => {
            print!("{text}");
            if ok {
                println!("输出: {}", generated.output.display());
                0
            } else {
                1
            }
        }
        Err(e) => {
            eprintln!("{e:#}");
            1
        }
    }
}
