use crate::theme::{M3ButtonKind, m3_badge, m3_button};
use crate::toolchain::DiagSeverity;
use crate::ui::IdeState;
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::Sizable;
use gpui_kit::prelude::*;
use gpui_kit::*;

// ================= Build Output Panel =================

pub struct BuildOutputPanel {
    state: Entity<IdeState>,
    focus_handle: FocusHandle,
}

impl BuildOutputPanel {
    pub fn new(state: Entity<IdeState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            focus_handle: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for BuildOutputPanel {}
impl Focusable for BuildOutputPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
impl BasePanel for BuildOutputPanel {
    fn panel_name(&self) -> &'static str {
        "BuildOutputPanel"
    }
    fn closable(&self, _cx: &App) -> bool {
        false
    }
}
impl Panel for BuildOutputPanel {
    fn title(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        "构建输出"
    }
    fn inner_padding(&self, _cx: &App) -> bool {
        false
    }
}

impl Render for BuildOutputPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.state.read(cx);
        let p = st.palette();
        let lines = st.build_output.lock().clone();
        let state_ref = self.state.clone();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.surface_container_lowest)
            .child(
                div()
                    .px_3()
                    .py_1p5()
                    .flex()
                    .items_center()
                    .justify_between()
                    .bg(p.surface_container_low)
                    .border_b_1()
                    .border_color(p.outline_variant)
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.on_surface_variant)
                            .child("点击编译错误或警告行可直接跳转至源码位置"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(m3_button(
                                "out-build-now",
                                "立即构建",
                                M3ButtonKind::FilledTonal,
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
                                "clear-build-out",
                                "清空输出",
                                M3ButtonKind::Outlined,
                                &p,
                                false,
                                {
                                    let state_ref = state_ref.clone();
                                    move |_, _, cx| {
                                        state_ref.update(cx, |s, cx| {
                                            s.build_output.lock().clear();
                                            s.status_message = "构建输出已清空".to_string();
                                            cx.notify();
                                        });
                                    }
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .id("build-output-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2p5()
                    .font_family("monospace")
                    .text_xs()
                    .children(lines.into_iter().enumerate().map(|(ix, line)| {
                        let diag = line.diagnostic.clone();
                        let is_clickable = diag.is_some();
                        let st_click = state_ref.clone();
                        let color = if line.is_error {
                            p.error
                        } else if diag.is_some() {
                            p.warning
                        } else {
                            p.on_surface
                        };
                        div()
                            .id(("build-line", ix))
                            .w_full()
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .text_color(color)
                            .when(is_clickable, |el| {
                                el.cursor_pointer()
                                    .hover(|h| h.bg(p.surface_container_high))
                                    .on_click(move |_, window, cx| {
                                        if let Some(d) = &diag {
                                            st_click.update(cx, |s, cx| {
                                                s.jump_to_location(
                                                    &d.file, d.line, d.column, window, cx,
                                                );
                                            });
                                        }
                                    })
                            })
                            .child(line.text)
                    })),
            )
    }
}

// ================= Problems Panel =================

pub struct ProblemsPanel {
    state: Entity<IdeState>,
    focus_handle: FocusHandle,
}

impl ProblemsPanel {
    pub fn new(state: Entity<IdeState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            focus_handle: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for ProblemsPanel {}
impl Focusable for ProblemsPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
impl BasePanel for ProblemsPanel {
    fn panel_name(&self) -> &'static str {
        "ProblemsPanel"
    }
    fn closable(&self, _cx: &App) -> bool {
        false
    }
}
impl Panel for ProblemsPanel {
    fn title(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.state.read(cx).all_diagnostics().len();
        format!("问题 ({count})")
    }
    fn inner_padding(&self, _cx: &App) -> bool {
        false
    }
}

impl Render for ProblemsPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.state.read(cx);
        let p = st.palette();
        let diags = st.all_diagnostics();
        let state_ref = self.state.clone();

        div()
            .id("problems-scroll")
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .bg(p.surface_container_lowest)
            .child(if diags.is_empty() {
                div()
                    .text_xs()
                    .text_color(p.on_surface_variant)
                    .child("当前没有诊断错误或警告。")
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .children(diags.into_iter().enumerate().map(|(ix, d)| {
                        let st_click = state_ref.clone();
                        let (badge_bg, badge_fg) = match d.severity {
                            DiagSeverity::Error => (p.error_container, p.on_error_container),
                            DiagSeverity::Warning => (p.warning_container, p.on_warning_container),
                            DiagSeverity::Note => (p.info_container, p.on_info_container),
                        };
                        let file_name = d
                            .file
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("?")
                            .to_string();
                        let file_jump = d.file.clone();
                        let line = d.line;
                        let col = d.column;

                        div()
                            .id(("prob-row", ix))
                            .px_3()
                            .py_1p5()
                            .rounded_lg()
                            .bg(p.surface_container_low)
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .text_xs()
                            .cursor_pointer()
                            .hover(|h| h.bg(p.surface_container_high))
                            .on_click(move |_, window, cx| {
                                st_click.update(cx, |s, cx| {
                                    s.jump_to_location(&file_jump, line, col, window, cx);
                                });
                            })
                            .child(m3_badge(d.severity.label(), badge_bg, badge_fg))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.primary)
                                    .child(format!("{file_name}:{line}:{col}")),
                            )
                            .child(div().flex_1().text_color(p.on_surface).child(d.message))
                            .child(m3_badge(d.source, p.surface_container_high, p.on_surface_variant))
                    }))
            })
    }
}

