//! The VoiletBuilder desktop UI.

pub mod model;
mod project_ui;
mod icons;
use icons::ico;

use model::*;
use crate::debugger::{DebugEvent, GdbSession};
use crate::lsp::ClangdClient;
use crate::project::{
    ProjectKind, ProjectTemplate, create_file, create_folder, create_project_template, delete_entry,
    detect_project_kind, language_for_path, rename_entry,
};
use crate::terminal::PtyTerminal;
use crate::toolchain::{
    BuildMode, CompilerDiagnostic, DetectedToolchain, DiagSeverity, parse_diagnostic_line, plan_build,
    plan_clean,
};
use nsh_base::theme;
use nsh_base::{
    editor::{Editor, EditorApi, EditorCompletionItem, EditorCompletionKind, EditorCompletionRequest,
    EditorDecoration, EditorDefinitionRequest, EditorDefinitionTrigger, EditorDiagnostic,
    EditorDiagnosticSeverity, EditorEvent, EditorGutterMark, EditorHoverEvent, EditorPosition,
    EditorRange, EditorSearch}, Terminal, TerminalApi, TerminalEvent, editor, terminal,
};
use nsh_core::element::desktop::window as app_window;
use nsh_core::prelude::*;
use nsh_core::element::input;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

type Shared = Rc<RefCell<Services>>;


/// A compact desktop button with hover and pressed states.
fn btn(label: impl Into<SharedString>, kind: BtnKind, on: impl Fn() + 'static) -> impl IntoElement {
    let label: SharedString = label.into();
    let mut icon = None;
    let mut label_text = label.to_string();
    for (prefix, name) in [("▶ ", "play"), ("↓ ", "down"), ("↑ ", "up"), ("■ ", "stop")] {
        if let Some(rest) = label_text.strip_prefix(prefix) {
            icon = Some(name);
            label_text = rest.to_string();
            break;
        }
    }
    tool_btn(icon, label_text, kind, on)
}

fn tool_btn(icon: Option<&'static str>, label: impl Into<String>, kind: BtnKind, on: impl Fn() + 'static) -> impl IntoElement {
    let mut base = view()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(move || theme().border.opacity(0.0))
        .cursor_pointer()
        .on_press(move || on());
    if let Some(name) = icon {
        base = base.child(ico(name, 15.0).text_color(move || match kind {
            BtnKind::Filled => theme().primary_foreground,
            BtnKind::Danger => theme().destructive,
            _ => theme().foreground,
        }));
    }
    base
        .when(matches!(kind, BtnKind::Filled), |s| s.bg(move || theme().primary)
            .hover(|s| s.opacity(0.88))
            .active(|s| s.opacity(0.72)))
        .when(matches!(kind, BtnKind::Tonal), |s| s
            .bg(move || theme().sidebar)
            .border_color(move || theme().border)
            .hover(|s| s.bg(move || theme().muted))
            .active(|s| s.bg(move || theme().accent)))
        .when(matches!(kind, BtnKind::Text), |s| s
            .hover(|s| s.bg(move || theme().muted))
            .active(|s| s.bg(move || theme().accent)))
        .when(matches!(kind, BtnKind::Danger), |s| s
            .border_color(move || theme().border)
            .hover(|s| s.bg(move || theme().muted))
            .active(|s| s.bg(move || theme().accent)))
        .child(text(label.into()).text_size(px(12.5)).text_color(move || match kind {
            BtnKind::Filled => theme().primary_foreground,
            BtnKind::Danger => theme().destructive,
            _ => theme().foreground,
        }))
}

#[derive(Clone, Copy)]
enum BtnKind {
    Filled,
    Tonal,
    Text,
    Danger,
}

fn text_field(value: impl Into<SharedString>, placeholder: &str) -> Input {
    let value: SharedString = value.into();
    input()
        .value(value.to_string())
        .placeholder(placeholder.to_string())
        .h(px(28.0))
        .px(px(8.0))
        .rounded(px(4.0))
        .bg(move || theme().card)
        .border_1()
        .border_color(move || theme().input)
        .text_size(px(12.5))
}

#[component]
pub fn App() -> impl IntoElement {
    let model = signal(Model::default());
    let services: Shared = Rc::new(RefCell::new(Services::default()));
    let ed: ComponentRef<Editor> = component_ref::<Editor>();
    let term: ComponentRef<Terminal> = component_ref::<Terminal>();

    // Neutral desktop palette, dark by default.
    if let Ok(t) = nsh_base::Theme::from_json(THEME_JSON) {
        set_tokens(t);
    }
    set_color_scheme(Appearance::Dark);

    let ctl = Ctl { model, services, ed, term };

    // Detect the toolchain off the UI thread.
    {
        let ctl = ctl.clone();
        spawn(async move {
            let tc = blocking(DetectedToolchain::detect).await.unwrap_or_default();
            ctl.model.update(|m| m.toolchain = tc);
        });
    }

    // Open a path given on the command line (used for screenshots and "Open with").
    if let Some(arg) = std::env::args().nth(1) {
        let p = PathBuf::from(arg);
        if p.is_dir() {
            ctl.open_folder(p);
        } else if p.is_file() && p.file_name().map(|n| n == "voilet.toml").unwrap_or(false) {
            if let Some(dir) = p.parent() {
                ctl.open_folder(dir.to_path_buf());
            }
        } else if p.is_file() {
            ctl.open_file_path(p);
        }
    }
    if let Ok(show) = std::env::var("VOILET_SHOW") {
        ctl.model.update(|m| {
            m.panel = match show.as_str() {
                "new-project" => Panel::NewProject,
                "compilers" => Panel::Compilers,
                "settings" => Panel::Settings,
                "substitute" => Panel::Substitute,
                _ => Panel::None,
            };
        });
    }
    if let Ok(theme_env) = std::env::var("VOILET_THEME") {
        if theme_env == "light" {
            ctl.toggle_theme();
        }
    }

    // Poll background services.
    {
        let ctl = ctl.clone();
        set_interval(Duration::from_millis(60), move || ctl.poll());
    }

    // Keyboard shortcuts.
    {
        let c = ctl.clone();
        on_key("mod+s", move |_| c.save_active());
        let c = ctl.clone();
        on_key("mod+shift+s", move |_| c.save_all());
        let c = ctl.clone();
        on_key("mod+o", move |_| c.pick_folder());
        let c = ctl.clone();
        on_key("mod+b", move |_| c.build(false));
        let c = ctl.clone();
        on_key("f7", move |_| c.build(false));
        let c = ctl.clone();
        on_key("f5", move |_| c.run_or_continue());
        let c = ctl.clone();
        on_key("shift+f5", move |_| c.stop_all());
        let c = ctl.clone();
        on_key("f9", move |_| c.toggle_breakpoint_at_cursor());
        let c = ctl.clone();
        on_key("f10", move |_| c.debug_step(StepKind::Over));
        // F11 is reserved by NSH for fullscreen on Linux/Windows: step into is F8.
        let c = ctl.clone();
        on_key("f8", move |_| c.debug_step(StepKind::Into));
        let c = ctl.clone();
        on_key("shift+f8", move |_| c.debug_step(StepKind::Out));
        let c = ctl.clone();
        on_key("shift+f11", move |_| c.debug_step(StepKind::Out));
        let c = ctl.clone();
        on_key("mod+f", move |_| c.open_find());
        let c = ctl.clone();
        on_key("mod+shift+f", move |_| c.show_rail(RailItem::Search));
        let c = ctl.clone();
        on_key("mod+w", move |_| c.close_active_tab());
        let c = ctl.clone();
        on_key("escape", move |_| c.escape());
        let c = ctl.clone();
        on_key("f12", move |_| c.goto_definition_at_cursor());
        let c = ctl.clone();
        on_key("mod+j", move |_| {
            let mut need_term = false;
            c.model.update(|m| {
                m.bottom_open = !m.bottom_open;
                if m.bottom_open && m.bottom_tab == BottomTab::Terminal {
                    need_term = true;
                }
            });
            if need_term {
                c.ensure_terminal();
            }
        });
    }

    let content = {
        let ctl = ctl.clone();
        move || {
            let ctl = ctl.clone();
            view()
                .flex_1()
                .flex_row()
                .bg(move || theme().background)
                .text_color(move || theme().foreground)
                .child(
                    when(
                        {
                            let model = ctl.model;
                            move || model.with(|m| m.root.is_none() && m.tabs.is_empty())
                        },
                        {
                            let ctl = ctl.clone();
                            move || welcome(&ctl).into_element()
                        },
                    )
                    .otherwise({
                        let ctl = ctl.clone();
                        move || workspace(&ctl).into_element()
                    }),
                )
                .child(dynamic({
                    let ctl = ctl.clone();
                    move || dialog_overlay(&ctl)
                }))
                .child(dynamic({
                    let ctl = ctl.clone();
                    move || project_ui::project_panels(&ctl)
                }))
        }
    };
    app_window().id("main").content(content)
}

#[derive(Clone, Copy)]
enum StepKind {
    Over,
    Into,
    Out,
}

#[derive(Clone)]
struct Ctl {
    model: Signal<Model>,
    services: Shared,
    ed: ComponentRef<Editor>,
    term: ComponentRef<Terminal>,
}

impl Ctl {
    fn editor(&self) -> Option<Rc<EditorApi>> {
        self.ed.api::<EditorApi>()
    }

    fn terminal(&self) -> Option<Rc<TerminalApi>> {
        self.term.api::<TerminalApi>()
    }

    fn status(&self, s: impl Into<String>) {
        let s = s.into();
        self.model.update(|m| m.status = s);
    }

    fn append_output(&self, line: &str) {
        self.model.update(|m| {
            m.output.push_str(line);
            m.output.push('\n');
            if m.output.len() > 400_000 {
                let cut = m.output.len() - 300_000;
                m.output.drain(..cut);
            }
        });
    }

    // ----- opening -----

    fn pick_folder(&self) {
        let c = self.clone();
        let picked = file_dialog().button_label("打开").open_folder();
        spawn(async move {
            match picked.await {
                Ok(Some(p)) => c.open_folder(p),
                Ok(None) => {}
                Err(e) => c.status(format!("无法打开文件夹选择器: {e}")),
            }
        });
    }

    fn pick_file(&self) {
        let c = self.clone();
        let picked = file_dialog()
            .filter(FileFilter::new("C 源文件", ["c", "h", "cpp", "hpp", "cc", "txt"]))
            .button_label("打开")
            .open_file();
        spawn(async move {
            match picked.await {
                Ok(Some(p)) => c.open_file_path(p),
                Ok(None) => {}
                Err(e) => c.status(format!("无法打开文件选择器: {e}")),
            }
        });
    }

    fn open_folder(&self, root: PathBuf) {
        let root = crate::vbproj::normalize_path(&root);
        self.sync_editor_text();
        if self.open_vb_if_present(&root) {
            return;
        }
        let kind = detect_project_kind(&root);
        self.model.update(|m| {
            m.root = Some(root.clone());
            m.kind = kind;
            m.expanded.clear();
            m.expanded.insert(root.clone());
            m.sidebar_open = true;
            m.rail = RailItem::Explorer;
            m.refresh_tree();
            m.status = format!("已打开 {name}（{kind}）", name = root.display(), kind = kind.label());
        });
        self.start_clangd(&root);
        if self.services.borrow().term.is_some() {
            self.restart_terminal();
        }
        // Open the main source file automatically.
        let candidates = ["src/main.c", "main.c", "src/app.c"];
        for cand in candidates {
            let p = root.join(cand);
            if p.is_file() {
                self.open_file_path(p);
                break;
            }
        }
    }

    pub(super) fn start_clangd(&self, root: &Path) {
        let bin = self.model.with(|m| m.toolchain.clangd.clone()).or_else(|| crate::toolchain::find_in_path("clangd"));
        let cc_dir = self.model.with(|m| m.vb.as_ref().map(|vb| crate::buildsys::build_dir(vb, vb.active())));
        let mut svc = self.services.borrow_mut();
        if let Some(old) = svc.clangd.take() {
            old.shutdown();
        }
        if let Some(bin) = bin {
            match ClangdClient::start(&bin, root, cc_dir.as_deref()) {
                Ok(c) => svc.clangd = Some(c),
                Err(e) => eprintln!("clangd: {e}"),
            }
        }
    }

