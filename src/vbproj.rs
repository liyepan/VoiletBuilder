//! VoiletBuilder TOML projects: virtual folders, build configurations and templates.

use crate::compilers::CompilerType;
use crate::project::TreeEntry;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub const PROJECT_FILE: &str = "voilet.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    #[serde(rename = "windows")]
    Windows,
    #[serde(rename = "darwin")]
    Darwin,
    #[serde(rename = "linux")]
    Linux,
    #[serde(rename = "linux-cross")]
    LinuxCross,
    #[serde(rename = "mcu-arm")]
    McuArm,
    #[serde(rename = "mcu-riscv")]
    McuRiscv,
    #[serde(rename = "mcu-8051")]
    Mcu8051,
}

impl Category {
    pub fn id(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Darwin => "darwin",
            Self::Linux => "linux",
            Self::LinuxCross => "linux-cross",
            Self::McuArm => "mcu-arm",
            Self::McuRiscv => "mcu-riscv",
            Self::Mcu8051 => "mcu-8051",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Darwin => "Darwin",
            Self::Linux => "Linux",
            Self::LinuxCross => "Linux 交叉编译",
            Self::McuArm => "单片机 ARM",
            Self::McuRiscv => "单片机 RISC-V",
            Self::Mcu8051 => "单片机 8051",
        }
    }

    /// Categories offered when creating a project on this host.
    pub fn offered_on_host() -> Vec<Category> {
        let native = if cfg!(windows) {
            Category::Windows
        } else if cfg!(target_os = "macos") {
            Category::Darwin
        } else {
            Category::Linux
        };
        vec![native, Category::LinuxCross, Category::McuArm, Category::McuRiscv, Category::Mcu8051]
    }

    pub fn arches(self) -> &'static [&'static str] {
        match self {
            Self::Windows => &["x86_64", "x86"],
            Self::Darwin => &["native"],
            Self::Linux => &["native"],
            Self::LinuxCross => &["x86_64", "x86", "aarch64", "arm", "riscv64", "riscv32"],
            Self::McuArm => &["arm"],
            Self::McuRiscv => &["riscv32", "riscv64"],
            Self::Mcu8051 => &["mcs51"],
        }
    }

    pub fn compiler_types(self) -> Vec<CompilerType> {
        match self {
            Self::Windows => vec![CompilerType::ClangMsvc, CompilerType::ClangMingw],
            Self::Darwin => vec![CompilerType::DarwinClang],
            Self::Linux => vec![CompilerType::LinuxClang, CompilerType::LinuxGcc],
            Self::LinuxCross => vec![CompilerType::LinuxCrossGcc, CompilerType::LinuxCrossClang],
            Self::McuArm => vec![CompilerType::ArmNoneEabiGcc],
            Self::McuRiscv => vec![CompilerType::RiscvNoneGcc],
            Self::Mcu8051 => vec![CompilerType::Sdcc],
        }
    }

    pub fn is_mcu(self) -> bool {
        matches!(self, Self::McuArm | Self::McuRiscv | Self::Mcu8051)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectMeta {
    pub name: String,
    pub category: Category,
    #[serde(default = "default_arch")]
    pub arch: String,
    #[serde(default = "default_output")]
    pub output: String,
    #[serde(default = "default_config")]
    pub active_config: String,
}

fn default_arch() -> String { "native".into() }
fn default_output() -> String { "executable".into() }
fn default_config() -> String { "Debug".into() }

/// A virtual folder. Files are paths, relative to the project directory when possible.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VFolder {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<VFolder>,
}

impl VFolder {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), files: Vec::new(), folders: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommonOptions {
    /// none | debug | size | fast | faster
    #[serde(default = "opt_none")]
    pub optimization: String,
    #[serde(default)]
    pub debug_info: bool,
    /// none | default | all | extra | error
    #[serde(default = "warn_all")]
    pub warnings: String,
    #[serde(default = "std_c11")]
    pub standard: String,
    #[serde(default)]
    pub includes: Vec<String>,
    #[serde(default)]
    pub defines: Vec<String>,
    #[serde(default)]
    pub lib_dirs: Vec<String>,
    #[serde(default)]
    pub libs: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub extra_flags: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub extra_link_flags: String,
}