// ================= Integrated Terminal Panel =================

pub struct TerminalPanel {
    state: Entity<IdeState>,
    focus_handle: FocusHandle,
    cmd_input: Entity<InputState>,
    _sub: Subscription,
}

impl TerminalPanel {
    pub fn new(state: Entity<IdeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let cmd_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("输入 Shell 命令并回车或点运行（如 gcc --version, make, ./build/app）...")
        });
        let sub = cx.subscribe_in(&cmd_input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.run_command(window, cx);
            }
        });

        Self {
            state,
            focus_handle: cx.focus_handle(),
            cmd_input,
            _sub: sub,
        }
    }

    fn run_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cmd = self.cmd_input.read(cx).value().to_string();
        if let Some(term) = self.state.read(cx).terminal.clone() {
            let _ = term.write_line(&cmd);
        }
        self.cmd_input
            .update(cx, |st, cx| st.set_value("", window, cx));
        cx.notify();
    }
}

impl EventEmitter<PanelEvent> for TerminalPanel {}
impl Focusable for TerminalPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
impl BasePanel for TerminalPanel {
    fn panel_name(&self) -> &'static str {
        "TerminalPanel"
    }
    fn closable(&self, _cx: &App) -> bool {
        false
    }
}
impl Panel for TerminalPanel {
    fn title(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        "集成终端"
    }
    fn inner_padding(&self, _cx: &App) -> bool {
        false
    }
}

impl Render for TerminalPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.state.read(cx);
        let p = st.palette();
        let term_text = st
            .terminal
            .as_ref()
            .map(|t| t.snapshot())
            .unwrap_or_else(|| "PTY 终端不可用".to_string());
        let state_ref = self.state.clone();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.surface_container_lowest)
            .child(
                div()
                    .px_3()
                    .py_1p5()
                    .flex()
                    .items_center()
                    .gap_2()
                    .bg(p.surface_container_low)
                    .border_b_1()
                    .border_color(p.outline_variant)
                    .child(div().flex_1().child(Input::new(&self.cmd_input).small()))
                    .child(m3_button(
                        "term-run",
                        "运行",
                        M3ButtonKind::FilledTonal,
                        &p,
                        false,
                        cx.listener(|this, _, window, cx| {
                            this.run_command(window, cx);
                        }),
                    ))
                    .child(m3_button(
                        "term-ctrlc",
                        "Ctrl+C",
                        M3ButtonKind::Outlined,
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, _, cx| {
                                if let Some(t) = state_ref.read(cx).terminal.clone() {
                                    let _ = t.send_ctrl_c();
                                }
                            }
                        },
                    ))
                    .child(m3_button(
                        "term-clear",
                        "清屏",
                        M3ButtonKind::Text,
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, _, cx| {
                                if let Some(t) = state_ref.read(cx).terminal.clone() {
                                    t.clear();
                                }
                                state_ref.update(cx, |_, cx| cx.notify());
                            }
                        },
                    ))
                    .child(m3_button(
                        "term-restart",
                        "重启",
                        M3ButtonKind::Text,
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, _, cx| {
                                state_ref.update(cx, |s, cx| s.restart_terminal(cx));
                            }
                        },
                    )),
            )
            .child(
                div()
                    .id("terminal-output-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2p5()
                    .font_family("monospace")
                    .text_xs()
                    .text_color(p.on_surface)
                    .whitespace_nowrap()
                    .child(term_text),
            )
    }
}