    fn open_file_path(&self, path: PathBuf) {
        let path = crate::vbproj::normalize_path(&path);
        self.sync_editor_text();
        let existing = self.model.with(|m| m.tabs.iter().position(|t| t.path == path));
        if let Some(i) = existing {
            self.activate_tab(i);
            return;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                self.status(format!("无法读取 {p}: {e}", p = path.display()));
                return;
            }
        };
        let no_root = self.model.with(|m| m.root.is_none());
        if no_root {
            if let Some(parent) = path.parent() {
                let parent = parent.to_path_buf();
                let kind = detect_project_kind(&parent);
                self.model.update(|m| {
                    m.root = Some(parent.clone());
                    m.kind = if kind == ProjectKind::Empty { ProjectKind::SingleFile } else { kind };
                    m.expanded.insert(parent);
                    m.refresh_tree();
                });
                self.start_clangd(path.parent().unwrap());
            }
        }
        if let Some(c) = self.services.borrow().clangd.clone() {
            let lang = match language_for_path(&path) {
                "cpp" => "cpp",
                _ => "c",
            };
            if matches!(language_for_path(&path), "c" | "cpp") {
                c.did_open(&path, lang, &text);
            }
        }
        self.model.update(|m| {
            m.tabs.push(Tab { path: path.clone(), text, saved: String::new() });
            let i = m.tabs.len() - 1;
            let t = m.tabs[i].text.clone();
            m.tabs[i].saved = t;
            m.active = Some(i);
            m.selected = Some(path.clone());
            m.editor_epoch += 1;
            m.hover = None;
        });
    }

    /// Copies the editor's current text into the active tab.
    fn sync_editor_text(&self) {
        if let Some(api) = self.editor() {
            let v = api.value();
            self.model.update(|m| {
                if let Some(i) = m.active {
                    if let Some(t) = m.tabs.get_mut(i) {
                        if t.text != v {
                            t.text = v;
                        }
                    }
                }
            });
        }
    }

    fn activate_tab(&self, i: usize) {
        self.sync_editor_text();
        self.model.update(|m| {
            if i < m.tabs.len() {
                m.active = Some(i);
                m.selected = m.tabs.get(i).map(|t| t.path.clone());
                m.editor_epoch += 1;
                m.hover = None;
            }
        });
    }

    fn close_tab(&self, i: usize) {
        self.sync_editor_text();
        let path = self.model.with(|m| m.tabs.get(i).map(|t| t.path.clone()));
        if let (Some(p), Some(c)) = (path, self.services.borrow().clangd.clone()) {
            c.did_close(&p);
        }
        self.model.update(|m| {
            if i >= m.tabs.len() {
                return;
            }
            m.tabs.remove(i);
            m.active = if m.tabs.is_empty() {
                None
            } else {
                Some(match m.active {
                    Some(a) if a > i => a - 1,
                    Some(a) if a == i => i.min(m.tabs.len() - 1),
                    Some(a) => a,
                    None => 0,
                })
            };
            m.editor_epoch += 1;
            m.hover = None;
        });
    }

    fn close_active_tab(&self) {
        if let Some(i) = self.model.with(|m| m.active) {
            self.close_tab(i);
        }
    }

    fn close_project(&self) {
        self.sync_editor_text();
        {
            let mut svc = self.services.borrow_mut();
            if let Some(c) = svc.clangd.take() {
                c.shutdown();
            }
            if let Some(g) = svc.gdb.take() {
                g.stop();
            }
        }
        self.model.update(|m| {
            let dark = m.dark;
            let tc = m.toolchain.clone();
            *m = Model::default();
            m.dark = dark;
            m.toolchain = tc;
        });
    }

    // ----- saving -----

    fn save_active(&self) {
        self.sync_editor_text();
        let tab = self.model.with(|m| m.active_tab().cloned());
        if let Some(t) = tab {
            match std::fs::write(&t.path, &t.text) {
                Ok(()) => {
                    if let Some(c) = self.services.borrow().clangd.clone() {
                        c.did_save(&t.path, &t.text);
                    }
                    self.model.update(|m| {
                        if let Some(i) = m.active {
                            if let Some(tab) = m.tabs.get_mut(i) {
                                tab.saved = tab.text.clone();
                            }
                        }
                        m.status = format!("已保存 {n}", n = t.name());
                    });
                }
                Err(e) => self.status(format!("保存失败: {e}")),
            }
        }
    }

    fn save_all(&self) {
        self.sync_editor_text();
        let tabs = self.model.with(|m| m.tabs.clone());
        let mut n = 0;
        for (i, t) in tabs.iter().enumerate() {
            if t.dirty() && std::fs::write(&t.path, &t.text).is_ok() {
                n += 1;
                self.model.update(|m| {
                    if let Some(tab) = m.tabs.get_mut(i) {
                        tab.saved = tab.text.clone();
                    }
                });
            }
        }
        self.status(format!("已保存 {n} 个文件"));
    }

    // ----- build / run -----

    fn build(&self, then_run: bool) {
        if self.build_vb(then_run, false) {
            return;
        }
        if self.model.with(|m| m.building) {
            return;
        }
        self.save_all_quiet();
        let plan = self.model.with(|m| {
            let Some(root) = m.root.clone() else { return None };
            let active = m.active_tab().map(|t| t.path.clone());
            Some((root.clone(), plan_build(&root, m.kind, active.as_deref(), &m.config, &m.toolchain), m.kind))
        });
        let Some((root, plan, kind)) = plan else {
            self.status("请先打开项目");
            return;
        };
        let prepare = if kind == ProjectKind::SingleFile || kind == ProjectKind::Empty {
            plan.output_binary.parent().map(|p| p.to_path_buf())
        } else {
            None
        };
        let (rx, holder) = spawn_steps(plan.steps.clone(), plan.working_dir.clone(), prepare);
        {
            let mut svc = self.services.borrow_mut();
            svc.build_rx = Some(rx);
            svc.build_child = Some(holder);
        }
        self.model.update(|m| {
            m.building = true;
            m.output.clear();
            m.compiler_diags.clear();
            m.bottom_open = true;
            m.bottom_tab = BottomTab::Output;
            m.last_binary = Some(plan.output_binary.clone());
            m.status = "正在构建…".into();
        });
        PENDING_RUN.with(|p| p.set(then_run));
        let _ = root;
    }

    fn save_all_quiet(&self) {
        self.sync_editor_text();
        let tabs = self.model.with(|m| m.tabs.clone());
        for (i, t) in tabs.iter().enumerate() {
            if t.dirty() && std::fs::write(&t.path, &t.text).is_ok() {
                self.model.update(|m| {
                    if let Some(tab) = m.tabs.get_mut(i) {
                        tab.saved = tab.text.clone();
                    }
                });
            }
        }
    }

    fn run(&self) {
        let bin = self.model.with(|m| m.last_binary.clone());
        let Some(bin) = bin.filter(|b| b.is_file()) else {
            self.build(true);
            return;
        };
        let (cwd, args) = self.model.with(|m| {
            (
                m.root.clone().unwrap_or_else(|| PathBuf::from(".")),
                m.config.run_args.split_whitespace().map(String::from).collect::<Vec<_>>(),
            )
        });
        let (rx, holder) = spawn_program(bin, args, cwd);
        {
            let mut svc = self.services.borrow_mut();
            svc.build_rx = Some(rx);
            svc.run_child = Some(holder);
        }
        self.model.update(|m| {
            m.running = true;
            m.bottom_open = true;
            m.bottom_tab = BottomTab::Output;
            m.status = "正在运行…".into();
        });
    }

    fn run_or_continue(&self) {
        if self.model.with(|m| m.debugging) {
            if let Some(g) = self.services.borrow().gdb.as_ref() {
                let _ = g.continue_exec();
            }
        } else {
            self.build(true);
        }
    }

    fn clean(&self) {
        if self.clean_vb() {
            return;
        }
        let plan = self.model.with(|m| m.root.clone().map(|r| (r.clone(), plan_clean(&r, m.kind, &m.toolchain))));
        let Some((root, (prog, args))) = plan else { return };
        let (rx, holder) = spawn_steps(vec![(prog, args)], root, None);
        {
            let mut svc = self.services.borrow_mut();
            svc.build_rx = Some(rx);
            svc.build_child = Some(holder);
        }
        self.model.update(|m| {
            m.building = true;
            m.bottom_open = true;
            m.bottom_tab = BottomTab::Output;
            m.output.clear();
        });
    }

    fn stop_all(&self) {
        {
            let mut svc = self.services.borrow_mut();
            if let Some(h) = &svc.build_child {
                kill_holder(h);
            }
            if let Some(h) = &svc.run_child {
                kill_holder(h);
            }
            if let Some(g) = svc.gdb.take() {
                g.stop();
            }
        }
        self.model.update(|m| {
            m.debugging = false;
            m.debug_stopped = false;
            m.debug_location = None;
            m.frames.clear();
            m.locals.clear();
            m.status = "已停止".into();
        });
    }

    // ----- debug -----

    fn start_debug(&self) {
        if self.model.with(|m| m.debugging) {
            return;
        }
        self.build_for_debug();
    }

    fn build_for_debug(&self) {
        // Build first (debug mode), then launch gdb when the build finishes.
        self.model.update(|m| m.config.mode = BuildMode::Debug);
        self.build(false);
        PENDING_DEBUG.with(|p| p.set(true));
    }

    fn launch_gdb(&self) {
        let info = self.model.with(|m| {
            let bin = m.last_binary.clone()?;
            let gdb = m.toolchain.gdb.clone().or_else(|| crate::toolchain::find_in_path("gdb"))?;
            let root = m.root.clone().unwrap_or_else(|| PathBuf::from("."));
            let bps: Vec<(PathBuf, usize)> = m.breakpoints.iter().cloned().collect();
            Some((bin, gdb, root, bps))
        });
        let Some((bin, gdb, root, bps)) = info else {
            self.status("未找到 gdb 或可执行文件");
            return;
        };
        if !bin.is_file() {
            self.status(format!("找不到可执行文件 {b}", b = bin.display()));
            return;
        }
        match GdbSession::start(&gdb, &bin, &root, &bps) {
            Ok(s) => {
                self.services.borrow_mut().gdb = Some(s);
                self.model.update(|m| {
                    m.debugging = true;
                    m.rail = RailItem::Debug;
                    m.sidebar_open = true;
                    m.bottom_open = true;
                    m.bottom_tab = BottomTab::DebugConsole;
                    m.debug_console.clear();
                    m.status = "调试中".into();
                });
            }
            Err(e) => self.status(format!("启动 GDB 失败: {e}")),
        }
    }

    fn debug_step(&self, kind: StepKind) {
        let svc = self.services.borrow();
        let Some(g) = svc.gdb.as_ref() else { return };
        let _ = match kind {
            StepKind::Over => g.step_over(),
            StepKind::Into => g.step_into(),
            StepKind::Out => g.step_out(),
        };
    }

    fn debug_pause(&self) {
        if let Some(g) = self.services.borrow().gdb.as_ref() {
            let _ = g.pause();
        }
    }

    fn toggle_breakpoint(&self, path: PathBuf, line: usize) {
        let added = {
            let mut added = false;
            self.model.update(|m| {
                let key = (path.clone(), line);
                if m.breakpoints.contains(&key) {
                    m.breakpoints.remove(&key);
                } else {
                    m.breakpoints.insert(key);
                    added = true;
                }
            });
            added
        };
        if let Some(g) = self.services.borrow().gdb.as_ref() {
            if added {
                let _ = g.insert_breakpoint(&path, line);
            } else {
                let _ = g.send_command(&format!("-break-delete-by-location {p}:{l}", p = path.display(), l = line));
            }
        }
    }

    fn toggle_breakpoint_at_cursor(&self) {
        let info = self.model.with(|m| m.active_tab().map(|t| (t.path.clone(), m.cursor.0)));
        if let Some((p, line)) = info {
            self.toggle_breakpoint(p, line);
        }
    }

    fn send_gdb_console(&self, cmd: &str) {
        if let Some(g) = self.services.borrow().gdb.as_ref() {
            let _ = g.send_command(cmd);
            self.model.update(|m| {
                m.debug_console.push_str(&format!("(gdb) {cmd}\n"));
            });
        }
    }

    // ----- terminal -----

    fn ensure_terminal(&self) {
        if self.services.borrow().term.is_some() {
            return;
        }
        self.restart_terminal();
    }

    fn restart_terminal(&self) {
        let cwd = self.model.with(|m| m.root.clone()).unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let mut svc = self.services.borrow_mut();
        if let Some(t) = svc.term.take() {
            t.kill();
        }
        svc.term_rx = None;
        svc.term_buf.clear();
        match PtyTerminal::spawn(&cwd, 100, 24) {
            Ok(t) => {
                svc.term_rx = t.take_output();
                svc.term = Some(Arc::new(t));
                drop(svc);
                if let Some(api) = self.terminal() {
                    api.reset();
                }
                self.model.update(|m| {
                    m.term_started = true;
                    m.term_error = None;
                });
            }
            Err(e) => {
                drop(svc);
                let msg = format!("无法启动终端: {e:#}");
                self.model.update(|m| {
                    m.term_started = false;
                    m.term_error = Some(msg.clone());
                    m.status = msg;
                });
            }
        }
    }

    // ----- find / search -----

    fn open_find(&self) {
        self.model.update(|m| m.find_open = true);
    }

    fn apply_find(&self) {
        let (q, text) = self.model.with(|m| (m.find_query.clone(), m.active_tab().map(|t| t.text.clone()).unwrap_or_default()));
        let n = count_matches(&text, &q);
        self.model.update(|m| m.find_status = if q.is_empty() { String::new() } else { format!("{n} 个匹配") });
    }

    fn find_next(&self, forward: bool) {
        if let Some(api) = self.editor() {
            api.run(if forward { nsh_base::EditorCommand::FindNext } else { nsh_base::EditorCommand::FindPrevious });
        }
    }

    fn replace_one(&self) {
        if let Some(api) = self.editor() {
            let r = self.model.with(|m| m.replace_text.clone());
            api.replace(r);
        }
        self.sync_editor_text();
        self.apply_find();
    }

    fn replace_all(&self) {
        if let Some(api) = self.editor() {
            let r = self.model.with(|m| m.replace_text.clone());
            let n = api.replace_all(r).count;
            self.status(format!("已替换 {n} 处"));
        }
        self.sync_editor_text();
        self.apply_find();
    }

    fn run_search(&self) {
        let (root, q) = self.model.with(|m| (m.root.clone(), m.search_query.clone()));
        let Some(root) = root else { return };
        let c = self.clone();
        spawn(async move {
            let q2 = q.clone();
            let hits = blocking(move || search_project(&root, &q2, 300)).await.unwrap_or_default();
            c.model.update(|m| m.search_hits = hits);
        });
    }

    fn show_rail(&self, item: RailItem) {
        self.model.update(|m| {
            if m.rail == item && m.sidebar_open {
                m.sidebar_open = false;
            } else {
                m.rail = item;
                m.sidebar_open = true;
            }
        });
    }

    fn toggle_theme(&self) {
        let dark = self.model.with(|m| !m.dark);
        set_color_scheme(if dark { Appearance::Dark } else { Appearance::Light });
        self.model.update(|m| m.dark = dark);
    }

    fn escape(&self) {
        self.model.update(|m| {
            if m.dialog.is_some() {
                m.dialog = None;
            } else if m.find_open {
                m.find_open = false;
            } else {
                m.hover = None;
            }
        });
    }

    // ----- navigation -----

    fn goto(&self, path: PathBuf, line: usize) {
        self.open_file_path(path);
        self.model.update(|m| m.pending_goto = Some(line.saturating_sub(1) as u32));
    }

    fn goto_definition_at_cursor(&self) {
        if let Some(api) = self.editor() {
            api.run(nsh_base::EditorCommand::GoToDefinition);
        }
    }

    fn jump_definition(&self, line: u32, character: u32) {
        let Some(path) = self.model.with(|m| m.active_tab().map(|t| t.path.clone())) else { return };
        let Some(client) = self.services.borrow().clangd.clone() else {
            self.status("clangd 未运行");
            return;
        };
        let c = self.clone();
        spawn(async move {
            let loc = blocking(move || client.definition(&path, line, character)).await.ok().flatten();
            match loc {
                Some(l) => c.goto(l.path, l.line),
                None => c.status("未找到定义"),
            }
        });
    }

    // ----- dialogs -----

    fn open_dialog(&self, kind: DialogKind, target: Option<PathBuf>) {
        let value = match (kind, &target) {
            (DialogKind::Rename, Some(p)) => p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            (DialogKind::NewProject, _) => "hello_c".into(),
            _ => String::new(),
        };
        self.model.update(|m| {
            m.dialog = Some(IdeDialog { kind, value, template: ProjectTemplate::CMake, target });
        });
    }

    fn confirm_dialog(&self) {
        let Some(d) = self.model.with(|m| m.dialog.clone()) else { return };
        let name = d.value.trim().to_string();
        match d.kind {
            DialogKind::NewProject => {
                if name.is_empty() {
                    return;
                }
                let c = self.clone();
                let template = d.template;
                let picked = file_dialog().button_label("选择父目录").open_folder();
                spawn(async move {
                    match picked.await {
                        Ok(Some(parent)) => {
                            let dir = parent.join(&name);
                            match create_project_template(&dir, template) {
                                Ok(main) => {
                                    c.open_folder(dir);
                                    c.open_file_path(main);
                                }
                                Err(e) => c.status(format!("创建项目失败: {e}")),
                            }
                        }
                        Ok(None) => {}
                        Err(_) => {
                            // No portal: fall back to the home directory.
                            let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
                            let dir = home.join("VoiletProjects").join(&name);
                            match create_project_template(&dir, template) {
                                Ok(main) => {
                                    c.open_folder(dir);
                                    c.open_file_path(main);
                                }
                                Err(e) => c.status(format!("创建项目失败: {e}")),
                            }
                        }
                    }
                });
            }
            DialogKind::NewFile | DialogKind::NewFolder => {
                if name.is_empty() {
                    return;
                }
                let base = d.target.clone().or_else(|| self.model.with(|m| m.root.clone()));
                if let Some(base) = base {
                    let dir = if base.is_dir() { base } else { base.parent().map(|p| p.to_path_buf()).unwrap_or(base) };
                    let p = dir.join(&name);
                    let r = if d.kind == DialogKind::NewFile { create_file(&p) } else { create_folder(&p) };
                    match r {
                        Ok(()) => {
                            self.model.update(|m| {
                                m.expanded.insert(dir.clone());
                                m.refresh_tree();
                            });
                            if d.kind == DialogKind::NewFile {
                                self.open_file_path(p);
                            }
                        }
                        Err(e) => self.status(format!("创建失败: {e}")),
                    }
                }
            }
            DialogKind::Rename => {
                if let (Some(from), false) = (d.target.clone(), name.is_empty()) {
                    let to = from.parent().map(|p| p.join(&name)).unwrap_or_else(|| PathBuf::from(&name));
                    if let Err(e) = rename_entry(&from, &to) {
                        self.status(format!("重命名失败: {e}"));
                    }
                    self.model.update(|m| {
                        for t in m.tabs.iter_mut() {
                            if t.path == from {
                                t.path = to.clone();
                            }
                        }
                        m.refresh_tree();
                    });
                }
            }
            DialogKind::NewVirtFolder | DialogKind::RenameVirtFolder | DialogKind::DeleteVirtFolder | DialogKind::RemoveVirtFile | DialogKind::AddVirtFileName => {
                self.confirm_virt_dialog(&d, &name);
            }
            DialogKind::Delete => {
                if let Some(p) = d.target.clone() {
                    if let Err(e) = delete_entry(&p) {
                        self.status(format!("删除失败: {e}"));
                    }
                    let idx = self.model.with(|m| m.tabs.iter().position(|t| t.path == p || t.path.starts_with(&p)));
                    if let Some(i) = idx {
                        self.close_tab(i);
                    }
                    self.model.update(|m| m.refresh_tree());
                }
            }
        }
        self.model.update(|m| m.dialog = None);
    }

    // ----- polling -----

    fn poll(&self) {
        // Build / run output.
        let mut lines = Vec::new();
        let mut done = None;
        {
            let svc = self.services.borrow();
            if let Some(rx) = &svc.build_rx {
                while let Ok(msg) = rx.try_recv() {
                    match msg {
                        BuildMsg::Line(l) => lines.push(l),
                        BuildMsg::Done { ok, label } => done = Some((ok, label)),
                    }
                }
            }
        }
        if !lines.is_empty() {
            let root = self.model.with(|m| m.root.clone());
            self.model.update(|m| {
                for l in &lines {
                    m.output.push_str(l);
                    m.output.push('\n');
                    if let Some(root) = &root {
                        if let Some(d) = parse_diagnostic_line(l, root) {
                            if !m.compiler_diags.contains(&d) {
                                m.compiler_diags.push(d);
                            }
                        }
                    }
                }
            });
        }
        if let Some((ok, label)) = done {
            let is_run = label == "运行";
            self.model.update(|m| {
                if is_run {
                    m.running = false;
                } else {
                    m.building = false;
                }
                if !is_run && !ok && !m.compiler_diags.is_empty() {
                    m.bottom_tab = BottomTab::Problems;
                }
                m.status = format!("{label}{}", if ok { "成功" } else { "失败" }, label = label);
            });
            if !is_run {
                let run_after = PENDING_RUN.with(|p| p.replace(false));
                let debug_after = PENDING_DEBUG.with(|p| p.replace(false));
                if ok && debug_after {
                    self.launch_gdb();
                } else if ok && run_after {
                    self.run();
                } else if !ok {
                    PENDING_RUN.with(|p| p.set(false));
                }
            }
        }

        // Terminal output: buffer while the terminal view is not yet mounted so
        // initial prompts and ConPTY startup sequences are never dropped.
        let pending_term: Option<Vec<u8>> = {
            let mut svc_guard = self.services.borrow_mut();
            let svc = &mut *svc_guard;
            if let Some(rx) = &svc.term_rx {
                while let Ok(c) = rx.try_recv() {
                    const MAX_BUF: usize = 256 * 1024;
                    if svc.term_buf.len() + c.len() <= MAX_BUF {
                        svc.term_buf.extend_from_slice(&c);
                    } else if c.len() < MAX_BUF {
                        let drop_n = (svc.term_buf.len() + c.len()).saturating_sub(MAX_BUF);
                        svc.term_buf.drain(..drop_n);
                        svc.term_buf.extend_from_slice(&c);
                    } else {
                        svc.term_buf.clear();
                        svc.term_buf.extend_from_slice(&c[c.len() - MAX_BUF..]);
                    }
                }
            }
            if !svc.term_buf.is_empty() && self.terminal().is_some() {
                Some(std::mem::take(&mut svc.term_buf))
            } else {
                None
            }
        };
        if let (Some(bytes), Some(api)) = (pending_term, self.terminal()) {
            api.write_bytes(&bytes);
        }

        // clangd diagnostics.
        let clangd = self.services.borrow().clangd.clone();
        if let Some(c) = clangd {
            let rev = c.diag_revision.load(std::sync::atomic::Ordering::Relaxed);
            let changed = LSP_REV.with(|r| {
                if r.get() != rev {
                    r.set(rev);
                    true
                } else {
                    false
                }
            });
            if changed {
                let map = c.diagnostics.lock().clone();
                self.model.update(|m| m.lsp_diags = map);
            }
        }

        // Debugger events.
        let events = {
            let svc = self.services.borrow();
            svc.gdb.as_ref().map(|g| g.drain_events()).unwrap_or_default()
        };
        for ev in events {
            match ev {
                DebugEvent::Stopped { file, line, reason } => {
                    if let Some(g) = self.services.borrow().gdb.as_ref() {
                        let _ = g.refresh_state();
                    }
                    let loc = match (file, line) {
                        (Some(f), Some(l)) => Some((f, l)),
                        _ => None,
                    };
                    if let Some((f, l)) = &loc {
                        let f = f.clone();
                        self.goto(f, *l);
                    }
                    self.model.update(|m| {
                        m.debug_stopped = true;
                        m.debug_location = loc.clone();
                        m.status = format!("已暂停（{reason}）");
                    });
                }
                DebugEvent::Running => {
                    self.model.update(|m| {
                        m.debug_stopped = false;
                        m.debug_location = None;
                    });
                }
                DebugEvent::StackFrames(f) => self.model.update(|m| m.frames = f),
                DebugEvent::Locals(l) => self.model.update(|m| m.locals = l),
                DebugEvent::Console(s) => self.model.update(|m| {
                    m.debug_console.push_str(&s);
                    if m.debug_console.len() > 200_000 {
                        let cut = m.debug_console.len() - 150_000;
                        m.debug_console.drain(..cut);
                    }
                }),
                DebugEvent::Exited(s) => {
                    self.services.borrow_mut().gdb = None;
                    self.model.update(|m| {
                        m.debugging = false;
                        m.debug_stopped = false;
                        m.debug_location = None;
                        m.frames.clear();
                        m.locals.clear();
                        m.debug_console.push_str(&format!("{s}\n"));
                        m.status = s.clone();
                    });
                }
            }
        }

        // Pending go-to-line.
        let pending = self.model.with(|m| m.pending_goto);
        if let Some(line) = pending {
            if let Some(api) = self.editor() {
                api.go_to_line(line);
                self.model.update(|m| m.pending_goto = None);
            }
        }
    }
}