fn opt_none() -> String { "none".into() }
fn warn_all() -> String { "all".into() }
fn std_c11() -> String { "c11".into() }

impl Default for CommonOptions {
    fn default() -> Self {
        Self {
            optimization: opt_none(),
            debug_info: true,
            warnings: warn_all(),
            standard: std_c11(),
            includes: Vec::new(),
            defines: Vec::new(),
            lib_dirs: Vec::new(),
            libs: Vec::new(),
            extra_flags: String::new(),
            extra_link_flags: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildConfiguration {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub compiler_type: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub compiler_version: String,
    #[serde(default)]
    pub common: CommonOptions,
    /// Specific options keyed by compiler type id, so switching compilers keeps each set.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, BTreeMap<String, toml::Value>>,
}

impl BuildConfiguration {
    pub fn new(name: &str, release: bool) -> Self {
        let mut common = CommonOptions::default();
        if release {
            common.optimization = "fast".into();
            common.debug_info = false;
            common.defines.push("NDEBUG".into());
        }
        Self {
            name: name.into(),
            compiler_type: String::new(),
            compiler_version: String::new(),
            common,
            options: BTreeMap::new(),
        }
    }

    pub fn compiler_kind(&self) -> Option<CompilerType> {
        CompilerType::parse(&self.compiler_type)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VbProject {
    pub project: ProjectMeta,
    #[serde(default, rename = "folder")]
    pub folders: Vec<VFolder>,
    #[serde(default, rename = "config")]
    pub configs: Vec<BuildConfiguration>,
    /// Directory containing voilet.toml. Not stored in the file.
    #[serde(skip)]
    pub root: PathBuf,
}

/// Removes the Windows verbatim prefix that canonicalize adds
/// (\\?\C:\dir -> C:\dir, \\?\UNC\server\share -> \\server\share).
/// Verbatim prefixes break ninja paths, compilers and command-line quoting.
pub fn strip_verbatim(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy().to_string();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{}", rest));
    }
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path
}

/// Canonicalizes when possible and always returns a normal (non-verbatim) path.
pub fn normalize_path(path: &Path) -> PathBuf {
    strip_verbatim(path.canonicalize().unwrap_or_else(|_| path.to_path_buf()))
}

/// Path string with forward slashes, for arguments passed to compilers and tools.
pub fn slash_path(path: &Path) -> String {
    strip_verbatim(path.to_path_buf()).to_string_lossy().replace('\\', "/")
}

impl VbProject {
    pub fn load(path: &Path) -> Result<Self> {
        let file = if path.is_dir() { path.join(PROJECT_FILE) } else { path.to_path_buf() };
        let file = if file.exists() {
            normalize_path(&file)
        } else if file.is_absolute() {
            strip_verbatim(file)
        } else {
            strip_verbatim(std::env::current_dir().map(|c| c.join(&file)).unwrap_or(file))
        };
        let text = std::fs::read_to_string(&file).with_context(|| format!("无法读取 {}", file.display()))?;
        let mut p: VbProject = toml::from_str(&text).with_context(|| format!("工程文件格式错误: {}", file.display()))?;
        p.root = file.parent().map(|d| d.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
        if p.configs.is_empty() {
            p.configs.push(BuildConfiguration::new("Debug", false));
        }
        if !p.configs.iter().any(|c| c.name == p.project.active_config) {
            p.project.active_config = p.configs[0].name.clone();
        }
        Ok(p)
    }

    pub fn to_toml(&self) -> Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    pub fn save(&self) -> Result<()> {
        std::fs::write(self.root.join(PROJECT_FILE), self.to_toml()?)?;
        Ok(())
    }

    pub fn is_project_dir(dir: &Path) -> bool {
        dir.join(PROJECT_FILE).is_file()
    }

    pub fn active(&self) -> &BuildConfiguration {
        self.configs
            .iter()
            .find(|c| c.name == self.project.active_config)
            .unwrap_or(&self.configs[0])
    }

    pub fn active_mut(&mut self) -> &mut BuildConfiguration {
        let name = self.project.active_config.clone();
        let idx = self.configs.iter().position(|c| c.name == name).unwrap_or(0);
        &mut self.configs[idx]
    }

    /// Resolves a stored file path against the project directory.
    pub fn resolve(&self, stored: &str) -> PathBuf {
        let p = PathBuf::from(stored);
        if p.is_absolute() { p } else { self.root.join(p) }
    }

    /// Stores a path relative to the project when it is inside it.
    pub fn store_path(&self, path: &Path) -> String {
        let abs = normalize_path(path);
        let root = normalize_path(&self.root);
        match abs.strip_prefix(&root) {
            Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
            Err(_) => abs.to_string_lossy().replace('\\', "/"),
        }
    }

    pub fn source_files(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        fn walk(f: &VFolder, root: &VbProject, out: &mut Vec<PathBuf>) {
            for file in &f.files {
                let p = root.resolve(file);
                if is_source(&p) && !out.contains(&p) {
                    out.push(p);
                }
            }
            for c in &f.folders {
                walk(c, root, out);
            }
        }
        for f in &self.folders {
            walk(f, self, &mut out);
        }
        out
    }

    fn folder_mut(&mut self, id: &str) -> Option<&mut VFolder> {
        if id.is_empty() {
            return None;
        }
        let parts: Vec<&str> = id.split('/').collect();
        let mut cur = self.folders.iter_mut().find(|f| f.name == parts[0])?;
        for part in &parts[1..] {
            cur = cur.folders.iter_mut().find(|f| f.name == *part)?;
        }
        Some(cur)
    }

    pub fn add_folder(&mut self, parent: &str, name: &str) -> Result<String> {
        let name = name.trim();
        if name.is_empty() || name.contains('/') {
            bail!("文件夹名不能为空，也不能包含 /");
        }
        let siblings = if parent.is_empty() {
            &mut self.folders
        } else {
            &mut self.folder_mut(parent).context("找不到父文件夹")?.folders
        };
        if siblings.iter().any(|f| f.name == name) {
            bail!("已有同名虚拟文件夹");
        }
        siblings.push(VFolder::new(name));
        Ok(if parent.is_empty() { name.to_string() } else { format!("{parent}/{name}") })
    }

    pub fn rename_folder(&mut self, id: &str, name: &str) -> Result<String> {
        let name = name.trim();
        if name.is_empty() || name.contains('/') {
            bail!("文件夹名不能为空，也不能包含 /");
        }
        let f = self.folder_mut(id).context("找不到虚拟文件夹")?;
        f.name = name.to_string();
        let mut parts: Vec<&str> = id.split('/').collect();
        parts.pop();
        parts.push(name);
        Ok(parts.join("/"))
    }

    pub fn delete_folder(&mut self, id: &str) -> Result<()> {
        let mut parts: Vec<&str> = id.split('/').collect();
        let last = parts.pop().context("找不到虚拟文件夹")?;
        let siblings = if parts.is_empty() {
            &mut self.folders
        } else {
            &mut self.folder_mut(&parts.join("/")).context("找不到虚拟文件夹")?.folders
        };
        let before = siblings.len();
        siblings.retain(|f| f.name != last);
        if siblings.len() == before {
            bail!("找不到虚拟文件夹");
        }
        Ok(())
    }

    pub fn add_file(&mut self, folder: &str, path: &Path) -> Result<()> {
        let stored = self.store_path(path);
        let f = self.folder_mut(folder).context("请先选择一个虚拟文件夹")?;
        if !f.files.contains(&stored) {
            f.files.push(stored);
        }
        Ok(())
    }

    pub fn remove_file(&mut self, folder: &str, stored: &str) -> Result<()> {
        let f = self.folder_mut(folder).context("找不到虚拟文件夹")?;
        f.files.retain(|p| p != stored);
        Ok(())
    }

    /// Flattened virtual tree for the explorer. Folder rows use a synthetic path
    /// `root/.vb-folder/<id>` so expansion state can reuse the existing set.
    pub fn tree_entries(&self, expanded: &HashSet<PathBuf>) -> Vec<TreeEntry> {
        let mut out = Vec::new();
        for f in &self.folders {
            self.push_folder(f, "", 0, expanded, &mut out);
        }
        out
    }

    pub fn folder_key(&self, id: &str) -> PathBuf {
        self.root.join(".vb-folder").join(id)
    }

    pub fn folder_id_of(&self, key: &Path) -> Option<String> {
        let base = self.root.join(".vb-folder");
        key.strip_prefix(&base).ok().map(|p| p.to_string_lossy().replace('\\', "/"))
    }

    fn push_folder(&self, f: &VFolder, parent: &str, depth: usize, expanded: &HashSet<PathBuf>, out: &mut Vec<TreeEntry>) {
        let id = if parent.is_empty() { f.name.clone() } else { format!("{parent}/{}", f.name) };
        let key = self.folder_key(&id);
        let is_expanded = expanded.contains(&key);
        out.push(TreeEntry {
            path: key,
            name: f.name.clone(),
            depth,
            is_dir: true,
            is_expanded,
            virt_folder: Some(id.clone()),
            virt_stored: None,
        });
        if !is_expanded {
            return;
        }
        for c in &f.folders {
            self.push_folder(c, &id, depth + 1, expanded, out);
        }
        for file in &f.files {
            let p = self.resolve(file);
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| file.clone());
            let missing = !p.is_file();
            out.push(TreeEntry {
                path: p,
                name: if missing { format!("{name} (缺失)") } else { name },
                depth: depth + 1,
                is_dir: false,
                is_expanded: false,
                virt_folder: Some(id.clone()),
                virt_stored: Some(file.clone()),
            });
        }
    }
}

pub fn is_source(p: &Path) -> bool {
    matches!(
        p.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref(),
        Some("c") | Some("cc") | Some("cpp") | Some("cxx") | Some("s")
    )
}

fn sanitize_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    if s.is_empty() { "app".into() } else { s }
}

/// Creates a new TOML project. `compiler` binds both default configurations when given.
pub fn create_project(
    dir: &Path,
    name: &str,
    category: Category,
    arch: &str,
    compiler: Option<(CompilerType, String)>,
) -> Result<PathBuf> {
    if dir.join(PROJECT_FILE).exists() {
        bail!("{} 已经是 VoiletBuilder 工程", dir.display());
    }
    std::fs::create_dir_all(dir.join("src"))?;
    std::fs::create_dir_all(dir.join("include"))?;
    let abs_dir = if dir.exists() {
        normalize_path(dir)
    } else if dir.is_absolute() {
        strip_verbatim(dir.to_path_buf())
    } else {
        strip_verbatim(std::env::current_dir().map(|c| c.join(dir)).unwrap_or_else(|_| dir.to_path_buf()))
    };
    let dir = abs_dir.as_path();
    let name = sanitize_name(name);

    let (main_c, extra): (&str, Option<(&str, &str)>) = match category {
        Category::McuArm | Category::McuRiscv => (
            "#include \"app.h\"\n\nvolatile int counter = 0;\n\nint main(void) {\n    for (;;) {\n        counter = add(counter, 1);\n    }\n    return 0;\n}\n",
            Some(("app.h", "app.c")),
        ),
        Category::Mcu8051 => (
            "#include \"app.h\"\n\nvolatile unsigned char counter;\n\nvoid main(void) {\n    counter = 0;\n    for (;;) {\n        counter = add(counter, 1);\n    }\n}\n",
            Some(("app.h", "app.c")),
        ),
        _ => (
            "#include <stdio.h>\n#include \"app.h\"\n\nint main(void) {\n    printf(\"Hello from VoiletBuilder! sum = %d\\n\", add(19, 23));\n    return 0;\n}\n",
            Some(("app.h", "app.c")),
        ),
    };
    std::fs::write(dir.join("src/main.c"), main_c)?;
    if extra.is_some() {
        std::fs::write(
            dir.join("include/app.h"),
            "#ifndef APP_H\n#define APP_H\n\nint add(int a, int b);\n\n#endif\n",
        )?;
        std::fs::write(dir.join("src/app.c"), "#include \"app.h\"\n\nint add(int a, int b) {\n    return a + b;\n}\n")?;
    }

    let mut sources = VFolder::new("Sources");
    sources.files = vec!["src/main.c".into(), "src/app.c".into()];
    let mut headers = VFolder::new("Headers");
    headers.files = vec!["include/app.h".into()];

    let bind = |mut c: BuildConfiguration| {
        if let Some((k, v)) = &compiler {
            c.compiler_type = k.id().into();
            c.compiler_version = v.clone();
        } else if let Some(k) = category.compiler_types().first() {
            c.compiler_type = k.id().into();
        }
        c.common.includes.push("include".into());
        c
    };

    let project = VbProject {
        project: ProjectMeta {
            name,
            category,
            arch: if arch.is_empty() { category.arches()[0].into() } else { arch.into() },
            output: "executable".into(),
            active_config: "Debug".into(),
        },
        folders: vec![sources, headers],
        configs: vec![bind(BuildConfiguration::new("Debug", false)), bind(BuildConfiguration::new("Release", true))],
        root: dir.to_path_buf(),
    };
    project.save()?;
    Ok(dir.join("src/main.c"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[test]
    fn strips_windows_verbatim_prefixes() {
        assert_eq!(strip_verbatim(PathBuf::from(r"\\?\C:\proj\src")), PathBuf::from(r"C:\proj\src"));
        assert_eq!(strip_verbatim(PathBuf::from(r"\\?\UNC\server\share\p")), PathBuf::from(r"\\server\share\p"));
        assert_eq!(strip_verbatim(PathBuf::from("/home/u/p")), PathBuf::from("/home/u/p"));
        assert_eq!(slash_path(Path::new(r"\\?\C:\proj\a b")), "C:/proj/a b");
    }

    fn toml_round_trip_keeps_virtual_folders_and_options() {
        let dir = std::env::temp_dir().join(format!("vb-proj-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        create_project(&dir, "demo", Category::McuArm, "arm", Some((CompilerType::ArmNoneEabiGcc, "14.2.0".into()))).unwrap();
        let mut p = VbProject::load(&dir).unwrap();
        p.add_folder("", "Drivers").unwrap();
        p.add_folder("Drivers", "Gpio").unwrap();
        let outside = std::env::temp_dir().join("vb-outside.c");
        std::fs::write(&outside, "int x;\n").unwrap();
        p.add_file("Drivers/Gpio", &outside).unwrap();
        {
            let cfg = p.active_mut();
            cfg.options.entry("arm-none-eabi-gcc".into()).or_default().insert("cpu".into(), toml::Value::String("cortex-m3".into()));
            cfg.options.entry("linux-gcc".into()).or_default().insert("pic".into(), toml::Value::Boolean(true));
        }
        p.save().unwrap();
        let q = VbProject::load(&dir).unwrap();
        assert_eq!(p.folders, q.folders);
        assert_eq!(p.configs, q.configs);
        assert_eq!(q.project.category, Category::McuArm);
        let text = std::fs::read_to_string(dir.join(PROJECT_FILE)).unwrap();
        assert!(text.contains("[[folder]]"));
        assert!(text.contains("[[config]]"));
        let stored = &q.folders.iter().find(|f| f.name == "Drivers").unwrap().folders[0].files[0];
        assert!(Path::new(stored).is_absolute(), "outside files stay absolute: {stored}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn virtual_folder_edits_do_not_touch_disk() {
        let dir = std::env::temp_dir().join(format!("vb-vfolder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        create_project(&dir, "demo", Category::Linux, "native", None).unwrap();
        let mut p = VbProject::load(&dir).unwrap();
        p.rename_folder("Sources", "App").unwrap();
        p.delete_folder("Headers").unwrap();
        assert!(dir.join("src/main.c").is_file());
        assert!(dir.join("include/app.h").is_file());
        assert_eq!(p.folders.len(), 1);
        assert_eq!(p.folders[0].name, "App");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
