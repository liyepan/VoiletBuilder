pub mod bottom_panels;
pub mod debug_panel;
pub mod editor_panel;
pub mod explorer_panel;

use crate::debugger::{DebugEvent, GdbSession, LocalVar, StackFrame};
use crate::lsp::{ClangdClient, ClangdEditorProvider};
use crate::project::{
    ProjectKind, ProjectTemplate, TreeEntry, collect_tree_entries, create_file, create_folder,
    create_project_template, delete_entry, detect_project_kind, language_for_path, rename_entry,
};
use crate::terminal::PtyTerminal;
use crate::theme::{M3ButtonKind, M3Palette, apply_m3_theme, m3_badge, m3_button, m3_segment};
use crate::toolchain::{
    BuildConfig, BuildMode, CompilerDiagnostic, DetectedToolchain, DiagSeverity,
    parse_diagnostic_line, plan_build, plan_clean,
};
use gpui_kit::component::dock::{DockArea, DockLayout, DockPlacement, DockSkin};
use gpui_kit::component::input::{
    EditorState, InputEvent, LineDecoration, LineDecorationCollection, LineDecorationProvider,
    Position,
};
use gpui_kit::component::theme::ThemeMode;
use gpui_kit::prelude::*;
use gpui_kit::*;
use parking_lot::Mutex;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

actions!(
    voilet_ide,
    [
        SaveFile,
        SaveAllFiles,
        BuildProject,
        BuildAndRun,
        RunProject,
        CleanProject,
        StopProcess,
        ToggleBreakpoint,
        DebugStart,
        DebugContinue,
        DebugStepOver,
        DebugStepInto,
        DebugStepOut,
        DebugPause,
        DebugStop,
        OpenFolder,
        NewFileAction,
        ToggleTheme,
    ]
);

pub fn register_keybindings(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-s", SaveFile, None),
        KeyBinding::new("ctrl-shift-s", SaveAllFiles, None),
        KeyBinding::new("ctrl-b", BuildProject, None),
        KeyBinding::new("f7", BuildProject, None),
        KeyBinding::new("f5", BuildAndRun, None),
        KeyBinding::new("f9", ToggleBreakpoint, None),
        KeyBinding::new("f10", DebugStepOver, None),
        KeyBinding::new("f11", DebugStepInto, None),
        KeyBinding::new("shift-f11", DebugStepOut, None),
        KeyBinding::new("ctrl-o", OpenFolder, None),
    ]);
}

#[derive(Debug, Clone)]
pub struct OutputLine {
    pub text: String,
    pub diagnostic: Option<CompilerDiagnostic>,
    pub is_error: bool,
}

pub struct OpenTab {
    pub path: PathBuf,
    pub title: String,
    pub language: &'static str,
    pub dirty: bool,
    pub editor: Entity<EditorState>,
    pub _decorations: LineDecorationCollection,
    pub _subscription: Subscription,
}

#[derive(Default)]
pub struct DebugVisuals {
    pub breakpoints: HashMap<PathBuf, BTreeSet<usize>>,
    pub active_stop: Option<(PathBuf, usize)>,
}

struct EditorDebugLineProvider {
    file_path: PathBuf,
    visuals: Arc<Mutex<DebugVisuals>>,
}

impl LineDecorationProvider for EditorDebugLineProvider {
    fn line_decorations(&self, rows: Range<usize>, _cx: &App) -> Vec<LineDecoration> {
        let vis = self.visuals.lock();
        let mut out = Vec::new();
        let bps = vis.breakpoints.get(&self.file_path);
        let active_line = vis
            .active_stop
            .as_ref()
            .and_then(|(p, l)| if p == &self.file_path { Some(*l) } else { None });

        for row in rows {
            let line_1based = row + 1;
            let has_bp = bps.is_some_and(|s| s.contains(&line_1based));
            let is_active = active_line == Some(line_1based);
            if has_bp || is_active {
                let mut deco = LineDecoration::new(row);
                if has_bp {
                    deco = deco.with_gutter_icon("icons/circle-dot.svg", hsla(0.0, 0.85, 0.62, 1.0));
                }
                if is_active {
                    deco = deco.with_background(hsla(0.13, 0.90, 0.52, 0.24));
                }
                out.push(deco);
            }
        }
        out
    }

    fn has_gutter_icons(&self) -> bool {
        true
    }
}

pub struct IdeState {
    pub workspace_root: Option<PathBuf>,
    pub project_kind: ProjectKind,
    pub expanded_dirs: HashSet<PathBuf>,
    pub tree_entries: Vec<TreeEntry>,
    pub selected_tree_path: Option<PathBuf>,

    pub tabs: Vec<OpenTab>,
    pub active_tab: Option<usize>,

    pub toolchain: DetectedToolchain,
    pub build_config: BuildConfig,
    pub build_output: Arc<Mutex<Vec<OutputLine>>>,
    pub build_running: Arc<AtomicBool>,
    pub running_child: Arc<Mutex<Option<Child>>>,
    pub compiler_diagnostics: Arc<Mutex<Vec<CompilerDiagnostic>>>,

    pub lsp: Option<Arc<ClangdClient>>,
    pub lsp_status: String,
    pub lsp_connected: bool,
    pub last_lsp_diag_rev: i64,

    pub debug_visuals: Arc<Mutex<DebugVisuals>>,
    pub gdb: Option<GdbSession>,
    pub debug_running: bool,
    pub debug_status: String,
    pub stack_frames: Vec<StackFrame>,
    pub local_vars: Vec<LocalVar>,
    pub gdb_console: Vec<String>,

    pub terminal: Option<Arc<PtyTerminal>>,
    pub last_term_rev: u64,

    pub status_message: String,
    pub is_dark: bool,
}