thread_local! {
    static PENDING_RUN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PENDING_DEBUG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static LSP_REV: std::cell::Cell<i64> = const { std::cell::Cell::new(-1) };
}

// ======================= Views =======================

fn logo(size: f32) -> View {
    view()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .rounded(px(4.0))
        .items_center()
        .justify_center()
        .bg(move || theme().primary)
        .child(ico("code", size * 0.66).text_color(move || theme().primary_foreground))
}

fn shortcut_hint(keys: &'static str) -> View {
    view()
        .px(px(6.0))
        .py(px(1.0))
        .rounded(px(3.0))
        .border_1()
        .border_color(move || theme().border)
        .child(text(keys).text_size(px(11.0)).font_family("monospace").text_color(move || theme().muted_foreground))
}

fn welcome(ctl: &Ctl) -> impl IntoElement {
    let c1 = ctl.clone();
    let c2 = ctl.clone();
    let c3 = ctl.clone();
    let ct = ctl.clone();
    let model = ctl.model;
    view()
        .flex_1()
        .flex_col()
        .bg(move || theme().card)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .h(px(40.0))
                .px(px(12.0))
                .bg(move || theme().sidebar)
                .border_b_1()
                .border_color(move || theme().border)
                .child(logo(22.0))
                .child(text("VoiletBuilder").text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD))
                .child(view().flex_1())
                .child(theme_button(&ct)),
        )
        .child(
            view()
                .flex_1()
                .items_center()
                .justify_center()
                .p(px(24.0))
                .child(
                    view()
                        .w(px(860.0))
                        .max_w_full()
                        .flex_col()
                        .gap(px(28.0))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(14.0))
                                .child(logo(44.0))
                                .child(
                                    view()
                                        .flex_col()
                                        .gap(px(3.0))
                                        .child(
                                            view().flex_row().items_center().gap(px(10.0))
                                                .child(text("VoiletBuilder").text_size(px(26.0)).font_weight(FontWeight::SEMIBOLD))
                                                .child(text(concat!("v", env!("CARGO_PKG_VERSION"))).text_size(px(12.0)).text_color(move || theme().muted_foreground)),
                                        )
                                        .child(text("C / C++ 集成开发环境").text_size(px(13.0)).text_color(move || theme().muted_foreground)),
                                ),
                        )
                        .child(
                            view()
                                .flex_row()
                                .border_1()
                                .border_color(move || theme().border)
                                .rounded(px(4.0))
                                .overflow_hidden()
                                .child(
                                    view()
                                        .flex_1()
                                        .flex_col()
                                        .p(px(16.0))
                                        .gap(px(4.0))
                                        .child(welcome_heading("开始工作"))
                                        .child(big_action("folderopen", "打开文件夹", "VoiletBuilder 工程 / CMake / Makefile / 单文件", "Ctrl+O", move || c1.pick_folder()))
                                        .child(big_action("filecode", "打开文件", "编辑单个 C 源文件", "", move || c2.pick_file()))
                                        .child(big_action("fileplus", "新建项目", "Windows / Linux / Darwin、Linux 交叉编译、单片机", "", move || c3.show_panel(Panel::NewProject)))
                                        .child(view().flex_1())
                                        .child(
                                            view()
                                                .mt(px(12.0))
                                                .pt(px(12.0))
                                                .border_t_1()
                                                .border_color(move || theme().border)
                                                .flex_col()
                                                .gap(px(6.0))
                                                .child(text("本地工具链").text_size(px(12.0)).font_weight(FontWeight::MEDIUM))
                                                .child(
                                                    view().flex_row().items_center().gap(px(7.0))
                                                        .child(ico("compiler", 15.0).text_color(move || theme().muted_foreground))
                                                        .child(text(move || model.with(|m| m.toolchain.summary())).text_size(px(12.0)).text_color(move || theme().muted_foreground)),
                                                ),
                                        ),
                                )
                                .child(
                                    view()
                                        .w(px(320.0))
                                        .flex_col()
                                        .gap(px(10.0))
                                        .p(px(16.0))
                                        .bg(move || theme().sidebar)
                                        .border_l_1()
                                        .border_color(move || theme().border)
                                        .child(welcome_heading("键盘快捷键"))
                                        .child(shortcut_row("Ctrl+O", "打开文件夹"))
                                        .child(shortcut_row("Ctrl+S", "保存"))
                                        .child(shortcut_row("Ctrl+B / F7", "构建"))
                                        .child(shortcut_row("F5", "构建并运行 / 继续"))
                                        .child(shortcut_row("F9", "切换断点"))
                                        .child(shortcut_row("F10 / F8", "单步跳过 / 进入"))
                                        .child(shortcut_row("Shift+F8", "单步跳出"))
                                        .child(shortcut_row("Ctrl+F", "查找替换"))
                                        .child(shortcut_row("F12", "跳转到定义")),
                                ),
                        ),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .h(px(24.0))
                .px(px(10.0))
                .bg(move || theme().sidebar)
                .border_t_1()
                .border_color(move || theme().border)
                .child(text("就绪").text_size(px(11.5)).text_color(move || theme().muted_foreground))
                .child(view().flex_1())
                .child(text("VoiletBuilder 工程 (voilet.toml) · CMake · Makefile · 单文件 C").text_size(px(11.5)).text_color(move || theme().muted_foreground)),
        )
}

