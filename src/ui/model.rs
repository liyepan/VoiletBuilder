//! IDE state and non-UI logic shared by the views.

use crate::debugger::{GdbSession, LocalVar, StackFrame};
use crate::lsp::ClangdClient;
use crate::project::{ProjectKind, TreeEntry, collect_tree_entries};
use crate::terminal::PtyTerminal;
use crate::toolchain::{BuildConfig, CompilerDiagnostic, DetectedToolchain, DiagSeverity};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

pub const THEME_JSON: &str = include_str!("../../theme.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    None,
    NewProject,
    Compilers,
    Settings,
    Substitute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailItem {
    Explorer,
    Search,
    Debug,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomTab {
    Output,
    Problems,
    Terminal,
    DebugConsole,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub path: PathBuf,
    pub text: String,
    pub saved: String,
}

impl Tab {
    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| self.path.display().to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    NewProject,
    NewVirtFolder,
    RenameVirtFolder,
    DeleteVirtFolder,
    RemoveVirtFile,
    AddVirtFileName,
    NewFile,
    NewFolder,
    Rename,
    Delete,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IdeDialog {
    pub kind: DialogKind,
    pub value: String,
    pub template: crate::project::ProjectTemplate,
    pub target: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub path: PathBuf,
    pub line: usize,
    pub text: String,
}

#[derive(Clone, PartialEq)]
pub struct Model {
    pub root: Option<PathBuf>,
    pub kind: ProjectKind,
    pub expanded: HashSet<PathBuf>,
    pub tree: Vec<TreeEntry>,
    pub selected: Option<PathBuf>,
    pub tabs: Vec<Tab>,
    pub active: Option<usize>,
    pub rail: RailItem,
    pub sidebar_open: bool,
    pub bottom_open: bool,
    pub bottom_tab: BottomTab,
    pub dark: bool,
    pub output: String,
    pub debug_console: String,
    pub compiler_diags: Vec<CompilerDiagnostic>,
    pub lsp_diags: HashMap<PathBuf, Vec<CompilerDiagnostic>>,
    pub breakpoints: HashSet<(PathBuf, usize)>,
    pub debug_location: Option<(PathBuf, usize)>,
    pub frames: Vec<StackFrame>,
    pub locals: Vec<LocalVar>,
    pub debugging: bool,
    pub debug_stopped: bool,
    pub building: bool,
    pub running: bool,
    pub toolchain: DetectedToolchain,
    pub config: BuildConfig,
    pub last_binary: Option<PathBuf>,
    pub find_open: bool,
    pub find_query: String,
    pub replace_text: String,
    pub find_status: String,
    pub search_query: String,
    pub search_hits: Vec<SearchHit>,
    pub dialog: Option<IdeDialog>,
    pub status: String,
    pub hover: Option<String>,
    pub cursor: (usize, usize),
    pub editor_epoch: u64,
    pub pending_goto: Option<u32>,
    pub term_started: bool,
    pub term_error: Option<String>,
    pub vb: Option<crate::vbproj::VbProject>,
    pub compilers: crate::compilers::CompilerRegistry,
    pub panel: Panel,
    pub np_name: String,
    pub np_dir: String,
    pub np_category: crate::vbproj::Category,
    pub np_arch: String,
    pub np_compiler: String,
    pub cm_kind: crate::compilers::CompilerType,
    pub cm_path: String,
    pub cm_sysroot: String,
    pub cm_msvc: String,
    pub cm_sdk: String,
    pub cm_mingw: String,
    pub cm_message: String,
    pub selected_folder: Option<String>,
    pub selected_stored: Option<String>,
    pub substitute_then_run: bool,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            root: None,
            kind: ProjectKind::Empty,
            expanded: HashSet::new(),
            tree: Vec::new(),
            selected: None,
            tabs: Vec::new(),
            active: None,
            rail: RailItem::Explorer,
            sidebar_open: true,
            bottom_open: false,
            bottom_tab: BottomTab::Output,
            dark: true,
            output: String::new(),
            debug_console: String::new(),
            compiler_diags: Vec::new(),
            lsp_diags: HashMap::new(),
            breakpoints: HashSet::new(),
            debug_location: None,
            frames: Vec::new(),
            locals: Vec::new(),
            debugging: false,
            debug_stopped: false,
            building: false,
            running: false,
            toolchain: DetectedToolchain::default(),
            config: BuildConfig::default(),
            last_binary: None,
            find_open: false,
            find_query: String::new(),
            replace_text: String::new(),
            find_status: String::new(),
            search_query: String::new(),
            search_hits: Vec::new(),
            dialog: None,
            status: "就绪".into(),
            hover: None,
            cursor: (1, 1),
            editor_epoch: 0,
            pending_goto: None,
            term_started: false,
            term_error: None,
            vb: None,
            compilers: crate::compilers::CompilerRegistry::load(),
            panel: Panel::None,
            np_name: "hello_c".into(),
            np_dir: std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join("VoiletProjects"))
                .unwrap_or_else(|| PathBuf::from("VoiletProjects"))
                .to_string_lossy()
                .to_string(),
            np_category: crate::vbproj::Category::offered_on_host()[0],
            np_arch: crate::vbproj::Category::offered_on_host()[0].arches()[0].into(),
            np_compiler: {
                let reg = crate::compilers::CompilerRegistry::load();
                let cat = crate::vbproj::Category::offered_on_host()[0];
                let allowed = cat.compiler_types();
                reg.compilers
                    .iter()
                    .find(|c| allowed.contains(&c.kind))
                    .map(|c| format!("{}|{}", c.kind.id(), c.version))
                    .unwrap_or_default()
            },
            cm_kind: crate::compilers::CompilerType::LinuxGcc,
            cm_path: String::new(),
            cm_sysroot: String::new(),
            cm_msvc: String::new(),
            cm_sdk: String::new(),
            cm_mingw: String::new(),
            cm_message: String::new(),
            selected_folder: None,
            selected_stored: None,
            substitute_then_run: false,
        }
    }
}

