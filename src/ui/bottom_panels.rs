use crate::toolchain::DiagSeverity;
use crate::ui::IdeState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::theme::ActiveTheme;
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
        let lines = self.state.read(cx).build_output.lock().clone();
        let state_ref = self.state.clone();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .child(
                div()
                    .px_2()
                    .py_1()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("点击编译错误/警告行可直接跳转源码"),
                    )
                    .child(
                        Button::new("clear-build-out")
                            .ghost()
                            .xsmall()
                            .label("清空")
                            .on_click({
                                let state_ref = state_ref.clone();
                                move |_, _, cx| {
                                    state_ref.update(cx, |s, cx| {
                                        s.build_output.lock().clear();
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
            )
            .child(
                div()
                    .id("build-output-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .font_family("monospace")
                    .text_xs()
                    .children(lines.into_iter().enumerate().map(|(ix, line)| {
                        let diag = line.diagnostic.clone();
                        let is_clickable = diag.is_some();
                        let st_click = state_ref.clone();
                        let color = if line.is_error {
                            cx.theme().danger
                        } else if diag.is_some() {
                            cx.theme().warning
                        } else {
                            cx.theme().foreground
                        };
                        div()
                            .id(("build-line", ix))
                            .w_full()
                            .py_0p5()
                            .text_color(color)
                            .when(is_clickable, |el| {
                                el.cursor_pointer()
                                    .hover(|h| h.bg(cx.theme().secondary))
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
        let diags = self.state.read(cx).all_diagnostics();
        let state_ref = self.state.clone();

        div()
            .id("problems-scroll")
            .size_full()
            .overflow_y_scroll()
            .p_2()
            .bg(cx.theme().background)
            .child(if diags.is_empty() {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("当前没有诊断错误或警告。")
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(diags.into_iter().enumerate().map(|(ix, d)| {
                        let st_click = state_ref.clone();
                        let sev_color = match d.severity {
                            DiagSeverity::Error => cx.theme().danger,
                            DiagSeverity::Warning => cx.theme().warning,
                            DiagSeverity::Note => cx.theme().info,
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
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .cursor_pointer()
                            .hover(|h| h.bg(cx.theme().secondary))
                            .on_click(move |_, window, cx| {
                                st_click.update(cx, |s, cx| {
                                    s.jump_to_location(&file_jump, line, col, window, cx);
                                });
                            })
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(sev_color)
                                    .child(format!("[{}]", d.severity.label())),
                            )
                            .child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{file_name}:{line}:{col}")),
                            )
                            .child(div().flex_1().child(d.message))
                            .child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(d.source),
                            )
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
            InputState::new(window, cx).placeholder("输入 Shell 命令并回车（如 gcc --version, make, ./build/app）...")
        });
        let sub = cx.subscribe_in(&cmd_input, window, |this, input, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                let cmd = input.read(cx).value().to_string();
                if let Some(term) = this.state.read(cx).terminal.clone() {
                    let _ = term.write_line(&cmd);
                }
                input.update(cx, |st, cx| st.set_value("", window, cx));
                cx.notify();
            }
        });

        Self {
            state,
            focus_handle: cx.focus_handle(),
            cmd_input,
            _sub: sub,
        }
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
        let term_text = self
            .state
            .read(cx)
            .terminal
            .as_ref()
            .map(|t| t.snapshot())
            .unwrap_or_else(|| "PTY 终端不可用".to_string());
        let state_ref = self.state.clone();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .child(
                div()
                    .px_2()
                    .py_1()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().flex_1().child(Input::new(&self.cmd_input).xsmall()))
                    .child(
                        Button::new("term-ctrlc")
                            .ghost()
                            .xsmall()
                            .label("Ctrl+C")
                            .on_click({
                                let state_ref = state_ref.clone();
                                move |_, _, cx| {
                                    if let Some(t) = state_ref.read(cx).terminal.clone() {
                                        let _ = t.send_ctrl_c();
                                    }
                                }
                            }),
                    )
                    .child(
                        Button::new("term-clear")
                            .ghost()
                            .xsmall()
                            .label("清屏")
                            .on_click({
                                let state_ref = state_ref.clone();
                                move |_, _, cx| {
                                    if let Some(t) = state_ref.read(cx).terminal.clone() {
                                        t.clear();
                                    }
                                    state_ref.update(cx, |_, cx| cx.notify());
                                }
                            }),
                    ),
            )
            .child(
                div()
                    .id("terminal-output-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .font_family("monospace")
                    .text_xs()
                    .whitespace_nowrap()
                    .child(term_text),
            )
    }
}