fn welcome_heading(title: &'static str) -> View {
    view().pb(px(4.0)).child(text(title).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(move || theme().muted_foreground))
}



fn big_action(icon: &'static str, title: &'static str, sub: &'static str, keys: &'static str, on: impl Fn() + 'static) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .h(px(56.0))
        .px(px(10.0))
        .rounded(px(4.0))
        .cursor_pointer()
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.bg(move || theme().accent))
        .on_press(move || on())
        .child(ico(icon, 20.0).text_color(move || theme().ring))
        .child(
            view()
                .flex_1()
                .flex_col()
                .gap(px(2.0))
                .child(text(title).text_size(px(13.5)).font_weight(FontWeight::MEDIUM))
                .child(text(sub).text_size(px(12.0)).text_color(move || theme().muted_foreground)),
        )
        .when(!keys.is_empty(), |s| s.child(shortcut_hint(keys)))
}

fn shortcut_row(keys: &'static str, what: &'static str) -> impl IntoElement {
    view()
        .flex_row()
        .justify_between()
        .items_center()
        .child(text(what).text_size(px(12.5)))
        .child(shortcut_hint(keys))
}

fn workspace(ctl: &Ctl) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(action_bar(ctl))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .child(nav_rail(ctl))
                .child(when(
                    {
                        let model = ctl.model;
                        move || model.with(|m| m.sidebar_open)
                    },
                    {
                        let ctl = ctl.clone();
                        move || sidebar(&ctl).into_element()
                    },
                ))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .child(editor_card(ctl))
                        .child(when(
                            {
                                let model = ctl.model;
                                move || model.with(|m| m.bottom_open)
                            },
                            {
                                let ctl = ctl.clone();
                                move || bottom_panel(&ctl).into_element()
                            },
                        )),
                ),
        )
        .child(status_bar(ctl))
}

fn tip(label: &'static str) -> View {
    view()
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().popover)
        .child(text(label).text_size(px(12.0)).text_color(move || theme().foreground))
}

fn rail_item(name: &'static str, label: &'static str, on: impl Fn() + 'static) -> View {
    view()
        .w(px(42.0))
        .h(px(40.0))
        .items_center()
        .justify_center()
        .cursor_pointer()
        .tooltip(tip(label))
        .on_press(move || on())
        .child(
            view()
                .w(px(32.0))
                .h(px(32.0))
                .rounded(px(4.0))
                .items_center()
                .justify_center()
                .hover(|s| s.bg(move || theme().sidebar_accent))
                .active(|s| s.bg(move || theme().accent))
                .child(ico(name, 19.0).text_color(move || theme().muted_foreground)),
        )
}

fn theme_button(ctl: &Ctl) -> View {
    let c = ctl.clone();
    let model = ctl.model;
    view()
        .w(px(32.0))
        .h(px(32.0))
        .rounded(px(4.0))
        .items_center()
        .justify_center()
        .cursor_pointer()
        .tooltip(tip("切换深色 / 浅色主题"))
        .hover(|s| s.bg(move || theme().sidebar_accent))
        .active(|s| s.bg(move || theme().accent))
        .on_press(move || c.toggle_theme())
        .child(dynamic(move || {
            let name = if model.with(|m| m.dark) { "sun" } else { "moon" };
            ico(name, 18.0).text_color(move || theme().muted_foreground).into_element()
        }))
}

fn rail_button(ctl: &Ctl, item: RailItem, name: &'static str, label: &'static str) -> impl IntoElement {
    let c = ctl.clone();
    let model = ctl.model;
    let selected = move || model.with(|m| m.rail == item && m.sidebar_open);
    view()
        .w(px(42.0))
        .h(px(42.0))
        .flex_row()
        .items_center()
        .cursor_pointer()
        .tooltip(tip(label))
        .on_press(move || c.show_rail(item))
        .child(
            view()
                .w(px(2.0))
                .h(px(26.0))
                .bg(move || if selected() { theme().primary } else { theme().primary.opacity(0.0) }),
        )
        .child(view().w(px(3.0)))
        .child(
            view()
                .w(px(32.0))
                .h(px(32.0))
                .rounded(px(4.0))
                .items_center()
                .justify_center()
                .bg(move || if selected() { theme().sidebar_primary } else { theme().sidebar.opacity(0.0) })
                .hover(move |s| s.bg(move || if selected() { theme().sidebar_primary } else { theme().sidebar_accent }))
                .active(|s| s.bg(move || theme().accent))
                .child(ico(name, 19.0).text_color(move || if selected() { theme().ring } else { theme().muted_foreground })),
        )
}