impl IdeState {
    pub fn palette(&self) -> M3Palette {
        M3Palette::for_mode(self.is_dark)
    }

    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let toolchain = DetectedToolchain::detect();
        let lsp_status = if toolchain.clangd.is_some() {
            "clangd 就绪（待打开目录）".to_string()
        } else {
            "未安装 clangd（高亮模式）".to_string()
        };

        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let terminal = PtyTerminal::spawn(&cwd).ok().map(Arc::new);

        let mut state = Self {
            workspace_root: None,
            project_kind: ProjectKind::Empty,
            expanded_dirs: HashSet::new(),
            tree_entries: Vec::new(),
            selected_tree_path: None,
            tabs: Vec::new(),
            active_tab: None,
            toolchain,
            build_config: BuildConfig::default(),
            build_output: Arc::new(Mutex::new(Vec::new())),
            build_running: Arc::new(AtomicBool::new(false)),
            running_child: Arc::new(Mutex::new(None)),
            compiler_diagnostics: Arc::new(Mutex::new(Vec::new())),
            lsp: None,
            lsp_status,
            lsp_connected: false,
            last_lsp_diag_rev: 0,
            debug_visuals: Arc::new(Mutex::new(DebugVisuals::default())),
            gdb: None,
            debug_running: false,
            debug_status: "未启动调试".to_string(),
            stack_frames: Vec::new(),
            local_vars: Vec::new(),
            gdb_console: Vec::new(),
            terminal,
            last_term_rev: 0,
            status_message: "欢迎使用 VoiletBuilder — 打开目录或新建 C 项目开始开发".to_string(),
            is_dark: true,
        };

        cx.spawn_in(window, async move |this, cx| {
            loop {
                smol::Timer::after(Duration::from_millis(80)).await;
                let keep_going = this.update_in(cx, |state, window, cx| {
                    state.poll_background(window, cx);
                });
                if keep_going.is_err() {
                    break;
                }
            }
        })
        .detach();

        if let Some(arg) = std::env::args().nth(1) {
            let p = PathBuf::from(arg);
            if p.is_dir() {
                state.open_workspace(p, window, cx);
            } else if p.is_file() {
                if let Some(parent) = p.parent() {
                    state.open_workspace(parent.to_path_buf(), window, cx);
                }
                state.open_file(&p, window, cx);
            }
        }