impl Model {
    pub fn active_tab(&self) -> Option<&Tab> {
        self.active.and_then(|i| self.tabs.get(i))
    }

    pub fn refresh_tree(&mut self) {
        if let Some(vb) = &self.vb {
            self.tree = vb.tree_entries(&self.expanded);
            return;
        }
        self.tree = match &self.root {
            Some(root) => collect_tree_entries(root, &self.expanded),
            None => Vec::new(),
        };
    }

    pub fn all_problems(&self) -> Vec<CompilerDiagnostic> {
        let mut out = self.compiler_diags.clone();
        let mut files: Vec<_> = self.lsp_diags.keys().cloned().collect();
        files.sort();
        for f in files {
            for d in &self.lsp_diags[&f] {
                if !out.iter().any(|c| c.file == d.file && c.line == d.line && c.message == d.message) {
                    out.push(d.clone());
                }
            }
        }
        out
    }

    pub fn error_count(&self) -> usize {
        self.all_problems().iter().filter(|d| d.severity == DiagSeverity::Error).count()
    }

    pub fn warning_count(&self) -> usize {
        self.all_problems().iter().filter(|d| d.severity == DiagSeverity::Warning).count()
    }
}

/// Background services that are not comparable, kept beside the model.
#[derive(Default)]
pub struct Services {
    pub clangd: Option<Arc<ClangdClient>>,
    pub gdb: Option<GdbSession>,
    pub term: Option<Arc<PtyTerminal>>,
    pub term_rx: Option<Receiver<Vec<u8>>>,
    pub term_buf: Vec<u8>,
    pub build_rx: Option<Receiver<BuildMsg>>,
    pub build_child: Option<Arc<parking_lot::Mutex<Option<Child>>>>,
    pub run_child: Option<Arc<parking_lot::Mutex<Option<Child>>>>,
}

#[derive(Debug)]
pub enum BuildMsg {
    Line(String),
    Done { ok: bool, label: String },
}

fn pump(reader: impl std::io::Read, tx: mpsc::Sender<BuildMsg>) {
    for line in BufReader::new(reader).lines().map_while(Result::ok) {
        let _ = tx.send(BuildMsg::Line(line));
    }
}