fn nav_rail(ctl: &Ctl) -> impl IntoElement {
    let c_term = ctl.clone();
    let c_close = ctl.clone();
    view()
        .w(px(43.0))
        .flex_shrink_0()
        .flex_col()
        .items_start()
        .gap(px(2.0))
        .py(px(4.0))
        .bg(move || theme().sidebar)
        .border_r_1()
        .border_color(move || theme().border)
        .child(rail_button(ctl, RailItem::Explorer, "files", "项目"))
        .child(rail_button(ctl, RailItem::Search, "search", "搜索"))
        .child(rail_button(ctl, RailItem::Debug, "bug", "调试"))
        .child(rail_item("terminal", "终端", move || {
            c_term.ensure_terminal();
            c_term.model.update(|m| {
                if m.bottom_open && m.bottom_tab == BottomTab::Terminal {
                    m.bottom_open = false;
                } else {
                    m.bottom_open = true;
                    m.bottom_tab = BottomTab::Terminal;
                }
            });
        }))
        .child(view().flex_1())
        .child(view().w(px(42.0)).items_center().child(theme_button(ctl)))
        .child(rail_item("closeproject", "关闭项目", move || c_close.close_project()))
}

fn sidebar(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let rail = computed(move || model.with(|m| m.rail));
    let ctl2 = ctl.clone();
    view()
        .w(px(250.0))
        .flex_shrink_0()
        .flex_col()
        .bg(move || theme().sidebar)
        .border_r_1()
        .border_color(move || theme().border)
        .overflow_hidden()
        .child(dynamic(move || {
            let r = rail.get();
            untracked(|| match r {
                RailItem::Explorer => explorer(&ctl2).into_element(),
                RailItem::Search => search_panel(&ctl2).into_element(),
                RailItem::Debug => debug_panel(&ctl2).into_element(),
            })
        }))
}

fn panel_title(title: impl Into<SharedString>) -> impl IntoElement {
    let title: SharedString = title.into();
    text(title).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD)
}

fn icon_button(icon: &'static str, label: &'static str, on: impl Fn() + 'static) -> impl IntoElement {
    let name = match icon {
        "＋" => "fileplus",
        "⊞" => "folderplus",
        "⟳" => "refresh",
        "…" => "folderopen",
        "✎" => "edit",
        "✕" if label == "删除" => "trash",
        "✕" => "close",
        "⌫" => "clear",
        "⌄" => "down",
        other => other,
    };
    view()
        .w(px(24.0))
        .h(px(22.0))
        .flex_shrink_0()
        .rounded(px(3.0))
        .items_center()
        .justify_center()
        .cursor_pointer()
        .tooltip(tip(label))
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.bg(move || theme().secondary))
        .on_press(move || on())
        .child(ico(name, 14.0).text_color(move || theme().muted_foreground))
}

fn file_icon(path: &Path) -> &'static str {
    match language_for_path(path) {
        "c" | "cpp" => "filecode",
        "cmake" | "make" => "buildfile",
        _ => "file",
    }
}

fn explorer(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c_file = ctl.clone();
    let c_dir = ctl.clone();
    let c_refresh = ctl.clone();
    let c_open = ctl.clone();
    let root_name = model.with(|m| {
        m.root.as_ref().and_then(|r| r.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
    });
    let kind = model.with(|m| m.vb.as_ref().map(|vb| vb.project.category.label()).unwrap_or_else(|| m.kind.label()));
    let ctl_rows = ctl.clone();
    view()
        .flex_1()
        .flex_col()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .h(px(32.0))
                .flex_shrink_0()
                .px(px(10.0))
                .border_b_1()
                .border_color(move || theme().border)
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(panel_title(root_name))
                        .child(text(kind).text_size(px(11.0)).text_color(move || theme().muted_foreground)),
                )
                .child(
                    view()
                        .flex_row()
                        .child(icon_button("＋", "新建文件 / 添加文件", move || {
                            if c_file.model.with(|m| m.vb.is_some()) {
                                c_file.add_files_to_folder();
                            } else {
                                let t = c_file.model.with(|m| m.root.clone());
                                c_file.open_dialog(DialogKind::NewFile, t);
                            }
                        }))
                        .child(icon_button("⊞", "新建文件夹", move || {
                            if c_dir.model.with(|m| m.vb.is_some()) {
                                c_dir.open_dialog(DialogKind::NewVirtFolder, None);
                            } else {
                                let t = c_dir.model.with(|m| m.root.clone());
                                c_dir.open_dialog(DialogKind::NewFolder, t);
                            }
                        }))
                        .child(icon_button("⟳", "刷新", move || c_refresh.model.update(|m| m.refresh_tree())))
                        .child(icon_button("…", "打开其他文件夹", move || c_open.pick_folder())),
                ),
        )
        .child(
            scroll().flex_1().child(dynamic(move || {
                let entries = model.with(|m| m.tree.clone());
                let selected = model.with(|m| m.selected.clone());
                let ctl = ctl_rows.clone();
                view()
                    .flex_col()
                    .px(px(4.0))
                    .py(px(4.0))
                    .children(entries.into_iter().map(move |e| tree_row(ctl.clone(), e, selected.clone())))
            })),
        )
}

fn tree_row(ctl: Ctl, e: crate::project::TreeEntry, selected: Option<PathBuf>) -> impl IntoElement {
    let row_virt_folder = e.virt_folder.clone();
    let row_virt_stored = e.virt_stored.clone();
    let is_sel = selected.as_ref() == Some(&e.path);
    let c = ctl.clone();
    let path = e.path.clone();
    let is_dir = e.is_dir;
    let hovered = signal(false);
    let action_path = e.path.clone();
    view()
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .h(px(24.0))
        .flex_shrink_0()
        .pl(px(6.0 + e.depth as f32 * 14.0))
        .pr(px(4.0))
        .rounded(px(3.0))
        .cursor_pointer()
        .when(is_sel, |s| s.bg(move || theme().secondary))
        .hover(move |s| s.bg(move || if is_sel { theme().secondary } else { theme().sidebar_accent }))
        .active(|s| s.bg(move || theme().accent))
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .on_press(move || {
            let virt = c.model.with(|m| m.vb.as_ref().and_then(|vb| vb.folder_id_of(&path)));
            if let Some(id) = virt {
                c.model.update(|m| {
                    m.selected_folder = Some(id);
                    if !m.expanded.remove(&path) {
                        m.expanded.insert(path.clone());
                    }
                    m.refresh_tree();
                });
            } else if is_dir {
                c.model.update(|m| {
                    if !m.expanded.remove(&path) {
                        m.expanded.insert(path.clone());
                    }
                    m.refresh_tree();
                });
            } else {
                c.open_file_path(path.clone());
            }
        })
        .child(
            view().w(px(12.0)).flex_shrink_0().children(is_dir.then(|| {
                ico(if e.is_expanded { "down" } else { "right" }, 12.0).text_color(move || theme().muted_foreground)
            })),
        )
        .child(ico(
            if is_dir { if e.is_expanded { "folderopen" } else { "folder" } } else { file_icon(&e.path) },
            15.0,
        ).text_color(move || if is_dir || is_sel { theme().ring } else { theme().muted_foreground }))
        .child(text(e.name.clone()).text_size(px(12.5)).flex_1().truncate())
        .child(dynamic(move || {
            if hovered.get() {
                let c_ren = ctl.clone();
                let c_del = ctl.clone();
                let p1 = action_path.clone();
                let p2 = action_path.clone();
                let row_folder = row_virt_folder.clone();
                let row_stored = row_virt_stored.clone();
                view()
                    .flex_row()
                    .items_center()
                    .child(icon_button("edit", "重命名", move || {
                        let virt = c_ren.model.with(|m| m.vb.as_ref().and_then(|vb| vb.folder_id_of(&p1)));
                        if let Some(id) = virt {
                            c_ren.model.update(|m| m.selected_folder = Some(id));
                            c_ren.open_dialog(DialogKind::RenameVirtFolder, Some(p1.clone()));
                        } else if c_ren.model.with(|m| m.vb.is_some()) {
                            c_ren.status("虚拟文件夹中的文件请在磁盘上重命名后重新添加");
                        } else {
                            c_ren.open_dialog(DialogKind::Rename, Some(p1.clone()));
                        }
                    }))
                    .child(icon_button("trash", "删除", move || {
                        let virt = c_del.model.with(|m| m.vb.as_ref().and_then(|vb| vb.folder_id_of(&p2)));
                        if let Some(id) = virt {
                            c_del.model.update(|m| m.selected_folder = Some(id));
                            c_del.open_dialog(DialogKind::DeleteVirtFolder, Some(p2.clone()));
                        } else if c_del.model.with(|m| m.vb.is_some()) {
                            let stored = row_stored.clone().unwrap_or_else(|| c_del.model.with(|m| m.vb.as_ref().unwrap().store_path(&p2)));
                            let folder = row_folder.clone();
                            c_del.model.update(|m| {
                                m.selected_stored = Some(stored);
                                m.selected_folder = folder;
                            });
                            c_del.open_dialog(DialogKind::RemoveVirtFile, Some(p2.clone()));
                        } else {
                            c_del.open_dialog(DialogKind::Delete, Some(p2.clone()));
                        }
                    }))
                    .into_element()
            } else {
                view().into_element()
            }
        }))
}

fn search_panel(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c = ctl.clone();
    let c2 = ctl.clone();
    let ctl_hits = ctl.clone();
    view()
        .flex_1()
        .flex_col()
        .gap(px(8.0))
        .p(px(10.0))
        .child(panel_title("在项目中搜索"))
        .child(
            text_field(model.with(|m| m.search_query.clone()), "输入关键字后回车")
                .on_change(move |v: &str| {
                    let v = v.to_string();
                    model.update(|m| m.search_query = v);
                })
                .on_submit(move |_: &str| c.run_search()),
        )
        .child(btn("搜索", BtnKind::Tonal, move || c2.run_search()))
        .child(
            scroll().flex_1().child(dynamic(move || {
                let hits = model.with(|m| m.search_hits.clone());
                let root = model.with(|m| m.root.clone());
                let ctl = ctl_hits.clone();
                if hits.is_empty() {
                    return view()
                        .p(px(8.0))
                        .child(text("没有结果").text_size(px(13.0)).text_color(move || theme().muted_foreground))
                        .into_element();
                }
                view()
                    .flex_col()
                    .gap(px(4.0))
                    .children(hits.into_iter().map(move |h| {
                        let c = ctl.clone();
                        let p = h.path.clone();
                        let line = h.line;
                        let rel = root
                            .as_ref()
                            .and_then(|r| h.path.strip_prefix(r).ok())
                            .map(|r| r.display().to_string())
                            .unwrap_or_else(|| h.path.display().to_string());
                        view()
                            .flex_col()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(move || theme().muted))
                            .active(|s| s.opacity(0.75))
                            .on_press(move || c.goto(p.clone(), line))
                            .child(text(format!("{rel}:{line}")).text_size(px(12.0)).text_color(move || theme().primary))
                            .child(text(h.text.clone()).text_size(px(12.0)).truncate().font_family("monospace"))
                    }))
                    .into_element()
            })),
        )
}

