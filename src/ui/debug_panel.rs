use crate::toolchain::BuildMode;
use crate::ui::IdeState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::theme::ActiveTheme;
use gpui_kit::component::{Disableable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

pub struct DebugPanel {
    state: Entity<IdeState>,
    focus_handle: FocusHandle,
    gdb_input: Entity<InputState>,
    flags_input: Entity<InputState>,
    _subs: Vec<Subscription>,
}

impl DebugPanel {
    pub fn new(state: Entity<IdeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let gdb_input = cx.new(|cx| InputState::new(window, cx).placeholder("输入 GDB 命令，如 p x / bt ..."));
        let flags_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(state.read(cx).build_config.extra_flags.clone())
                .placeholder("附加编译参数，如 -Wall -Wextra -lm")
        });

        let s1 = cx.subscribe_in(&gdb_input, window, |this, input, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                let cmd = input.read(cx).value().to_string();
                if !cmd.trim().is_empty() {
                    this.state.update(cx, |s, cx| {
                        s.gdb_console.push(format!("(gdb) {cmd}"));
                        if let Some(g) = &s.gdb {
                            let _ = g.send_command(&cmd);
                            let _ = g.refresh_state();
                        }
                        cx.notify();
                    });
                }
                input.update(cx, |st, cx| st.set_value("", window, cx));
            }
        });

        let s2 = cx.subscribe(&flags_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let val = input.read(cx).value().to_string();
                this.state.update(cx, |s, _| {
                    s.build_config.extra_flags = val;
                });
            }
        });

        Self {
            state,
            focus_handle: cx.focus_handle(),
            gdb_input,
            flags_input,
            _subs: vec![s1, s2],
        }
    }
}

impl EventEmitter<PanelEvent> for DebugPanel {}
impl Focusable for DebugPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
impl BasePanel for DebugPanel {
    fn panel_name(&self) -> &'static str {
        "DebugPanel"
    }
    fn closable(&self, _cx: &App) -> bool {
        false
    }
}
impl Panel for DebugPanel {
    fn title(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        "调试与构建配置"
    }
    fn inner_padding(&self, _cx: &App) -> bool {
        false
    }
}