/// Runs a sequence of commands in cwd, streaming merged output lines.
pub fn spawn_steps(
    steps: Vec<(String, Vec<String>)>,
    cwd: PathBuf,
    prepare_dir: Option<PathBuf>,
) -> (Receiver<BuildMsg>, Arc<parking_lot::Mutex<Option<Child>>>) {
    let (tx, rx) = mpsc::channel();
    let holder: Arc<parking_lot::Mutex<Option<Child>>> = Arc::new(parking_lot::Mutex::new(None));
    let holder2 = holder.clone();
    std::thread::spawn(move || {
        if let Some(dir) = prepare_dir {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut ok = true;
        for (program, args) in steps {
            let _ = tx.send(BuildMsg::Line(format!("$ {program} {args}", program = program, args = args.join(" "))));
            let mut command = Command::new(&program);
            crate::buildsys::hide_console(&mut command);
            let child = command
                .args(&args)
                .current_dir(&cwd)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn();
            let mut child = match child {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(BuildMsg::Line(format!("无法启动 {program}: {e}")));
                    ok = false;
                    break;
                }
            };
            let stdout = child.stdout.take();
            let stderr = child.stderr.take();
            *holder2.lock() = Some(child);
            let tx_err = tx.clone();
            let err_thread = stderr.map(|s| std::thread::spawn(move || pump(s, tx_err)));
            if let Some(s) = stdout {
                pump(s, tx.clone());
            }
            if let Some(t) = err_thread {
                let _ = t.join();
            }
            let status = holder2.lock().as_mut().map(|c| c.wait());
            *holder2.lock() = None;
            match status {
                Some(Ok(st)) if st.success() => {}
                Some(Ok(st)) => {
                    let code = st.code().map(|c| c.to_string()).unwrap_or_else(|| "signal".into());
                    let _ = tx.send(BuildMsg::Line(format!("退出码: {code}")));
                    ok = false;
                    break;
                }
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        let _ = tx.send(BuildMsg::Done { ok, label: "构建".into() });
    });
    (rx, holder)
}

/// Runs a built program, streaming its output.
pub fn spawn_program(
    program: PathBuf,
    args: Vec<String>,
    cwd: PathBuf,
) -> (Receiver<BuildMsg>, Arc<parking_lot::Mutex<Option<Child>>>) {
    let (tx, rx) = mpsc::channel();
    let holder: Arc<parking_lot::Mutex<Option<Child>>> = Arc::new(parking_lot::Mutex::new(None));
    let holder2 = holder.clone();
    std::thread::spawn(move || {
        let _ = tx.send(BuildMsg::Line(format!("$ {pd} {args}", pd = program.display(), args = args.join(" "))));
        let child = Command::new(&program)
            .args(&args)
            .current_dir(&cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(BuildMsg::Line(format!("无法运行 {pd}: {e}", pd = program.display())));
                let _ = tx.send(BuildMsg::Done { ok: false, label: "运行".into() });
                return;
            }
        };
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        *holder2.lock() = Some(child);
        let tx_err = tx.clone();
        let err_thread = stderr.map(|s| std::thread::spawn(move || pump(s, tx_err)));
        if let Some(s) = stdout {
            pump(s, tx.clone());
        }
        if let Some(t) = err_thread {
            let _ = t.join();
        }
        let status = holder2.lock().as_mut().map(|c| c.wait());
        *holder2.lock() = None;
        let ok = matches!(status, Some(Ok(st)) if st.success());
        if let Some(Ok(st)) = status {
            let code = st.code().map(|c| c.to_string()).unwrap_or_else(|| "signal".into());
            let _ = tx.send(BuildMsg::Line(format!("[程序结束，退出码 {code}]")));
        }
        let _ = tx.send(BuildMsg::Done { ok, label: "运行".into() });
    });
    (rx, holder)
}

pub fn kill_holder(holder: &Arc<parking_lot::Mutex<Option<Child>>>) {
    if let Some(child) = holder.lock().as_mut() {
        let _ = child.kill();
    }
}

fn is_text_file(p: &Path) -> bool {
    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if matches!(name.as_str(), "makefile" | "gnumakefile" | "cmakelists.txt") {
        return true;
    }
    matches!(
        p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref(),
        Some("c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "hh" | "cmake" | "mk" | "txt" | "md" | "json" | "sh")
    )
}

/// Case-insensitive plain text search across project files.
pub fn search_project(root: &Path, query: &str, limit: usize) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    if query.trim().is_empty() {
        return hits;
    }
    let needle = query.to_lowercase();
    let mut stack = vec![root.to_path_buf()];
    let mut files = Vec::new();
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if !matches!(name.as_str(), ".git" | "build" | "target" | "node_modules" | ".cache") {
                    stack.push(p);
                }
            } else if is_text_file(&p) {
                files.push(p);
            }
        }
    }
    files.sort();
    for f in files {
        let Ok(content) = std::fs::read_to_string(&f) else { continue };
        for (i, line) in content.lines().enumerate() {
            if line.to_lowercase().contains(&needle) {
                hits.push(SearchHit {
                    path: f.clone(),
                    line: i + 1,
                    text: line.trim().chars().take(160).collect(),
                });
                if hits.len() >= limit {
                    return hits;
                }
            }
        }
    }
    hits
}

/// Count of matches of query in text (case-insensitive).
pub fn count_matches(text: &str, query: &str) -> usize {
    if query.is_empty() {
        return 0;
    }
    text.to_lowercase().matches(&query.to_lowercase()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_dirty_tracks_saved_text() {
        let mut t = Tab { path: "a/main.c".into(), text: "int".into(), saved: "int".into() };
        assert!(!t.dirty());
        t.text.push_str(" x");
        assert!(t.dirty());
        assert_eq!(t.name(), "main.c");
    }

    #[test]
    fn search_finds_lines_case_insensitively() {
        let base = std::env::temp_dir().join(format!("vb_search_{pid}", pid = std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("src")).unwrap();
        std::fs::write(base.join("src/main.c"), "int main(void) {\n  printf(\"Hi\");\n}\n").unwrap();
        let hits = search_project(&base, "PRINTF", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, 2);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn count_matches_is_case_insensitive() {
        assert_eq!(count_matches("Foo foo FOO", "foo"), 3);
        assert_eq!(count_matches("abc", ""), 0);
    }
}