fn debug_panel(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c_start = ctl.clone();
    let c_cont = ctl.clone();
    let c_over = ctl.clone();
    let c_into = ctl.clone();
    let c_out = ctl.clone();
    let c_pause = ctl.clone();
    let c_stop = ctl.clone();
    view()
        .flex_1()
        .flex_col()
        .gap(px(8.0))
        .p(px(10.0))
        .child(panel_title("调试"))
        .child(dynamic(move || {
            let (debugging, stopped) = model.with(|m| (m.debugging, m.debug_stopped));
            if !debugging {
                let c = c_start.clone();
                return view()
                    .flex_col()
                    .gap(px(8.0))
                    .child(btn("开始调试", BtnKind::Filled, move || c.start_debug()))
                    .child(text("点击行号或按 F9 设置断点。").text_size(px(12.0)).text_color(move || theme().muted_foreground))
                    .into_element();
            }
            let (a, b, cc, d, e, f) = (c_cont.clone(), c_over.clone(), c_into.clone(), c_out.clone(), c_pause.clone(), c_stop.clone());
            view()
                .flex_col()
                .gap(px(8.0))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(btn(if stopped { "▶ 继续" } else { "▶ 运行中" }, BtnKind::Filled, move || {
                            if let Some(g) = a.services.borrow().gdb.as_ref() {
                                let _ = g.continue_exec();
                            }
                        }))
                        .child(btn("暂停", BtnKind::Tonal, move || e.debug_pause()))
                        .child(btn("跳过 F10", BtnKind::Tonal, move || b.debug_step(StepKind::Over)))
                        .child(btn("↓ 进入 F8", BtnKind::Tonal, move || cc.debug_step(StepKind::Into)))
                        .child(btn("↑ 跳出", BtnKind::Tonal, move || d.debug_step(StepKind::Out)))
                        .child(btn("■ 停止", BtnKind::Danger, move || f.stop_all())),
                )
                .into_element()
        }))
        .child(text("调用栈").text_size(px(13.0)).font_weight(FontWeight::MEDIUM).mt(px(6.0)))
        .child(dynamic({
            let ctl = ctl.clone();
            move || {
                let frames = model.with(|m| m.frames.clone());
                if frames.is_empty() {
                    return text(if model.with(|m| m.debugging) { "运行中…" } else { "未在调试" })
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground)
                        .into_element();
                }
                view()
                    .flex_col()
                    .gap(px(2.0))
                    .children(frames.into_iter().map(|f| {
                        let c = ctl.clone();
                        let file = f.file.clone();
                        let line = f.line;
                        view()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(move || theme().muted))
                            .on_press(move || {
                                if let (Some(file), Some(line)) = (file.clone(), line) {
                                    c.goto(file, line);
                                }
                            })
                            .child(text(format!("#{lvl} {func}  {loc}", lvl = f.level, func = f.func, loc = f.line.map(|l| format!(":{l}")).unwrap_or_default())).text_size(px(12.0)).font_family("monospace"))
                    }))
                    .into_element()
            }
        }))
        .child(text("局部变量").text_size(px(13.0)).font_weight(FontWeight::MEDIUM).mt(px(6.0)))
        .child(dynamic(move || {
            let locals = model.with(|m| m.locals.clone());
            if locals.is_empty() {
                return text("—").text_size(px(12.0)).text_color(move || theme().muted_foreground).into_element();
            }
            view()
                .flex_col()
                .gap(px(2.0))
                .children(locals.into_iter().map(|l| {
                    view()
                        .flex_row()
                        .justify_between()
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(4.0))
                        .bg(move || theme().muted)
                        .child(text(format!("{n}", n = l.name)).text_size(px(12.0)).font_family("monospace"))
                        .child(text(l.value.clone()).text_size(px(12.0)).font_family("monospace").text_color(move || theme().ring))
                }))
                .into_element()
        }))
        .child(text("断点").text_size(px(13.0)).font_weight(FontWeight::MEDIUM).mt(px(6.0)))
        .child(dynamic({
            let ctl = ctl.clone();
            move || {
                let mut bps: Vec<(PathBuf, usize)> = model.with(|m| m.breakpoints.iter().cloned().collect());
                bps.sort();
                if bps.is_empty() {
                    return text("暂无断点").text_size(px(12.0)).text_color(move || theme().muted_foreground).into_element();
                }
                view()
                    .flex_col()
                    .gap(px(2.0))
                    .children(bps.into_iter().map(|(p, l)| {
                        let c = ctl.clone();
                        let p2 = p.clone();
                        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px(px(10.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(move || theme().muted))
                            .on_press(move || c.goto(p2.clone(), l))
                            .child(text(format!("{name}:{l}")).text_size(px(12.0)).text_color(move || theme().destructive))
                    }))
                    .into_element()
            }
        }))
}

fn toolbar_separator() -> View {
    view().w(px(1.0)).h(px(18.0)).mx(px(4.0)).flex_shrink_0().bg(move || theme().border)
}