impl Render for DebugPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.state.read(cx);
        let debug_status = st.debug_status.clone();
        let has_gdb = st.gdb.is_some();
        let frames = st.stack_frames.clone();
        let locals = st.local_vars.clone();
        let bps = st.all_breakpoints();
        let console_lines = st.gdb_console.clone();
        let compiler = st.build_config.compiler.clone();
        let mode = st.build_config.mode;
        let state_ref = self.state.clone();

        div()
            .id("debug-panel-scroll")
            .size_full()
            .overflow_y_scroll()
            .p_2()
            .flex()
            .flex_col()
            .gap_3()
            .bg(cx.theme().sidebar)
            // --- Debug controls ---
            .child(
                div()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().font_weight(FontWeight::BOLD).child("GDB 调试器"))
                            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(debug_status)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                Button::new("dbg-start")
                                    .primary()
                                    .xsmall()
                                    .label("启动")
                                    .on_click({
                                        let state_ref = state_ref.clone();
                                        move |_, _, cx| {
                                            state_ref.update(cx, |s, cx| s.start_debug(cx));
                                        }
                                    }),
                            )
                            .child(
                                Button::new("dbg-cont")
                                    .outline()
                                    .xsmall()
                                    .label("继续")
                                    .disabled(!has_gdb)
                                    .on_click({
                                        let state_ref = state_ref.clone();
                                        move |_, _, cx| {
                                            state_ref.update(cx, |s, _| {
                                                if let Some(g) = &s.gdb {
                                                    let _ = g.continue_exec();
                                                }
                                            });
                                        }
                                    }),
                            )
                            .child(
                                Button::new("dbg-next")
                                    .outline()
                                    .xsmall()
                                    .label("跳过 F10")
                                    .disabled(!has_gdb)
                                    .on_click({
                                        let state_ref = state_ref.clone();
                                        move |_, _, cx| {
                                            state_ref.update(cx, |s, _| {
                                                if let Some(g) = &s.gdb {
                                                    let _ = g.step_over();
                                                }
                                            });
                                        }
                                    }),
                            )
                            .child(
                                Button::new("dbg-step")
                                    .outline()
                                    .xsmall()
                                    .label("进入 F11")
                                    .disabled(!has_gdb)
                                    .on_click({
                                        let state_ref = state_ref.clone();
                                        move |_, _, cx| {
                                            state_ref.update(cx, |s, _| {
                                                if let Some(g) = &s.gdb {
                                                    let _ = g.step_into();
                                                }
                                            });
                                        }
                                    }),
                            )
                            .child(
                                Button::new("dbg-out")
                                    .outline()
                                    .xsmall()
                                    .label("跳出")
                                    .disabled(!has_gdb)
                                    .on_click({
                                        let state_ref = state_ref.clone();
                                        move |_, _, cx| {
                                            state_ref.update(cx, |s, _| {
                                                if let Some(g) = &s.gdb {
                                                    let _ = g.step_out();
                                                }
                                            });
                                        }
                                    }),
                            )
                            .child(
                                Button::new("dbg-pause")
                                    .outline()
                                    .xsmall()
                                    .label("暂停")
                                    .disabled(!has_gdb)
                                    .on_click({
                                        let state_ref = state_ref.clone();
                                        move |_, _, cx| {
                                            state_ref.update(cx, |s, _| {
                                                if let Some(g) = &s.gdb {
                                                    let _ = g.pause();
                                                }
                                            });
                                        }
                                    }),
                            )
                            .child(
                                Button::new("dbg-stop")
                                    .danger()
                                    .xsmall()
                                    .label("停止")
                                    .disabled(!has_gdb)
                                    .on_click({
                                        let state_ref = state_ref.clone();
                                        move |_, _, cx| {
                                            state_ref.update(cx, |s, cx| s.debug_stop(cx));
                                        }
                                    }),
                            ),
                    ),
            )
            // --- Call Stack ---
            .child(
                div()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().font_weight(FontWeight::BOLD).child(format!("调用栈 ({})", frames.len())))
                    .child(if frames.is_empty() {
                        div().text_xs().text_color(cx.theme().muted_foreground).child("无活动调用栈")
                    } else {
                        div().flex().flex_col().gap_0p5().children(frames.into_iter().enumerate().map(|(ix, f)| {
                            let loc = match (&f.file, f.line) {
                                (Some(p), Some(l)) => format!(
                                    "{}:{}",
                                    p.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
                                    l
                                ),
                                _ => String::new(),
                            };
                            let file_jump = f.file.clone();
                            let line_jump = f.line;
                            let st_click = state_ref.clone();
                            div()
                                .id(("stack-row", ix))
                                .px_1()
                                .py_0p5()
                                .rounded_sm()
                                .text_xs()
                                .cursor_pointer()
                                .hover(|h| h.bg(cx.theme().secondary))
                                .on_click(move |_, window, cx| {
                                    if let (Some(p), Some(l)) = (&file_jump, line_jump) {
                                        st_click.update(cx, |s, cx| {
                                            s.jump_to_location(p, l, 1, window, cx);
                                        });
                                    }
                                })
                                .child(format!("#{} {}  {}", f.level, f.func, loc))
                        }))
                    }),
            )
            // --- Local Variables ---
            .child(
                div()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().font_weight(FontWeight::BOLD).child(format!("局部变量 ({})", locals.len())))
                    .child(if locals.is_empty() {
                        div().text_xs().text_color(cx.theme().muted_foreground).child("暂停时自动显示当前帧局部变量")
                    } else {
                        div().flex().flex_col().gap_0p5().font_family("monospace").text_xs().children(
                            locals.into_iter().map(|v| {
                                div().child(format!("{}: {} = {}", v.name, v.var_type, v.value))
                            }),
                        )
                    }),
            )
            // --- Breakpoints ---
            .child(
                div()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().font_weight(FontWeight::BOLD).child(format!("断点 ({})", bps.len())))
                    .child(if bps.is_empty() {
                        div().text_xs().text_color(cx.theme().muted_foreground).child("在编辑器按 F9 添加/移除断点")
                    } else {
                        div().flex().flex_col().gap_0p5().children(bps.into_iter().enumerate().map(|(ix, (path, line))| {
                            let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("?").to_string();
                            let p_jump = path.clone();
                            let p_del = path.clone();
                            let st_j = state_ref.clone();
                            let st_d = state_ref.clone();
                            div()
                                .id(("bp-row", ix))
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(
                                    div()
                                        .id(("bp-jump", ix))
                                        .cursor_pointer()
                                        .on_click(move |_, window, cx| {
                                            st_j.update(cx, |s, cx| s.jump_to_location(&p_jump, line, 1, window, cx));
                                        })
                                        .child(format!("🔴 {fname}:{line}")),
                                )
                                .child(
                                    Button::new(("bp-del", ix))
                                        .ghost()
                                        .xsmall()
                                        .label("×")
                                        .on_click(move |_, _, cx| {
                                            st_d.update(cx, |s, cx| s.toggle_breakpoint(&p_del, line, cx));
                                        }),
                                )
                        }))
                    }),
            )
            // --- GDB Console ---
            .child(
                div()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(div().text_xs().font_weight(FontWeight::BOLD).child("GDB 控制台"))
                    .child(Input::new(&self.gdb_input).xsmall())
                    .child(
                        div()
                            .max_h(px(120.0))
                            .id("gdb-console-scroll")
                            .overflow_y_scroll()
                            .font_family("monospace")
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .children(console_lines.into_iter().rev().take(40).rev().map(|l| div().child(l))),
                    ),
            )
            // --- Build Config ---
            .child(
                div()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_xs().font_weight(FontWeight::BOLD).child("构建配置"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(div().text_xs().text_color(cx.theme().muted_foreground).child("配置:"))
                            .child(
                                Button::new("cfg-debug")
                                    .xsmall()
                                    .when(mode == BuildMode::Debug, |b| b.primary())
                                    .when(mode != BuildMode::Debug, |b| b.outline())
                                    .label("Debug")
                                    .on_click({
                                        let state_ref = state_ref.clone();
                                        move |_, _, cx| {
                                            state_ref.update(cx, |s, cx| {
                                                s.build_config.mode = BuildMode::Debug;
                                                cx.notify();
                                            });
                                        }
                                    }),
                            )
                            .child(
                                Button::new("cfg-release")
                                    .xsmall()
                                    .when(mode == BuildMode::Release, |b| b.primary())
                                    .when(mode != BuildMode::Release, |b| b.outline())
                                    .label("Release")
                                    .on_click({
                                        let state_ref = state_ref.clone();
                                        move |_, _, cx| {
                                            state_ref.update(cx, |s, cx| {
                                                s.build_config.mode = BuildMode::Release;
                                                cx.notify();
                                            });
                                        }
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(div().text_xs().text_color(cx.theme().muted_foreground).child("编译器:"))
                            .children(["auto", "gcc", "clang"].into_iter().map(|cc| {
                                let selected = compiler == cc;
                                let state_ref = state_ref.clone();
                                Button::new(SharedString::from(format!("cfg-cc-{cc}")))
                                    .xsmall()
                                    .when(selected, |b| b.primary())
                                    .when(!selected, |b| b.outline())
                                    .label(cc)
                                    .on_click(move |_, _, cx| {
                                        state_ref.update(cx, |s, cx| {
                                            s.build_config.compiler = cc.to_string();
                                            cx.notify();
                                        });
                                    })
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().text_color(cx.theme().muted_foreground).child("附加编译参数:"))
                            .child(Input::new(&self.flags_input).xsmall()),
                    ),
            )
    }
}
