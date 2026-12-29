//! Compiler types, the manually maintained compiler list, and version probing.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CompilerType {
    #[serde(rename = "clang-msvc")]
    ClangMsvc,
    #[serde(rename = "clang-mingw")]
    ClangMingw,
    #[serde(rename = "linux-clang")]
    LinuxClang,
    #[serde(rename = "linux-gcc")]
    LinuxGcc,
    #[serde(rename = "darwin-clang")]
    DarwinClang,
    #[serde(rename = "linux-cross-gcc")]
    LinuxCrossGcc,
    #[serde(rename = "linux-cross-clang")]
    LinuxCrossClang,
    #[serde(rename = "arm-none-eabi-gcc")]
    ArmNoneEabiGcc,
    #[serde(rename = "riscv-none-gcc")]
    RiscvNoneGcc,
    #[serde(rename = "sdcc")]
    Sdcc,
}

pub const ALL_TYPES: [CompilerType; 10] = [
    CompilerType::ClangMsvc,
    CompilerType::ClangMingw,
    CompilerType::LinuxClang,
    CompilerType::LinuxGcc,
    CompilerType::DarwinClang,
    CompilerType::LinuxCrossGcc,
    CompilerType::LinuxCrossClang,
    CompilerType::ArmNoneEabiGcc,
    CompilerType::RiscvNoneGcc,
    CompilerType::Sdcc,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Gcc,
    Clang,
    Sdcc,
}

impl CompilerType {
    pub fn id(self) -> &'static str {
        match self {
            Self::ClangMsvc => "clang-msvc",
            Self::ClangMingw => "clang-mingw",
            Self::LinuxClang => "linux-clang",
            Self::LinuxGcc => "linux-gcc",
            Self::DarwinClang => "darwin-clang",
            Self::LinuxCrossGcc => "linux-cross-gcc",
            Self::LinuxCrossClang => "linux-cross-clang",
            Self::ArmNoneEabiGcc => "arm-none-eabi-gcc",
            Self::RiscvNoneGcc => "riscv-none-gcc",
            Self::Sdcc => "sdcc",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ClangMsvc => "Clang (MSVC 运行库)",
            Self::ClangMingw => "Clang (MinGW 运行库)",
            Self::LinuxClang => "Linux Clang",
            Self::LinuxGcc => "Linux GCC",
            Self::DarwinClang => "Apple Clang",
            Self::LinuxCrossGcc => "Linux 交叉 GCC",
            Self::LinuxCrossClang => "Linux 交叉 Clang",
            Self::ArmNoneEabiGcc => "ARM GCC (arm-none-eabi-gcc)",
            Self::RiscvNoneGcc => "RISC-V GCC (裸机)",
            Self::Sdcc => "SDCC (8051)",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        ALL_TYPES.into_iter().find(|t| t.id() == s)
    }

    pub fn family(self) -> Family {
        match self {
            Self::Sdcc => Family::Sdcc,
            Self::LinuxGcc | Self::LinuxCrossGcc | Self::ArmNoneEabiGcc | Self::RiscvNoneGcc => Family::Gcc,
            _ => Family::Clang,
        }
    }

    /// Types the user can add on this host. Native compilers of other desktop
    /// systems are hidden; cross and MCU compilers are available everywhere.
    pub fn available_on_host(self) -> bool {
        match self {
            Self::ClangMsvc | Self::ClangMingw => cfg!(windows),
            Self::LinuxClang | Self::LinuxGcc => cfg!(target_os = "linux"),
            Self::DarwinClang => cfg!(target_os = "macos"),
            _ => true,
        }
    }

    pub fn needs_sysroot(self) -> bool {
        matches!(self, Self::LinuxCrossGcc | Self::LinuxCrossClang)
    }
}

/// One compiler the user added by hand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompilerEntry {
    pub kind: CompilerType,
    /// Path to the compiler executable (clang, gcc, sdcc, ...).
    pub path: PathBuf,
    /// Version string read from the compiler when it was added.
    pub version: String,
    /// Target sysroot for Linux cross compilers.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sysroot: String,
    /// MSVC toolset directory (.../VC/Tools/MSVC/<ver>) for clang-msvc.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub msvc_path: String,
    /// Windows SDK directory (.../Windows Kits/10) for clang-msvc.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sdk_path: String,
    /// MinGW root for clang-mingw.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mingw_path: String,
}

impl CompilerEntry {
    pub fn display(&self) -> String {
        format!("{} {}", self.kind.label(), self.version)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CompilerRegistry {
    #[serde(default)]
    pub compilers: Vec<CompilerEntry>,
}

pub fn settings_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("VOILET_CONFIG_DIR") {
        return PathBuf::from(p);
    }
    if cfg!(windows) {
        if let Some(p) = std::env::var_os("APPDATA") {
            return PathBuf::from(p).join("VoiletBuilder");
        }
    } else if cfg!(target_os = "macos") {
        if let Some(h) = std::env::var_os("HOME") {
            return PathBuf::from(h).join("Library/Application Support/VoiletBuilder");
        }
    } else if let Some(p) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(p).join("voiletbuilder");
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join(".config/voiletbuilder")
}

pub fn registry_path() -> PathBuf {
    settings_dir().join("compilers.json")
}

impl CompilerRegistry {
    pub fn load() -> Self {
        Self::load_from(&registry_path()).unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&text)?)
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&registry_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self)? + "\n")?;
        Ok(())
    }

    pub fn find(&self, kind: CompilerType, version: &str) -> Option<&CompilerEntry> {
        self.compilers.iter().find(|c| c.kind == kind && c.version == version)
    }

    pub fn same_kind(&self, kind: CompilerType) -> Vec<&CompilerEntry> {
        self.compilers.iter().filter(|c| c.kind == kind).collect()
    }

    pub fn add(&mut self, entry: CompilerEntry) -> Result<()> {
        if self.find(entry.kind, &entry.version).is_some() {
            bail!("{} {} 已经添加过了", entry.kind.label(), entry.version);
        }
        self.compilers.push(entry);
        Ok(())
    }

    pub fn remove(&mut self, kind: CompilerType, version: &str) {
        self.compilers.retain(|c| !(c.kind == kind && c.version == version));
    }
}