fn action_bar(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c_build = ctl.clone();
    let c_run = ctl.clone();
    let c_dbg = ctl.clone();
    let c_stop = ctl.clone();
    let c_clean = ctl.clone();
    let c_save = ctl.clone();
    let c_mode = ctl.clone();
    let c_cc = ctl.clone();
    view()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap(px(4.0))
        .h(px(40.0))
        .px(px(10.0))
        .bg(move || theme().sidebar)
        .border_b_1()
        .border_color(move || theme().border)
        .child(logo(22.0))
        .child(view().px(px(2.0)).child(text("VoiletBuilder").text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD)))
        .child(toolbar_separator())
        .child(tool_btn(Some("save"), "保存", BtnKind::Text, move || c_save.save_active()))
        .child(toolbar_separator())
        .child(tool_btn(Some("hammer"), "构建", BtnKind::Text, move || c_build.build(false)))
        .child(tool_btn(Some("play"), "运行", BtnKind::Filled, move || c_run.build(true)))
        .child(tool_btn(Some("bug"), "调试", BtnKind::Text, move || c_dbg.start_debug()))
        .child(tool_btn(Some("stop"), "停止", BtnKind::Text, move || c_stop.stop_all()))
        .child(toolbar_separator())
        .child(tool_btn(Some("clean"), "清理", BtnKind::Text, move || c_clean.clean()))
        .child(tool_btn(Some("refresh"), "重新构建", BtnKind::Text, {
            let c = ctl.clone();
            move || {
                if c.model.with(|m| m.vb.is_some()) {
                    c.build_vb(false, true);
                } else {
                    c.clean();
                    c.build(false);
                }
            }
        }))
        .child(tool_btn(Some("compiler"), "编译器", BtnKind::Text, {
            let c = ctl.clone();
            move || c.show_panel(Panel::Compilers)
        }))
        .child(tool_btn(Some("buildfile"), "构建设置", BtnKind::Text, {
            let c = ctl.clone();
            move || c.show_panel(Panel::Settings)
        }))
        .child(view().flex_1())
        .child(dynamic({
            let ctl = ctl.clone();
            let c_mode = c_mode.clone();
            let c_cc = c_cc.clone();
            move || {
                let vb_info = model.with(|m| {
                    m.vb.as_ref().map(|vb| {
                        let cfg = vb.active();
                        let configs: Vec<String> = vb.configs.iter().map(|c| c.name.clone()).collect();
                        let active = cfg.name.clone();
                        let bound = match cfg.compiler_kind() {
                            Some(k) if !cfg.compiler_version.is_empty() => format!("{} {}", k.label(), cfg.compiler_version),
                            Some(k) => k.label().to_string(),
                            None => "未绑定编译器".into(),
                        };
                        (configs, active, bound)
                    })
                });
                if let Some((configs, active, bound)) = vb_info {
                    let c_open = ctl.clone();
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .p(px(2.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(move || theme().border)
                                .bg(move || theme().card)
                                .children(configs.into_iter().map({
                                    let c_cfg = ctl.clone();
                                    move |name| {
                                    let c = c_cfg.clone();
                                    let chosen = name == active;
                                    let n2 = name.clone();
                                    view()
                                        .px(px(10.0))
                                        .h(px(22.0))
                                        .rounded(px(3.0))
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .bg(move || if chosen { theme().secondary } else { theme().muted.opacity(0.0) })
                                        .hover(move |s| s.bg(move || if chosen { theme().secondary } else { theme().muted }))
                                        .active(|s| s.opacity(0.75))
                                        .on_press(move || c.select_config(n2.clone()))
                                        .child(text(name).text_size(px(12.0)).text_color(move || if chosen { theme().secondary_foreground } else { theme().muted_foreground }))
                                }})),
                        )
                        .child(
                            view()
                                .flex_row()
                                .gap(px(6.0))
                                .px(px(9.0))
                                .h(px(28.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(move || theme().border)
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .tooltip(tip("当前构建配置绑定的编译器，点击打开构建设置"))
                                .bg(move || theme().card)
                                .hover(|s| s.bg(move || theme().muted))
                                .active(|s| s.bg(move || theme().accent))
                                .on_press(move || c_open.show_panel(Panel::Settings))
                                .child(ico("compiler", 14.0).text_color(move || theme().primary))
                                .child(text(bound).text_size(px(12.0))),
                        )
                        .into_element()
                } else {
                    let c_mode = c_mode.clone();
                    let c_cc = c_cc.clone();
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .p(px(2.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(move || theme().border)
                                .bg(move || theme().card)
                                .children([BuildMode::Debug, BuildMode::Release].into_iter().map(move |mode| {
                                    let c = c_mode.clone();
                                    let chosen = move || model.with(|m| m.config.mode == mode);
                                    view()
                                        .px(px(10.0))
                                        .h(px(22.0))
                                        .rounded(px(3.0))
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .bg(move || if chosen() { theme().secondary } else { theme().muted.opacity(0.0) })
                                        .hover(move |s| s.bg(move || if chosen() { theme().secondary } else { theme().muted }))
                                        .active(|s| s.opacity(0.75))
                                        .on_press(move || c.model.update(|m| m.config.mode = mode))
                                        .child(text(mode.label()).text_size(px(12.0)).text_color(move || if chosen() { theme().secondary_foreground } else { theme().muted_foreground }))
                                })),
                        )
                        .child(
                            view()
                                .flex_row()
                                .gap(px(6.0))
                                .px(px(9.0))
                                .h(px(28.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(move || theme().border)
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .tooltip(tip("切换编译器：auto / gcc / clang"))
                                .bg(move || theme().card)
                                .hover(|s| s.bg(move || theme().muted))
                                .active(|s| s.bg(move || theme().accent))
                                .on_press(move || {
                                    c_cc.model.update(|m| {
                                        m.config.compiler = match m.config.compiler.as_str() {
                                            "auto" => "gcc".into(),
                                            "gcc" => "clang".into(),
                                            _ => "auto".into(),
                                        };
                                        m.toolchain = DetectedToolchain::detect();
                                    });
                                })
                                .child(ico("compiler", 14.0).text_color(move || theme().muted_foreground))
                                .child(text(move || model.with(|m| format!("编译器: {c}", c = m.config.compiler))).text_size(px(12.0)))
                                .child(ico("refresh", 12.0).text_color(move || theme().muted_foreground)),
                        )
                        .child(toolbar_separator())
                        .child(
                            view()
                                .px(px(4.0))
                                .child(text(move || model.with(|m| m.toolchain.summary())).text_size(px(12.0)).text_color(move || theme().muted_foreground)),
                        )
                        .into_element()
                }
            }
        }))
}

fn editor_card(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let ed_key = computed(move || model.with(|m| (m.active.is_some(), m.editor_epoch)));
    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .bg(move || theme().card)
        .overflow_hidden()
        .child(tab_bar(ctl))
        .child(when(
            move || model.with(|m| m.find_open),
            {
                let ctl = ctl.clone();
                move || find_bar(&ctl).into_element()
            },
        ))
        .child(dynamic({
            let ctl = ctl.clone();
            move || {
                let (has_active, _epoch) = ed_key.get();
                untracked(|| {
                    if has_active {
                        code_editor(&ctl).into_element()
                    } else {
                        empty_editor(&ctl).into_element()
                    }
                })
            }
        }))
}

fn tab_bar(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let ctl2 = ctl.clone();
    view()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .h(px(32.0))
        .bg(move || theme().sidebar)
        .border_b_1()
        .border_color(move || theme().border)
        .child(scroll().horizontal().flex_1().child(dynamic(move || {
            let tabs = model.with(|m| m.tabs.clone());
            let active = model.with(|m| m.active);
            let ctl = ctl2.clone();
            view().flex_row().children(tabs.into_iter().enumerate().map(move |(i, t)| {
                let c = ctl.clone();
                let cc = ctl.clone();
                let is_active = active == Some(i);
                let dirty = t.dirty();
                view()
                    .flex_col()
                    .flex_shrink_0()
                    .h(px(32.0))
                    .overflow_hidden()
                    .border_r_1()
                    .border_color(move || theme().border)
                    .child(view().h(px(2.0)).flex_shrink_0().bg(move || if is_active { theme().primary } else { theme().sidebar }))
                    .child(view()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(30.0))
                    .pl(px(10.0))
                    .pr(px(4.0))
                    .cursor_pointer()
                    .bg(move || if is_active { theme().card } else { theme().sidebar })
                    .hover(move |s| s.bg(move || if is_active { theme().card } else { theme().muted }))
                    .active(|s| s.bg(move || theme().card))
                    .on_press(move || c.activate_tab(i))
                    .child(ico(file_icon(&t.path), 14.0).text_color(move || if is_active { theme().ring } else { theme().muted_foreground }))
                    .child(text(t.name()).text_size(px(12.5)).text_color(move || if is_active { theme().foreground } else { theme().muted_foreground }))
                    .when(dirty, |s| s.child(view().w(px(6.0)).h(px(6.0)).rounded(px(3.0)).bg(move || theme().ring)))
                    .child(icon_button("close", "关闭", move || cc.close_tab(i))))
            }))
        })))
}

fn empty_editor(ctl: &Ctl) -> impl IntoElement {
    let c = ctl.clone();
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .child(text("从左侧项目树选择一个文件开始编辑").text_size(px(13.0)).text_color(move || theme().muted_foreground))
        .child(btn("打开文件", BtnKind::Tonal, move || c.pick_file()))
}

fn find_bar(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c_next = ctl.clone();
    let c_prev = ctl.clone();
    let c_rep = ctl.clone();
    let c_all = ctl.clone();
    let c_close = ctl.clone();
    let c_q = ctl.clone();
    view()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .px(px(10.0))
        .py(px(4.0))
        .bg(move || theme().sidebar)
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            text_field(model.with(|m| m.find_query.clone()), "查找")
                .w(px(220.0))
                .auto_focus(true)
                .on_change(move |v: &str| {
                    let v = v.to_string();
                    model.update(|m| m.find_query = v);
                    c_q.apply_find();
                })
                .on_submit({ let c = c_next.clone(); move |_: &str| c.find_next(true) }),
        )
        .child(
            text_field(model.with(|m| m.replace_text.clone()), "替换为")
                .w(px(200.0))
                .on_change(move |v: &str| {
                    let v = v.to_string();
                    model.update(|m| m.replace_text = v);
                }),
        )
        .child(text(move || model.with(|m| m.find_status.clone())).text_size(px(12.0)).text_color(move || theme().muted_foreground))
        .child(btn("上一个", BtnKind::Text, move || c_prev.find_next(false)))
        .child(btn("下一个", BtnKind::Text, { let c = c_next.clone(); move || c.find_next(true) }))
        .child(btn("替换", BtnKind::Tonal, move || c_rep.replace_one()))
        .child(btn("全部替换", BtnKind::Tonal, move || c_all.replace_all()))
        .child(icon_button("✕", "关闭查找", move || c_close.model.update(|m| m.find_open = false)))
}

fn severity_of(s: DiagSeverity) -> EditorDiagnosticSeverity {
    match s {
        DiagSeverity::Error => EditorDiagnosticSeverity::Error,
        DiagSeverity::Warning => EditorDiagnosticSeverity::Warning,
        DiagSeverity::Note => EditorDiagnosticSeverity::Info,
    }
}

fn completion_kind(k: u64) -> EditorCompletionKind {
    match k {
        2 | 3 => EditorCompletionKind::Function,
        4 => EditorCompletionKind::Constructor,
        5 => EditorCompletionKind::Field,
        6 => EditorCompletionKind::Variable,
        7 => EditorCompletionKind::Class,
        8 => EditorCompletionKind::Interface,
        9 => EditorCompletionKind::Module,
        14 => EditorCompletionKind::Keyword,
        21 => EditorCompletionKind::Constant,
        22 => EditorCompletionKind::Class,
        _ => EditorCompletionKind::Text,
    }
}

fn code_editor(ctl: &Ctl) -> impl IntoElement {
    let (path, value, _epoch) = ctl.model.with(|m| {
        let t = m.active_tab().cloned();
        (t.as_ref().map(|t| t.path.clone()), t.map(|t| t.text).unwrap_or_default(), m.editor_epoch)
    });
    let lang = path.as_deref().map(language_for_path).unwrap_or("c");
    let lang = if lang == "make" { "makefile" } else { lang };

    let model = ctl.model;
    let path_diag = path.clone();
    let diagnostics = move || {
        model.with(|m| {
            let Some(p) = &path_diag else { return Vec::new() };
            let mut out = Vec::new();
            let mut all: Vec<CompilerDiagnostic> = m.compiler_diags.iter().filter(|d| &d.file == p).cloned().collect();
            if let Some(l) = m.lsp_diags.get(p) {
                all.extend(l.iter().cloned());
            }
            for d in all {
                let line = d.line.saturating_sub(1) as u32;
                let col = d.column.saturating_sub(1) as u32;
                let mut diag = EditorDiagnostic::default();
                diag.range = EditorRange::new(EditorPosition::new(line, col), EditorPosition::new(line, col + 1));
                diag.severity = severity_of(d.severity);
                diag.message = d.message.clone().into();
                diag.source = Some(d.source.clone().into());
                out.push(diag);
            }
            out
        })
    };

    let path_dec = path.clone();
    let decorations = move || {
        model.with(|m| {
            let mut out = Vec::new();
            let Some(p) = &path_dec else { return out };
            for (bp, line) in &m.breakpoints {
                if bp == p {
                    let l = line.saturating_sub(1) as u32;
                    let mut mark = EditorGutterMark::default();
                    mark.class = Some("bg-red-500 rounded-full".into());
                    let mut dec = EditorDecoration::default();
                    dec.range = EditorRange::new(EditorPosition::new(l, 0), EditorPosition::new(l, 0));
                    dec.gutter = Some(mark);
                    out.push(dec);
                }
            }
            if let Some((f, l)) = &m.debug_location {
                if f == p {
                    let l = l.saturating_sub(1) as u32;
                    let mut mark = EditorGutterMark::default();
                    mark.class = Some("bg-amber-500".into());
                    let mut dec = EditorDecoration::default();
                    dec.range = EditorRange::new(EditorPosition::new(l, 0), EditorPosition::new(l, 0));
                    dec.line_class = Some("bg-amber-200/60".into());
                    dec.gutter = Some(mark);
                    out.push(dec);
                }
            }
            out
        })
    };

    let search = move || {
        model.with(|m| {
            if m.find_open && !m.find_query.is_empty() {
                let mut s = EditorSearch::default();
                s.query = m.find_query.clone().into();
                Some(s)
            } else {
                None
            }
        })
    };

    let c_change = ctl.clone();
    let c_bp = ctl.clone();
    let c_comp = ctl.clone();
    let c_hover = ctl.clone();
    let c_def = ctl.clone();
    let c_sel = ctl.clone();
    let path_bp = path.clone();
    let path_comp = path.clone();
    let path_hover = path.clone();

    // Keyed by epoch so switching tabs recreates the editor with the tab's text.
    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .child(
            editor()
                .component_ref(&ctl.ed)
                .flex_1()
                .default_value(value)
                .language(lang)
                .completion(true)
                .completion_trigger_characters(vec![".".into(), ">".into()])
                .diagnostics(diagnostics)
                .decorations(decorations)
                .search(search)
                .font_size(px(14.0))
                .on_change(move |v: &SharedString| {
                    let v = v.to_string();
                    let p = c_change.model.with(|m| m.active.and_then(|i| m.tabs.get(i)).map(|t| t.path.clone()));
                    c_change.model.update(|m| {
                        if let Some(i) = m.active {
                            if let Some(t) = m.tabs.get_mut(i) {
                                if t.text != v {
                                    t.text = v.clone();
                                }
                            }
                        }
                    });
                    if let (Some(p), Some(cl)) = (p, c_change.services.borrow().clangd.clone()) {
                        cl.did_change(&p, &v);
                    }
                })
                .on_selection_change(move |sels: &Vec<nsh_base::EditorSelection>| {
                    if let Some(s) = sels.last() {
                        let pos = (s.head.line as usize + 1, s.head.column as usize + 1);
                        c_sel.model.update(|m| m.cursor = pos);
                    }
                })
                .on_line_number_press(move |line: &u32| {
                    if let Some(p) = path_bp.clone() {
                        c_bp.toggle_breakpoint(p, *line as usize + 1);
                    }
                })
                .on_completion_request(move |req: &EditorCompletionRequest| {
                    let Some(p) = path_comp.clone() else { return };
                    let Some(cl) = c_comp.services.borrow().clangd.clone() else { return };
                    let api = c_comp.ed;
                    let (id, line, col) = (req.id, req.position.line, req.position.column);
                    spawn(async move {
                        let items = blocking(move || cl.completion(&p, line, col)).await.unwrap_or_default();
                        let items: Vec<EditorCompletionItem> = items
                            .into_iter()
                            .map(|c| {
                                let mut it = EditorCompletionItem::new(c.label.clone());
                                it.kind = Some(completion_kind(c.kind));
                                if !c.detail.is_empty() {
                                    it.detail = Some(c.detail.into());
                                }
                                it.insert_text = Some(c.insert_text.into());
                                it
                            })
                            .collect();
                        if let Some(api) = api.api::<EditorApi>() {
                            api.present_completions(id, items, None);
                        }
                    });
                })
                .on_hover(move |ev: &EditorHoverEvent| {
                    let Some(p) = path_hover.clone() else { return };
                    let Some(cl) = c_hover.services.borrow().clangd.clone() else { return };
                    let (line, col) = (ev.position.line, ev.position.column);
                    let c = c_hover.clone();
                    spawn(async move {
                        let h = blocking(move || cl.hover(&p, line, col)).await.ok().flatten();
                        c.model.update(|m| m.hover = h);
                    });
                })
                .on_hover_end({
                    let model = ctl.model;
                    move || model.update(|m| m.hover = None)
                })
                .on_definition_request(move |req: &EditorDefinitionRequest| {
                    if req.trigger != EditorDefinitionTrigger::Hover {
                        c_def.jump_definition(req.position.line, req.position.column);
                    }
                }),
        )
        .child(dynamic(move || {
            model.with(|m| m.hover.clone()).map(|h| {
                view()
                    .px(px(14.0))
                    .py(px(8.0))
                    .bg(move || theme().popover)
                    .border_t_1()
                    .border_color(move || theme().border)
                    .child(text(h).text_size(px(12.0)).font_family("monospace").text_color(move || theme().popover_foreground))
            })
        }))
}

fn bottom_tab_button(ctl: &Ctl, tab: BottomTab, label: impl Fn() -> String + 'static) -> impl IntoElement {
    let model = ctl.model;
    let c = ctl.clone();
    let active = move || model.with(|m| m.bottom_tab == tab);
    view()
        .px(px(12.0))
        .h(px(30.0))
        .items_center()
        .justify_center()
        .cursor_pointer()
        .border_b(px(2.0))
        .border_color(move || if active() { theme().primary } else { theme().primary.opacity(0.0) })
        .hover(|s| s.bg(move || theme().sidebar_accent))
        .active(|s| s.bg(move || theme().accent))
        .on_press(move || {
            if tab == BottomTab::Terminal {
                c.ensure_terminal();
            }
            c.model.update(|m| m.bottom_tab = tab);
        })
        .child(text(move || label()).text_size(px(12.0)).text_color(move || if active() { theme().foreground } else { theme().muted_foreground }))
}

fn bottom_panel(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c_close = ctl.clone();
    let c_clear = ctl.clone();
    let c_restart = ctl.clone();
    let m1 = model;
    let btab = computed(move || model.with(|m| m.bottom_tab));
    view()
        .h(px(220.0))
        .flex_col()
        .border_t_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .overflow_hidden()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(0.0))
                .h(px(30.0))
                .pr(px(6.0))
                .bg(move || theme().sidebar)
                .border_b_1()
                .border_color(move || theme().border)
                .child(bottom_tab_button(ctl, BottomTab::Output, || "构建输出".into()))
                .child(bottom_tab_button(ctl, BottomTab::Problems, move || {
                    m1.with(|m| format!("问题 ({e} 错误, {w} 警告)", e = m.error_count(), w = m.warning_count()))
                }))
                .child(bottom_tab_button(ctl, BottomTab::Terminal, || "终端".into()))
                .child(bottom_tab_button(ctl, BottomTab::DebugConsole, || "调试控制台".into()))
                .child(view().flex_1())
                .child(icon_button("⟳", "重启终端", move || c_restart.restart_terminal()))
                .child(icon_button("⌫", "清空", move || {
                    c_clear.model.update(|m| match m.bottom_tab {
                        BottomTab::DebugConsole => m.debug_console.clear(),
                        _ => m.output.clear(),
                    })
                }))
                .child(icon_button("⌄", "收起面板", move || c_close.model.update(|m| m.bottom_open = false))),
        )
        .child(dynamic({
            let ctl = ctl.clone();
            move || {
                let tab = btab.get();
                untracked(|| match tab {
                    BottomTab::Output => scroll()
                        .flex_1()
                        .child(
                            view().px(px(12.0)).py(px(8.0)).child(
                                text(move || model.with(|m| if m.output.is_empty() { "尚无输出。按 Ctrl+B 构建。".to_string() } else { m.output.clone() }))
                                    .font_family("monospace")
                                    .text_size(px(12.5)),
                            ),
                        )
                        .into_element(),
                    BottomTab::Problems => problems_list(&ctl).into_element(),
                    BottomTab::Terminal => terminal_view(&ctl).into_element(),
                    BottomTab::DebugConsole => debug_console(&ctl).into_element(),
                })
            }
        }))
}

fn problems_list(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let ctl2 = ctl.clone();
    scroll().flex_1().child(dynamic(move || {
        let probs = model.with(|m| m.all_problems());
        let root = model.with(|m| m.root.clone());
        if probs.is_empty() {
            return view()
                .p(px(16.0))
                .child(text("没有问题").text_size(px(13.0)).text_color(move || theme().muted_foreground))
                .into_element();
        }
        let ctl = ctl2.clone();
        view()
            .flex_col()
            .px(px(8.0))
            .pb(px(8.0))
            .children(probs.into_iter().map(move |d| {
                let c = ctl.clone();
                let p = d.file.clone();
                let line = d.line;
                let rel = root
                    .as_ref()
                    .and_then(|r| d.file.strip_prefix(r).ok())
                    .map(|r| r.display().to_string())
                    .unwrap_or_else(|| d.file.display().to_string());
                let (icon, _) = match d.severity {
                    DiagSeverity::Error => ("error", 0),
                    DiagSeverity::Warning => ("warning", 1),
                    DiagSeverity::Note => ("info", 2),
                };
                let is_err = d.severity == DiagSeverity::Error;
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(move || theme().muted))
                    .on_press(move || c.goto(p.clone(), line))
                    .child(ico(icon, 14.0).text_color(move || if is_err { theme().destructive } else { theme().ring }))
                    .child(text(d.message.clone()).text_size(px(12.5)).flex_1().truncate())
                    .child(text(format!("{rel}:{line}:{col}", col = d.column)).text_size(px(12.0)).text_color(move || theme().muted_foreground))
                    .child(text(d.source.clone()).text_size(px(11.0)).text_color(move || theme().muted_foreground))
            }))
            .into_element()
    }))
}