        state
    }

    fn poll_background(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut changed = false;

        if let Some(term) = &self.terminal {
            let rev = term.revision.load(Ordering::Relaxed);
            if rev != self.last_term_rev {
                self.last_term_rev = rev;
                changed = true;
            }
        }

        if let Some(lsp) = &self.lsp {
            let rev = lsp.diag_revision.load(Ordering::Relaxed);
            if rev != self.last_lsp_diag_rev {
                self.last_lsp_diag_rev = rev;
                self.sync_editor_diagnostics(cx);
                changed = true;
            }
        }

        if let Some(gdb) = &self.gdb {
            let events = gdb.drain_events();
            let mut should_refresh = false;
            let mut stopped_loc: Option<(PathBuf, usize)> = None;
            let mut exited = false;
            for ev in events {
                changed = true;
                match ev {
                    DebugEvent::Running => {
                        self.debug_running = true;
                        self.debug_status = "调试运行中...".to_string();
                        self.debug_visuals.lock().active_stop = None;
                    }
                    DebugEvent::Stopped { file, line, reason } => {
                        self.debug_running = false;
                        self.debug_status = format!("已暂停 ({reason})");
                        if let (Some(f), Some(l)) = (file, line) {
                            self.debug_visuals.lock().active_stop = Some((f.clone(), l));
                            stopped_loc = Some((f, l));
                        }
                        should_refresh = true;
                    }
                    DebugEvent::StackFrames(frames) => {
                        self.stack_frames = frames;
                    }
                    DebugEvent::Locals(vars) => {
                        self.local_vars = vars;
                    }
                    DebugEvent::Console(msg) => {
                        for l in msg.lines() {
                            self.gdb_console.push(l.to_string());
                        }
                        if self.gdb_console.len() > 500 {
                            let drain = self.gdb_console.len() - 500;
                            self.gdb_console.drain(..drain);
                        }
                    }
                    DebugEvent::Exited(msg) => {
                        self.debug_running = false;
                        self.debug_status = msg.clone();
                        self.gdb_console.push(msg);
                        self.debug_visuals.lock().active_stop = None;
                        self.stack_frames.clear();
                        self.local_vars.clear();
                        exited = true;
                    }
                }
            }
            if should_refresh {
                let _ = gdb.refresh_state();
            }
            if exited {
                self.gdb = None;
            }
            if let Some((f, l)) = stopped_loc {
                self.jump_to_location(&f, l, 1, window, cx);
            }
        }

        if self.build_running.load(Ordering::Relaxed) {
            changed = true;
        }

        if changed {
            cx.notify();
        }
    }

    pub fn open_workspace(&mut self, root: PathBuf, _window: &mut Window, cx: &mut Context<Self>) {
        self.workspace_root = Some(root.clone());
        self.project_kind = detect_project_kind(&root);
        self.expanded_dirs.clear();
        self.expanded_dirs.insert(root.clone());
        let src_dir = root.join("src");
        if src_dir.is_dir() {
            self.expanded_dirs.insert(src_dir);
        }
        let inc_dir = root.join("include");
        if inc_dir.is_dir() {
            self.expanded_dirs.insert(inc_dir);
        }
        self.refresh_tree();

        if let Some(old) = self.lsp.take() {
            old.shutdown();
        }
        self.lsp_connected = false;
        if let Some(clangd_bin) = self.toolchain.clangd.clone() {
            match ClangdClient::start(&clangd_bin, &root) {
                Ok(client) => {
                    self.lsp = Some(client);
                    self.lsp_status = "clangd 已连接".to_string();
                    self.lsp_connected = true;
                }
                Err(err) => {
                    self.lsp_status = format!("clangd 启动失败: {err}");
                }
            }
        }

        if let Ok(term) = PtyTerminal::spawn(&root) {
            self.terminal = Some(Arc::new(term));
            self.last_term_rev = 0;
        }

        self.status_message = format!(
            "已打开工作区: {} ({})",
            root.display(),
            self.project_kind.label()
        );
        cx.notify();
    }

    pub fn restart_terminal(&mut self, cx: &mut Context<Self>) {
        let cwd = self
            .workspace_root
            .clone()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        match PtyTerminal::spawn(&cwd) {
            Ok(term) => {
                self.terminal = Some(Arc::new(term));
                self.last_term_rev = 0;
                self.status_message = format!("终端已重启 ({})", cwd.display());
            }
            Err(err) => {
                self.status_message = format!("重启终端失败: {err}");
            }
        }
        cx.notify();
    }

    pub fn create_new_project(
        &mut self,
        dir: PathBuf,
        template: ProjectTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match create_project_template(&dir, template) {
            Ok(primary_file) => {
                self.open_workspace(dir, window, cx);
                self.open_file(&primary_file, window, cx);
                self.status_message = format!("已创建 {} 并打开主文件", template.label());
            }
            Err(err) => {
                self.status_message = format!("创建项目失败: {err}");
            }
        }
        cx.notify();
    }

    pub fn refresh_tree(&mut self) {
        if let Some(root) = &self.workspace_root {
            self.project_kind = detect_project_kind(root);
            self.tree_entries = collect_tree_entries(root, &self.expanded_dirs);
        } else {
            self.tree_entries.clear();
        }
    }

    pub fn toggle_dir(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.expanded_dirs.contains(path) {
            self.expanded_dirs.remove(path);
        } else {
            self.expanded_dirs.insert(path.to_path_buf());
        }
        self.refresh_tree();
        cx.notify();
    }

    pub fn open_file(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(idx) = self.tabs.iter().position(|t| t.path == path) {
            self.active_tab = Some(idx);
            cx.notify();
            return;
        }

        let content = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(err) => {
                self.status_message = format!("读取文件失败: {err}");
                cx.notify();
                return;
            }
        };

        let lang = language_for_path(path);
        let title = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("untitled")
            .to_string();

        let lsp_opt = self.lsp.clone();
        let file_path = path.to_path_buf();
        let visuals = self.debug_visuals.clone();

        if let Some(lsp) = &lsp_opt {
            lsp.did_open(&file_path, lang, &content);
        }

        let editor = cx.new(|cx| {
            let mut st = EditorState::new(window, cx)
                .language(lang)
                .line_number(true)
                .folding(true)
                .searchable(true)
                .soft_wrap(false)
                .default_value(content);

            if let Some(lsp) = lsp_opt {
                let provider = Rc::new(ClangdEditorProvider::new(lsp, file_path.clone()));
                st.lsp_mut().completion_provider = Some(provider.clone());
                st.lsp_mut().hover_provider = Some(provider.clone());
                st.lsp_mut().definition_provider = Some(provider);
            }
            st
        });

        let decorations = editor.update(cx, |st, cx| {
            st.create_line_decorations_collection(
                Rc::new(EditorDebugLineProvider {
                    file_path: file_path.clone(),
                    visuals,
                }),
                cx,
            )
        });

        let sub_path = file_path.clone();
        let subscription = cx.subscribe(&editor, move |this, ed, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(tab) = this.tabs.iter_mut().find(|t| t.path == sub_path) {
                    tab.dirty = true;
                }
                if let Some(lsp) = &this.lsp {
                    let text = ed.read(cx).value().to_string();
                    lsp.did_change(&sub_path, &text);
                }
                cx.notify();
            }
        });

        self.tabs.push(OpenTab {
            path: file_path,
            title,
            language: lang,
            dirty: false,
            editor,
            _decorations: decorations,
            _subscription: subscription,
        });
        self.active_tab = Some(self.tabs.len() - 1);
        self.sync_editor_diagnostics(cx);
        self.status_message = format!("已打开: {}", path.display());
        cx.notify();
    }

    pub fn close_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.tabs.len() {
            return;
        }
        let removed = self.tabs.remove(index);
        if let Some(lsp) = &self.lsp {
            lsp.did_close(&removed.path);
        }
        if self.tabs.is_empty() {
            self.active_tab = None;
        } else if let Some(active) = self.active_tab {
            if active >= self.tabs.len() {
                self.active_tab = Some(self.tabs.len() - 1);
            } else if active > index {
                self.active_tab = Some(active - 1);
            }
        }
        self.status_message = format!("已关闭标签: {}", removed.title);
        cx.notify();
    }

    pub fn save_active_file(&mut self, cx: &mut Context<Self>) {
        let Some(idx) = self.active_tab else {
            self.status_message = "当前没有打开的文件可保存".to_string();
            cx.notify();
            return;
        };
        self.save_tab(idx, cx);
    }

    pub fn save_all_files(&mut self, cx: &mut Context<Self>) {
        let mut saved = 0usize;
        for idx in 0..self.tabs.len() {
            if self.tabs[idx].dirty {
                self.save_tab(idx, cx);
                saved += 1;
            }
        }
        if saved > 0 {
            self.status_message = format!("已保存 {saved} 个文件");
            cx.notify();
        }
    }

    fn save_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(idx) else { return };
        let path = tab.path.clone();
        let content = tab.editor.read(cx).value().to_string();
        match std::fs::write(&path, &content) {
            Ok(()) => {
                if let Some(tab) = self.tabs.get_mut(idx) {
                    tab.dirty = false;
                }
                if let Some(lsp) = &self.lsp {
                    lsp.did_save(&path);
                }
                self.status_message = format!("已保存: {}", path.display());
            }
            Err(err) => {
                self.status_message = format!("保存失败: {err}");
            }
        }
        cx.notify();
    }

    pub fn jump_to_location(
        &mut self,
        file: &Path,
        line_1based: usize,
        col_1based: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if file.is_file() {
            self.open_file(file, window, cx);
            if let Some(idx) = self.active_tab {
                if let Some(tab) = self.tabs.get(idx) {
                    let pos = Position {
                        line: line_1based.saturating_sub(1) as u32,
                        character: col_1based.saturating_sub(1) as u32,
                    };
                    tab.editor.update(cx, |st, cx| {
                        st.set_cursor_position(pos, window, cx);
                        st.focus(window, cx);
                    });
                }
            }
        }
    }

    pub fn toggle_breakpoint_at_cursor(&mut self, cx: &mut Context<Self>) {
        let Some(idx) = self.active_tab else {
            self.status_message = "请先打开一个 C 源文件再设置断点".to_string();
            cx.notify();
            return;
        };
        let Some(tab) = self.tabs.get(idx) else { return };
        let line = tab.editor.read(cx).cursor_position().line as usize + 1;
        let path = tab.path.clone();
        self.toggle_breakpoint(&path, line, cx);
    }

    pub fn toggle_breakpoint(&mut self, path: &Path, line_1based: usize, cx: &mut Context<Self>) {
        let added = {
            let mut vis = self.debug_visuals.lock();
            let set = vis.breakpoints.entry(path.to_path_buf()).or_default();
            if set.contains(&line_1based) {
                set.remove(&line_1based);
                false
            } else {
                set.insert(line_1based);
                true
            }
        };
        if added {
            if let Some(gdb) = &self.gdb {
                let _ = gdb.insert_breakpoint(path, line_1based);
            }
            self.status_message = format!("已添加断点: {}:{}", path.display(), line_1based);
        } else {
            self.status_message = format!("已移除断点: {}:{}", path.display(), line_1based);
        }
        cx.notify();
    }

    pub fn all_breakpoints(&self) -> Vec<(PathBuf, usize)> {
        let vis = self.debug_visuals.lock();
        let mut out = Vec::new();
        for (path, lines) in &vis.breakpoints {
            for &line in lines {
                out.push((path.clone(), line));
            }
        }
        out
    }

    pub fn all_diagnostics(&self) -> Vec<CompilerDiagnostic> {
        let mut out = self.compiler_diagnostics.lock().clone();
        if let Some(lsp) = &self.lsp {
            for list in lsp.diagnostics.lock().values() {
                out.extend(list.iter().cloned());
            }
        }
        out
    }

    fn sync_editor_diagnostics(&mut self, cx: &mut Context<Self>) {
        let all = self.all_diagnostics();
        for tab in &self.tabs {
            let file_diags: Vec<&CompilerDiagnostic> =
                all.iter().filter(|d| d.file == tab.path).collect();
            tab.editor.update(cx, |st, cx| {
                if let Some(set) = st.diagnostics_mut() {
                    set.clear();
                    for d in file_diags {
                        let line0 = d.line.saturating_sub(1) as u32;
                        let col0 = d.column.saturating_sub(1) as u32;
                        let start = Position::new(line0, col0);
                        let end = Position::new(line0, col0 + 1);
                        let sev = match d.severity {
                            DiagSeverity::Error => lsp_types::DiagnosticSeverity::ERROR,
                            DiagSeverity::Warning => lsp_types::DiagnosticSeverity::WARNING,
                            DiagSeverity::Note => lsp_types::DiagnosticSeverity::INFORMATION,
                        };
                        let diag = gpui_kit::component::highlighter::Diagnostic::new(
                            start..end,
                            d.message.clone(),
                        )
                        .with_severity(sev)
                        .with_source(d.source.clone());
                        set.push(diag);
                    }
                    cx.notify();
                }
            });
        }
    }

    pub fn start_build(&mut self, run_after: bool, cx: &mut Context<Self>) {
        self.save_all_files(cx);
        let Some(root) = self.workspace_root.clone() else {
            self.status_message = "请先点击「打开目录」或新建一个 C 项目".to_string();
            cx.notify();
            return;
        };

        if self.build_running.load(Ordering::Relaxed) {
            self.status_message = "已有构建或运行任务正在执行，可点击「停止」中止".to_string();
            cx.notify();
            return;
        }

        let active_file = self
            .active_tab
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.path.clone());
        let plan = plan_build(
            &root,
            self.project_kind,
            active_file.as_deref(),
            &self.build_config,
            &self.toolchain,
        );
        let run_args: Vec<String> = self
            .build_config
            .run_args
            .split_whitespace()
            .map(String::from)
            .collect();

        let output = self.build_output.clone();
        let running = self.build_running.clone();
        let child_slot = self.running_child.clone();
        let comp_diags = self.compiler_diagnostics.clone();

        output.lock().clear();
        comp_diags.lock().clear();
        running.store(true, Ordering::Relaxed);
        self.status_message = if run_after {
            "正在构建并准备运行...".to_string()
        } else {
            "正在构建项目...".to_string()
        };

        thread::spawn(move || {
            if let Some(parent) = plan.output_binary.parent() {
                let _ = std::fs::create_dir_all(parent);
            }

            let mut build_ok = true;
            for (program, args) in &plan.steps {
                output.lock().push(OutputLine {
                    text: format!("$ {} {}", program, args.join(" ")),
                    diagnostic: None,
                    is_error: false,
                });

                let spawn_res = Command::new(program)
                    .args(args)
                    .current_dir(&plan.working_dir)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn();

                match spawn_res {
                    Ok(mut child) => {
                        let stdout = child.stdout.take();
                        let stderr = child.stderr.take();
                        *child_slot.lock() = Some(child);

                        let out_c = output.clone();
                        let root_c = root.clone();
                        let diags_c = comp_diags.clone();
                        let t_out = thread::spawn(move || {
                            if let Some(s) = stdout {
                                for line in BufReader::new(s).lines().map_while(Result::ok) {
                                    let diag = parse_diagnostic_line(&line, &root_c);
                                    if let Some(d) = &diag {
                                        diags_c.lock().push(d.clone());
                                    }
                                    out_c.lock().push(OutputLine {
                                        text: line,
                                        diagnostic: diag,
                                        is_error: false,
                                    });
                                }
                            }
                        });

                        let out_e = output.clone();
                        let root_e = root.clone();
                        let diags_e = comp_diags.clone();
                        let t_err = thread::spawn(move || {
                            if let Some(s) = stderr {
                                for line in BufReader::new(s).lines().map_while(Result::ok) {
                                    let diag = parse_diagnostic_line(&line, &root_e);
                                    let is_err = diag
                                        .as_ref()
                                        .is_some_and(|d| d.severity == DiagSeverity::Error);
                                    if let Some(d) = &diag {
                                        diags_e.lock().push(d.clone());
                                    }
                                    out_e.lock().push(OutputLine {
                                        text: line,
                                        diagnostic: diag,
                                        is_error: is_err,
                                    });
                                }
                            }
                        });

                        let _ = t_out.join();
                        let _ = t_err.join();

                        let status = child_slot.lock().take().and_then(|mut c| c.wait().ok());
                        let code = status.and_then(|s| s.code()).unwrap_or(-1);
                        if code != 0 {
                            build_ok = false;
                            output.lock().push(OutputLine {
                                text: format!("[构建失败，退出码: {code}]"),
                                diagnostic: None,
                                is_error: true,
                            });
                            break;
                        }
                    }
                    Err(err) => {
                        build_ok = false;
                        output.lock().push(OutputLine {
                            text: format!("[无法执行 {program}: {err}]"),
                            diagnostic: None,
                            is_error: true,
                        });
                        break;
                    }
                }
            }

            if build_ok {
                output.lock().push(OutputLine {
                    text: format!("[构建成功] 产物: {}", plan.output_binary.display()),
                    diagnostic: None,
                    is_error: false,
                });

                if run_after {
                    output.lock().push(OutputLine {
                        text: format!(
                            "$ {} {}",
                            plan.output_binary.display(),
                            run_args.join(" ")
                        ),
                        diagnostic: None,
                        is_error: false,
                    });
                    match Command::new(&plan.output_binary)
                        .args(&run_args)
                        .current_dir(&plan.working_dir)
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .spawn()
                    {
                        Ok(mut child) => {
                            let stdout = child.stdout.take();
                            let stderr = child.stderr.take();
                            *child_slot.lock() = Some(child);

                            let out_c = output.clone();
                            let t_out = thread::spawn(move || {
                                if let Some(s) = stdout {
                                    for line in BufReader::new(s).lines().map_while(Result::ok) {
                                        out_c.lock().push(OutputLine {
                                            text: line,
                                            diagnostic: None,
                                            is_error: false,
                                        });
                                    }
                                }
                            });
                            let out_e = output.clone();
                            let t_err = thread::spawn(move || {
                                if let Some(s) = stderr {
                                    for line in BufReader::new(s).lines().map_while(Result::ok) {
                                        out_e.lock().push(OutputLine {
                                            text: line,
                                            diagnostic: None,
                                            is_error: true,
                                        });
                                    }
                                }
                            });
                            let _ = t_out.join();
                            let _ = t_err.join();
                            let code = child_slot
                                .lock()
                                .take()
                                .and_then(|mut c| c.wait().ok())
                                .and_then(|s| s.code())
                                .unwrap_or(-1);
                            output.lock().push(OutputLine {
                                text: format!("[程序退出，退出码: {code}]"),
                                diagnostic: None,
                                is_error: code != 0,
                            });
                        }
                        Err(err) => {
                            output.lock().push(OutputLine {
                                text: format!("[运行失败: {err}]"),
                                diagnostic: None,
                                is_error: true,
                            });
                        }
                    }
                }
            }

            running.store(false, Ordering::Relaxed);
        });

        cx.notify();
    }

    pub fn run_only(&mut self, cx: &mut Context<Self>) {
        self.start_build(true, cx);
    }

    pub fn clean_project(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.workspace_root.clone() else {
            self.status_message = "请先打开一个项目目录".to_string();
            cx.notify();
            return;
        };
        let (prog, args) = plan_clean(&root, self.project_kind, &self.toolchain);
        let output = self.build_output.clone();
        output.lock().push(OutputLine {
            text: format!("$ {} {}", prog, args.join(" ")),
            diagnostic: None,
            is_error: false,
        });
        match Command::new(&prog).args(&args).current_dir(&root).output() {
            Ok(res) => {
                let text = format!("[清理完成，退出码: {}]", res.status.code().unwrap_or(-1));
                output.lock().push(OutputLine {
                    text,
                    diagnostic: None,
                    is_error: !res.status.success(),
                });
                self.status_message = "清理完成".to_string();
            }
            Err(err) => {
                output.lock().push(OutputLine {
                    text: format!("[清理失败: {err}]"),
                    diagnostic: None,
                    is_error: true,
                });
            }
        }
        self.refresh_tree();
        cx.notify();
    }

    pub fn stop_running(&mut self, cx: &mut Context<Self>) {
        if let Some(mut child) = self.running_child.lock().take() {
            let _ = child.kill();
            self.build_output.lock().push(OutputLine {
                text: "[已手动停止进程]".to_string(),
                diagnostic: None,
                is_error: true,
            });
        }
        self.build_running.store(false, Ordering::Relaxed);
        self.status_message = "已停止当前任务".to_string();
        cx.notify();
    }

    pub fn start_debug(&mut self, cx: &mut Context<Self>) {
        let Some(gdb_bin) = self.toolchain.gdb.clone() else {
            self.debug_status = "未检测到 gdb".to_string();
            self.status_message = "未检测到 gdb，请先安装 gdb".to_string();
            self.gdb_console
                .push("未检测到 gdb，请先通过系统包管理器安装 gdb。".to_string());
            cx.notify();
            return;
        };
        let Some(root) = self.workspace_root.clone() else {
            self.debug_status = "请先打开 C 项目".to_string();
            self.status_message = "请先打开一个 C 项目再启动调试".to_string();
            cx.notify();
            return;
        };
        let active_file = self
            .active_tab
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.path.clone());
        let plan = plan_build(
            &root,
            self.project_kind,
            active_file.as_deref(),
            &self.build_config,
            &self.toolchain,
        );
        if !plan.output_binary.is_file() {
            self.debug_status = "未找到可执行文件，请先构建".to_string();
            self.status_message = format!(
                "未找到 {}，请先点击「构建 (F7)」",
                plan.output_binary.display()
            );
            cx.notify();
            return;
        }

        if let Some(old) = self.gdb.take() {
            old.stop();
        }
        self.gdb_console.clear();
        self.stack_frames.clear();
        self.local_vars.clear();

        let bps = self.all_breakpoints();
        match GdbSession::start(&gdb_bin, &plan.output_binary, &root, &bps) {
            Ok(session) => {
                self.gdb = Some(session);
                self.debug_running = true;
                self.debug_status = "GDB 已启动".to_string();
                self.status_message = "GDB 调试会话已启动".to_string();
            }
            Err(err) => {
                self.debug_status = format!("启动 GDB 失败: {err}");
                self.status_message = format!("启动 GDB 失败: {err}");
                self.gdb_console.push(format!("{err}"));
            }
        }
        cx.notify();
    }

    pub fn debug_stop(&mut self, cx: &mut Context<Self>) {
        if let Some(gdb) = self.gdb.take() {
            gdb.stop();
        }
        self.debug_running = false;
        self.debug_status = "调试已停止".to_string();
        self.status_message = "GDB 调试已停止".to_string();
        self.debug_visuals.lock().active_stop = None;
        self.stack_frames.clear();
        self.local_vars.clear();
        cx.notify();
    }

    pub fn create_file_in_workspace(
        &mut self,
        rel_name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.workspace_root.clone() else {
            self.status_message = "请先打开工作区目录".to_string();
            cx.notify();
            return;
        };
        let base = self
            .selected_tree_path
            .as_ref()
            .map(|p| {
                if p.is_dir() {
                    p.clone()
                } else {
                    p.parent().unwrap_or(&root).to_path_buf()
                }
            })
            .unwrap_or(root);
        let target = base.join(rel_name.trim());
        match create_file(&target) {
            Ok(()) => {
                self.refresh_tree();
                self.open_file(&target, window, cx);
                self.status_message = format!("已新建文件: {}", target.display());
            }
            Err(err) => {
                self.status_message = format!("新建文件失败: {err}");
            }
        }
        cx.notify();
    }

    pub fn create_folder_in_workspace(&mut self, rel_name: &str, cx: &mut Context<Self>) {
        let Some(root) = self.workspace_root.clone() else {
            self.status_message = "请先打开工作区目录".to_string();
            cx.notify();
            return;
        };
        let base = self
            .selected_tree_path
            .as_ref()
            .map(|p| {
                if p.is_dir() {
                    p.clone()
                } else {
                    p.parent().unwrap_or(&root).to_path_buf()
                }
            })
            .unwrap_or(root);
        let target = base.join(rel_name.trim());
        match create_folder(&target) {
            Ok(()) => {
                self.expanded_dirs.insert(target.clone());
                self.refresh_tree();
                self.status_message = format!("已新建目录: {}", target.display());
            }
            Err(err) => {
                self.status_message = format!("新建目录失败: {err}");
            }
        }
        cx.notify();
    }

    pub fn rename_selected(&mut self, new_name: &str, cx: &mut Context<Self>) {
        let Some(from) = self.selected_tree_path.clone() else {
            self.status_message = "请先在文件树中选中要重命名的项".to_string();
            cx.notify();
            return;
        };
        let Some(parent) = from.parent() else { return };
        let to = parent.join(new_name.trim());
        match rename_entry(&from, &to) {
            Ok(()) => {
                self.selected_tree_path = Some(to.clone());
                for tab in &mut self.tabs {
                    if tab.path == from {
                        tab.path = to.clone();
                        tab.title = to
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("untitled")
                            .to_string();
                    }
                }
                self.refresh_tree();
                self.status_message = format!("已重命名为: {}", to.display());
            }
            Err(err) => {
                self.status_message = format!("重命名失败: {err}");
            }
        }
        cx.notify();
    }

    pub fn delete_selected(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.selected_tree_path.clone() else {
            self.status_message = "请先在文件树中选中要删除的项".to_string();
            cx.notify();
            return;
        };
        match delete_entry(&target) {
            Ok(()) => {
                if let Some(idx) = self.tabs.iter().position(|t| t.path == target) {
                    self.close_tab(idx, cx);
                }
                self.selected_tree_path = None;
                self.refresh_tree();
                self.status_message = format!("已删除: {}", target.display());
            }
            Err(err) => {
                self.status_message = format!("删除失败: {err}");
            }
        }
        cx.notify();
    }

    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_dark = !self.is_dark;
        let mode = if self.is_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        apply_m3_theme(mode, Some(window), cx);
        self.status_message = if self.is_dark {
            "已切换为 Material Design 3 深色主题".to_string()
        } else {
            "已切换为 Material Design 3 浅色主题".to_string()
        };
        cx.notify();
    }
}