/// Runs the compiler with --version and extracts a version number.
pub fn probe_version(kind: CompilerType, path: &Path) -> Result<String> {
    if !path.is_file() {
        bail!("找不到编译器: {}", path.display());
    }
    let mut cmd = Command::new(path);
    crate::buildsys::hide_console(&mut cmd);
    let out = cmd
        .arg("--version")
        .output()
        .with_context(|| format!("无法运行 {}", path.display()))?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    parse_version(kind, &text).with_context(|| format!("无法识别 {} 的版本", path.display()))
}

pub fn parse_version(kind: CompilerType, text: &str) -> Option<String> {
    let re = regex::Regex::new(r"(\d+\.\d+(?:\.\d+)?)").ok()?;
    if kind == CompilerType::Sdcc {
        let line = text.lines().find(|l| l.contains("SDCC"))?;
        return re.captures_iter(line).last().map(|c| c[1].to_string());
    }
    if kind.family() == Family::Clang {
        for line in text.lines() {
            if line.to_ascii_lowercase().contains("clang version") {
                if let Some(c) = re.captures(line) {
                    return Some(c[1].to_string());
                }
            }
        }
    }
    re.captures(text).map(|c| c[1].to_string())
}

fn has_any(dir: &Path, names: &[&str]) -> bool {
    names.iter().any(|n| dir.join(n).is_file())
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

/// Checks that a Windows native compiler can produce `bits`-bit programs.
/// Returns warnings (missing headers or libraries); empty means OK.
pub fn windows_arch_warnings(entry: &CompilerEntry, bits: &str) -> Vec<String> {
    let mut warns = Vec::new();
    let want32 = bits == "32";
    match entry.kind {
        CompilerType::ClangMsvc => {
            let msvc = PathBuf::from(&entry.msvc_path);
            if entry.msvc_path.is_empty() || !msvc.is_dir() {
                warns.push("未配置 MSVC 路径".into());
            } else {
                let lib = msvc.join("lib").join(if want32 { "x86" } else { "x64" });
                if !has_any(&lib, &["msvcrt.lib", "libcmt.lib", "vcruntime.lib"]) {
                    warns.push(format!("MSVC 缺少 {bits} 位库: {}", lib.display()));
                }
                if !msvc.join("include").is_dir() {
                    warns.push(format!("MSVC 缺少头文件目录: {}", msvc.join("include").display()));
                }
            }
            let sdk = PathBuf::from(&entry.sdk_path);
            if entry.sdk_path.is_empty() || !sdk.is_dir() {
                warns.push("未配置 Windows SDK 路径".into());
            } else {
                let arch = if want32 { "x86" } else { "x64" };
                let um_ok = subdirs(&sdk.join("Lib")).into_iter().any(|v| v.join("um").join(arch).join("kernel32.lib").is_file())
                    || sdk.join("Lib").join("um").join(arch).join("kernel32.lib").is_file();
                if !um_ok {
                    warns.push(format!("Windows SDK 缺少 {bits} 位库 ({arch})"));
                }
            }
        }
        CompilerType::ClangMingw => {
            let root = PathBuf::from(&entry.mingw_path);
            if entry.mingw_path.is_empty() || !root.is_dir() {
                warns.push("未配置 MinGW 路径".into());
                return warns;
            }
            let triple = if want32 { "i686-w64-mingw32" } else { "x86_64-w64-mingw32" };
            let candidates = [root.join(triple).join("lib"), root.join("lib")];
            let ok = candidates.iter().any(|d| has_any(d, &["libmingw32.a", "crt2.o", "libmsvcrt.a"]));
            if !ok {
                warns.push(format!("MinGW 缺少 {bits} 位库 ({triple})"));
            }
        }
        _ => {}
    }
    warns
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_round_trip_and_duplicates() {
        let dir = std::env::temp_dir().join(format!("vb-reg-{}", std::process::id()));
        let path = dir.join("compilers.json");
        let mut reg = CompilerRegistry::default();
        reg.add(CompilerEntry {
            kind: CompilerType::LinuxGcc,
            path: "/usr/bin/gcc".into(),
            version: "14.2.0".into(),
            sysroot: String::new(),
            msvc_path: String::new(),
            sdk_path: String::new(),
            mingw_path: String::new(),
        })
        .unwrap();
        assert!(reg.add(reg.compilers[0].clone()).is_err());
        reg.save_to(&path).unwrap();
        let back = CompilerRegistry::load_from(&path).unwrap();
        assert_eq!(reg, back);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn parses_versions() {
        assert_eq!(parse_version(CompilerType::LinuxGcc, "gcc (Debian 14.2.0-19) 14.2.0\n").as_deref(), Some("14.2.0"));
        assert_eq!(
            parse_version(CompilerType::LinuxClang, "Debian clang version 19.1.7 (3+b1)\nTarget: x86_64\n").as_deref(),
            Some("19.1.7")
        );
        assert_eq!(
            parse_version(CompilerType::Sdcc, "SDCC : mcs51/z80 4.2.0 #13081 (Linux)\n").as_deref(),
            Some("4.2.0")
        );
    }
}