fn terminal_view(ctl: &Ctl) -> impl IntoElement {
    let c = ctl.clone();
    let c_resize = ctl.clone();
    let c_retry = ctl.clone();
    let model = ctl.model;
    let term_err = computed(move || model.with(|m| m.term_error.clone()));
    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_col()
        .px(px(8.0))
        .pb(px(8.0))
        .child(dynamic(move || {
            let err = term_err.get();
            let c_retry = c_retry.clone();
            untracked(move || {
                err.map(|msg| {
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(10.0))
                        .py(px(6.0))
                        .mb(px(6.0))
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(move || theme().destructive)
                        .bg(move || theme().muted)
                        .child(
                            text(msg)
                                .flex_1()
                                .text_size(px(12.5))
                                .text_color(move || theme().destructive),
                        )
                        .child(btn("重试", BtnKind::Tonal, move || c_retry.restart_terminal()))
                })
            })
        }))
        .child(
            view().flex_1().min_h(px(0.0)).child(
                terminal()
                    .component_ref(&ctl.term)
                    .size_full()
                    .font_size(px(13.0))
                    .on_data(move |d: &SharedString| {
                        if let Some(t) = c.services.borrow().term.clone() {
                            let _ = t.write(d.as_bytes());
                        }
                    })
                    .on_resize(move |ev: &TerminalEvent| {
                        if let (TerminalEvent::Resize(cols, rows), Some(t)) = (ev, c_resize.services.borrow().term.clone()) {
                            t.resize(*cols as u16, *rows as u16);
                        }
                    }),
            ),
        )
}

fn debug_console(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c = ctl.clone();
    view()
        .flex_1()
        .flex_col()
        .child(
            scroll().flex_1().child(
                view().px(px(12.0)).child(
                    text(move || model.with(|m| m.debug_console.clone())).font_family("monospace").text_size(px(12.5)),
                ),
            ),
        )
        .child(
            view().px(px(10.0)).pb(px(8.0)).child(
                text_field("", "输入 GDB 命令，例如 -exec-next 或 print x")
                    .on_submit(move |v: &str| c.send_gdb_console(v)),
            ),
        )
}

fn status_bar(ctl: &Ctl) -> impl IntoElement {
    let model = ctl.model;
    let c = ctl.clone();
    let cp = ctl.clone();
    view()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .gap(px(12.0))
        .h(px(24.0))
        .px(px(10.0))
        .bg(move || theme().sidebar)
        .border_t_1()
        .border_color(move || theme().border)
        .child(text(move || model.with(|m| m.status.clone())).text_size(px(11.5)).text_color(move || theme().muted_foreground))
        .child(view().flex_1())
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .h(px(22.0))
                .px(px(4.0))
                .rounded(px(3.0))
                .cursor_pointer()
                .tooltip(tip("显示问题"))
                .hover(|s| s.bg(move || theme().sidebar_accent))
                .active(|s| s.bg(move || theme().accent))
                .on_press(move || {
                    c.model.update(|m| {
                        m.bottom_open = true;
                        m.bottom_tab = BottomTab::Problems;
                    })
                })
                .child(ico("error", 13.0).text_color(move || theme().muted_foreground))
                .child(text(move || model.with(|m| m.error_count().to_string())).text_size(px(11.5)).text_color(move || theme().muted_foreground))
                .child(view().w(px(3.0)))
                .child(ico("warning", 13.0).text_color(move || theme().muted_foreground))
                .child(text(move || model.with(|m| m.warning_count().to_string())).text_size(px(11.5)).text_color(move || theme().muted_foreground)),
        )
        .child(text(move || model.with(|m| format!("行 {l}, 列 {c}", l = m.cursor.0, c = m.cursor.1))).text_size(px(11.5)).text_color(move || theme().muted_foreground))
        .child(text(move || model.with(|m| m.active_tab().map(|t| language_for_path(&t.path).to_uppercase()).unwrap_or_default())).text_size(px(11.5)).text_color(move || theme().muted_foreground))
        .child(text("UTF-8").text_size(px(11.5)).text_color(move || theme().muted_foreground))
        .child(
            view()
                .cursor_pointer()
                .px(px(3.0))
                .rounded(px(3.0))
                .hover(|s| s.bg(move || theme().sidebar_accent))
                .active(|s| s.bg(move || theme().accent))
                .on_press(move || cp.model.update(|m| m.bottom_open = !m.bottom_open))
                .child(text("面板").text_size(px(11.5)).text_color(move || theme().muted_foreground)),
        )
}

fn dialog_overlay(ctl: &Ctl) -> impl IntoElement + use<> {
    let Some(d) = ctl.model.with(|m| m.dialog.clone()) else { return view().into_element() };
    let model = ctl.model;
    let c_ok = ctl.clone();
    let c_cancel = ctl.clone();
    let c_ok2 = ctl.clone();
    let (title, hint, ok) = match d.kind {
        DialogKind::NewProject => ("新建项目", "项目名称（随后选择父目录）", "创建"),
        DialogKind::NewFile => ("新建文件", "文件名，例如 util.c", "创建"),
        DialogKind::NewFolder => ("新建文件夹", "文件夹名", "创建"),
        DialogKind::Rename => ("重命名", "新名称", "重命名"),
        DialogKind::Delete => ("删除", "确定要删除吗？此操作不可撤销。", "删除"),
        DialogKind::NewVirtFolder => ("新建虚拟文件夹", "文件夹名", "创建"),
        DialogKind::RenameVirtFolder => ("重命名虚拟文件夹", "新名称", "重命名"),
        DialogKind::DeleteVirtFolder => ("删除虚拟文件夹", "只从工程中移除这个虚拟文件夹，不会删除磁盘上的文件。", "移除"),
        DialogKind::RemoveVirtFile => ("从工程移除文件", "只从虚拟文件夹中移除，不会删除磁盘上的文件。", "移除"),
        DialogKind::AddVirtFileName => ("添加文件", "文件路径", "添加"),
    };
    let target_name = d.target.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let is_new_project = d.kind == DialogKind::NewProject;
    let is_delete = d.kind == DialogKind::Delete;
    {
        view()
            .absolute()
            .inset_0()
            .items_center()
            .justify_center()
            .bg(hsla(0.0, 0.0, 0.0, 0.35))
            .on_press(move || c_cancel.model.update(|m| m.dialog = None))
            .child(
                view()
                    .w(px(440.0))
                    .flex_col()
                    .gap(px(12.0))
                    .p(px(16.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().popover)
                    .text_color(move || theme().popover_foreground)
                    .on_press(|| {})
                    .child(text(title).text_size(px(15.0)).font_weight(FontWeight::MEDIUM))
                    .child(text(if is_delete { format!("确定要删除 “{target_name}” 吗？此操作不可撤销。") } else { hint.to_string() }).text_size(px(14.0)).text_color(move || theme().muted_foreground))
                    .child(if is_delete {
                        view().into_element()
                    } else {
                        text_field(d.value.clone(), hint)
                            .auto_focus(true)
                            .on_change(move |v: &str| {
                                let v = v.to_string();
                                model.update(|m| {
                                    if let Some(d) = m.dialog.as_mut() {
                                        d.value = v;
                                    }
                                });
                            })
                            .on_submit(move |_: &str| c_ok2.confirm_dialog())
                            .into_element()
                    })
                    .child(if is_new_project {
                        view()
                            .flex_row()
                            .gap(px(8.0))
                            .children([ProjectTemplate::SingleFile, ProjectTemplate::Makefile, ProjectTemplate::CMake].into_iter().map(move |t| {
                                view()
                                    .px(px(14.0))
                                    .h(px(34.0))
                                    .rounded(px(4.0))
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .bg(move || if model.with(|m| m.dialog.as_ref().map(|d| d.template) == Some(t)) { theme().secondary } else { theme().muted })
                                    .hover(|s| s.opacity(0.85))
                                    .on_press(move || {
                                        model.update(|m| {
                                            if let Some(d) = m.dialog.as_mut() {
                                                d.template = t;
                                            }
                                        })
                                    })
                                    .child(text(t.label()).text_size(px(13.0)))
                            }))
                            .into_element()
                    } else {
                        view().into_element()
                    })
                    .child(
                        view()
                            .flex_row()
                            .justify_end()
                            .gap(px(8.0))
                            .child(btn("取消", BtnKind::Text, {
                                let c = ctl.clone();
                                move || c.model.update(|m| m.dialog = None)
                            }))
                            .child(btn(ok, if is_delete { BtnKind::Danger } else { BtnKind::Filled }, move || c_ok.confirm_dialog())),
                    ),
            ).into_element()
    }
}