pub struct IdeWorkspace {
    state: Entity<IdeState>,
    dock_area: Entity<DockArea>,
    focus_handle: FocusHandle,
}

impl IdeWorkspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| IdeState::new(window, cx));
        cx.observe(&state, |_, _, cx| cx.notify()).detach();

        let explorer = cx.new(|cx| explorer_panel::ExplorerPanel::new(state.clone(), window, cx));
        let editor = cx.new(|cx| editor_panel::EditorPanel::new(state.clone(), cx));
        let output = cx.new(|cx| bottom_panels::BuildOutputPanel::new(state.clone(), cx));
        let problems = cx.new(|cx| bottom_panels::ProblemsPanel::new(state.clone(), cx));
        let terminal = cx.new(|cx| bottom_panels::TerminalPanel::new(state.clone(), window, cx));
        let debug = cx.new(|cx| debug_panel::DebugPanel::new(state.clone(), window, cx));

        let dock_area = cx.new(|cx| {
            let mut area = DockArea::new("voilet-ide-dock", Some(1), window, cx)
                .with_renderer(DockSkin::new(cx));

            area.set_center(DockLayout::tabs().panel(editor), window, cx);
            area.set_dock(
                DockPlacement::Left,
                DockLayout::tabs().panel(explorer),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Left, px(272.0), window, cx);
            area.set_dock(
                DockPlacement::Right,
                DockLayout::tabs().panel(debug),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Right, px(336.0), window, cx);
            area.set_dock(
                DockPlacement::Bottom,
                DockLayout::tabs()
                    .panel(output)
                    .panel(problems)
                    .panel(terminal),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Bottom, px(240.0), window, cx);
            area
        });

        Self {
            state,
            dock_area,
            focus_handle: cx.focus_handle(),
        }
    }

    fn open_folder_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.clone();
        cx.spawn_in(window, async move |_, cx| {
            let picked = cx
                .background_spawn(async { rfd::FileDialog::new().pick_folder() })
                .await;
            if let Some(dir) = picked {
                let _ = state.update_in(cx, |st, window, cx| {
                    st.open_workspace(dir, window, cx);
                });
            }
        })
        .detach();
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.state.read(cx);
        let p = st.palette();
        let build_running = st.build_running.load(Ordering::Relaxed);
        let mode = st.build_config.mode;
        let is_dark = st.is_dark;
        let dirty_count = st.tabs.iter().filter(|t| t.dirty).count();
        let project_name = st
            .workspace_root
            .as_ref()
            .and_then(|d| d.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("未打开工作区")
            .to_string();
        let kind_label = st.project_kind.label();
        let state_ref = self.state.clone();

        let save_label = if dirty_count > 0 {
            format!("保存 ({dirty_count})")
        } else {
            "保存".to_string()
        };

        div()
            .h(px(52.0))
            .w_full()
            .px_3()
            .flex()
            .items_center()
            .justify_between()
            .bg(p.surface_container)
            .border_b_1()
            .border_color(p.outline_variant)
            // Left group: Brand + Workspace chip + File actions
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .px_2p5()
                            .py_1()
                            .rounded_full()
                            .bg(p.primary_container)
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(div().size(px(8.0)).rounded_full().bg(p.primary))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.on_primary_container)
                                    .child("VoiletBuilder"),
                            ),
                    )
                    .child(m3_badge(
                        format!("{project_name} · {kind_label}"),
                        p.surface_container_high,
                        p.on_surface_variant,
                    ))
                    .child(m3_button(
                        "tb-open",
                        "打开目录",
                        M3ButtonKind::FilledTonal,
                        &p,
                        false,
                        cx.listener(|this, _, window, cx| {
                            this.open_folder_dialog(window, cx);
                        }),
                    ))
                    .child(m3_button(
                        "tb-save",
                        save_label,
                        if dirty_count > 0 {
                            M3ButtonKind::FilledTonal
                        } else {
                            M3ButtonKind::Outlined
                        },
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, _, cx| {
                                state_ref.update(cx, |s, cx| s.save_active_file(cx));
                            }
                        },
                    )),
            )
            // Right group: M3 Segmented Mode + Build/Run/Debug/Stop + Theme
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    // M3 Segmented Control for Debug / Release
                    .child(
                        div()
                            .p_0p5()
                            .rounded_full()
                            .bg(p.surface_container_high)
                            .border_1()
                            .border_color(p.outline_variant)
                            .flex()
                            .items_center()
                            .gap_0p5()
                            .child(m3_segment(
                                "tb-seg-debug",
                                "Debug",
                                mode == BuildMode::Debug,
                                &p,
                                {
                                    let state_ref = state_ref.clone();
                                    move |_, _, cx| {
                                        state_ref.update(cx, |s, cx| {
                                            s.build_config.mode = BuildMode::Debug;
                                            s.status_message = "构建模式已切换为 Debug".to_string();
                                            cx.notify();
                                        });
                                    }
                                },
                            ))
                            .child(m3_segment(
                                "tb-seg-release",
                                "Release",
                                mode == BuildMode::Release,
                                &p,
                                {
                                    let state_ref = state_ref.clone();
                                    move |_, _, cx| {
                                        state_ref.update(cx, |s, cx| {
                                            s.build_config.mode = BuildMode::Release;
                                            s.status_message = "构建模式已切换为 Release".to_string();
                                            cx.notify();
                                        });
                                    }
                                },
                            )),
                    )
                    .child(m3_button(
                        "tb-build",
                        "构建 F7",
                        M3ButtonKind::Filled,
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, _, cx| {
                                state_ref.update(cx, |s, cx| s.start_build(false, cx));
                            }
                        },
                    ))
                    .child(m3_button(
                        "tb-run",
                        "运行 F5",
                        M3ButtonKind::Success,
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, _, cx| {
                                state_ref.update(cx, |s, cx| s.start_build(true, cx));
                            }
                        },
                    ))
                    .child(m3_button(
                        "tb-debug",
                        "调试",
                        M3ButtonKind::Info,
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, _, cx| {
                                state_ref.update(cx, |s, cx| s.start_debug(cx));
                            }
                        },
                    ))
                    .when(build_running, |d| {
                        d.child(m3_button(
                            "tb-stop",
                            "停止",
                            M3ButtonKind::Danger,
                            &p,
                            false,
                            {
                                let state_ref = state_ref.clone();
                                move |_, _, cx| {
                                    state_ref.update(cx, |s, cx| s.stop_running(cx));
                                }
                            },
                        ))
                    })
                    .child(m3_button(
                        "tb-clean",
                        "清理",
                        M3ButtonKind::Outlined,
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, _, cx| {
                                state_ref.update(cx, |s, cx| s.clean_project(cx));
                            }
                        },
                    ))
                    .child(m3_button(
                        "tb-bp",
                        "断点 F9",
                        M3ButtonKind::FilledTonal,
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, _, cx| {
                                state_ref.update(cx, |s, cx| s.toggle_breakpoint_at_cursor(cx));
                            }
                        },
                    ))
                    .child(m3_button(
                        "tb-theme",
                        if is_dark { "☀ 浅色" } else { "☾ 深色" },
                        M3ButtonKind::Outlined,
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, window, cx| {
                                state_ref.update(cx, |s, cx| s.toggle_theme(window, cx));
                            }
                        },
                    )),
            )
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.state.read(cx);
        let p = st.palette();
        let (file_info, cursor_info) = if let Some(idx) = st.active_tab {
            if let Some(tab) = st.tabs.get(idx) {
                let pos = tab.editor.read(cx).cursor_position();
                (
                    format!("{} ({})", tab.title, tab.language.to_uppercase()),
                    format!("行 {}, 列 {}", pos.line + 1, pos.character + 1),
                )
            } else {
                ("无活动文件".to_string(), "行 1, 列 1".to_string())
            }
        } else {
            ("无活动文件".to_string(), "行 1, 列 1".to_string())
        };

        let diags = st.all_diagnostics();
        let errors = diags.iter().filter(|d| d.severity == DiagSeverity::Error).count();
        let warns = diags.iter().filter(|d| d.severity == DiagSeverity::Warning).count();
        let lsp_dot_color = if st.lsp_connected { p.tertiary } else { p.warning };

        div()
            .h(px(28.0))
            .w_full()
            .px_3()
            .flex()
            .items_center()
            .justify_between()
            .bg(p.surface_container_high)
            .border_t_1()
            .border_color(p.outline_variant)
            .text_xs()
            .text_color(p.on_surface_variant)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.on_surface)
                            .child(st.status_message.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(m3_badge(
                                format!("错误 {errors}"),
                                if errors > 0 { p.error_container } else { p.surface_container },
                                if errors > 0 { p.on_error_container } else { p.on_surface_variant },
                            ))
                            .child(m3_badge(
                                format!("警告 {warns}"),
                                if warns > 0 { p.warning_container } else { p.surface_container },
                                if warns > 0 { p.on_warning_container } else { p.on_surface_variant },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(div().size(px(7.0)).rounded_full().bg(lsp_dot_color))
                            .child(st.lsp_status.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(file_info)
                    .child(cursor_info)
                    .child("UTF-8")
                    .child(format!("工具链: {}", st.toolchain.summary())),
            )
    }
}

impl Focusable for IdeWorkspace {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for IdeWorkspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        let p = self.state.read(cx).palette();
        div()
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(p.surface)
            .text_color(p.on_surface)
            .on_action({
                let state = state.clone();
                move |_: &SaveFile, _, cx| {
                    state.update(cx, |s, cx| s.save_active_file(cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &SaveAllFiles, _, cx| {
                    state.update(cx, |s, cx| s.save_all_files(cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &BuildProject, _, cx| {
                    state.update(cx, |s, cx| s.start_build(false, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &BuildAndRun, _, cx| {
                    state.update(cx, |s, cx| s.start_build(true, cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &RunProject, _, cx| {
                    state.update(cx, |s, cx| s.run_only(cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &CleanProject, _, cx| {
                    state.update(cx, |s, cx| s.clean_project(cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &StopProcess, _, cx| {
                    state.update(cx, |s, cx| s.stop_running(cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &ToggleBreakpoint, _, cx| {
                    state.update(cx, |s, cx| s.toggle_breakpoint_at_cursor(cx));
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &DebugStepOver, _, cx| {
                    state.update(cx, |s, _| {
                        if let Some(g) = &s.gdb {
                            let _ = g.step_over();
                        }
                    });
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &DebugStepInto, _, cx| {
                    state.update(cx, |s, _| {
                        if let Some(g) = &s.gdb {
                            let _ = g.step_into();
                        }
                    });
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &DebugStepOut, _, cx| {
                    state.update(cx, |s, _| {
                        if let Some(g) = &s.gdb {
                            let _ = g.step_out();
                        }
                    });
                }
            })
            .on_action(cx.listener(|this, _: &OpenFolder, window, cx| {
                this.open_folder_dialog(window, cx);
            }))
            .child(self.render_toolbar(cx))
            .child(div().flex_1().min_h_0().w_full().child(self.dock_area.clone()))
            .child(self.render_status_bar(cx))
    }
}
