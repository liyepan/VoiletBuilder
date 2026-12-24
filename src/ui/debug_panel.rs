use crate::theme::{M3ButtonKind, m3_badge, m3_button, m3_card, m3_segment};
use crate::toolchain::BuildMode;
use crate::ui::IdeState;
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::Sizable;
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
        let gdb_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("输入 GDB 命令，如 p x / bt ..."));
        let flags_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(state.read(cx).build_config.extra_flags.clone())
                .placeholder("附加编译参数，如 -Wall -Wextra -lm")
        });

        let s1 = cx.subscribe_in(&gdb_input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.send_gdb_input(window, cx);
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

    fn send_gdb_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cmd = self.gdb_input.read(cx).value().to_string();
        if !cmd.trim().is_empty() {
            self.state.update(cx, |s, cx| {
                s.gdb_console.push(format!("(gdb) {cmd}"));
                if let Some(g) = &s.gdb {
                    let _ = g.send_command(&cmd);
                    let _ = g.refresh_state();
                } else {
                    s.gdb_console
                        .push("[提示] 当前未启动 GDB 会话，请先点击「启动」。".to_string());
                }
                cx.notify();
            });
        }
        self.gdb_input
            .update(cx, |st, cx| st.set_value("", window, cx));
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
        let p = st.palette();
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
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            .bg(p.surface_container_low)
            // --- M3 Card: GDB Controls ---
            .child(
                m3_card(&p)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.on_surface)
                                    .child("GDB 调试器"),
                            )
                            .child(m3_badge(
                                debug_status,
                                if has_gdb { p.info_container } else { p.surface_container_high },
                                if has_gdb { p.on_info_container } else { p.on_surface_variant },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1p5()
                            .child(m3_button(
                                "dbg-start",
                                "启动",
                                M3ButtonKind::Filled,
                                &p,
                                false,
                                {
                                    let state_ref = state_ref.clone();
                                    move |_, _, cx| {
                                        state_ref.update(cx, |s, cx| s.start_debug(cx));
                                    }
                                },
                            ))
                            .child(m3_button(
                                "dbg-cont",
                                "继续",
                                M3ButtonKind::FilledTonal,
                                &p,
                                !has_gdb,
                                {
                                    let state_ref = state_ref.clone();
                                    move |_, _, cx| {
                                        state_ref.update(cx, |s, _| {
                                            if let Some(g) = &s.gdb {
                                                let _ = g.continue_exec();
                                            }
                                        });
                                    }
                                },
                            ))
                            .child(m3_button(
                                "dbg-next",
                                "跳过 F10",
                                M3ButtonKind::Outlined,
                                &p,
                                !has_gdb,
                                {
                                    let state_ref = state_ref.clone();
                                    move |_, _, cx| {
                                        state_ref.update(cx, |s, _| {
                                            if let Some(g) = &s.gdb {
                                                let _ = g.step_over();
                                            }
                                        });
                                    }
                                },
                            ))
                            .child(m3_button(
                                "dbg-step",
                                "进入 F11",
                                M3ButtonKind::Outlined,
                                &p,
                                !has_gdb,
                                {
                                    let state_ref = state_ref.clone();
                                    move |_, _, cx| {
                                        state_ref.update(cx, |s, _| {
                                            if let Some(g) = &s.gdb {
                                                let _ = g.step_into();
                                            }
                                        });
                                    }
                                },
                            ))
                            .child(m3_button(
                                "dbg-out",
                                "跳出",
                                M3ButtonKind::Outlined,
                                &p,
                                !has_gdb,
                                {
                                    let state_ref = state_ref.clone();
                                    move |_, _, cx| {
                                        state_ref.update(cx, |s, _| {
                                            if let Some(g) = &s.gdb {
                                                let _ = g.step_out();
                                            }
                                        });
                                    }
                                },
                            ))
                            .child(m3_button(
                                "dbg-pause",
                                "暂停",
                                M3ButtonKind::Outlined,
                                &p,
                                !has_gdb,
                                {
                                    let state_ref = state_ref.clone();
                                    move |_, _, cx| {
                                        state_ref.update(cx, |s, _| {
                                            if let Some(g) = &s.gdb {
                                                let _ = g.pause();
                                            }
                                        });
                                    }
                                },
                            ))
                            .child(m3_button(
                                "dbg-stop",
                                "停止",
                                M3ButtonKind::Danger,
                                &p,
                                !has_gdb,
                                {
                                    let state_ref = state_ref.clone();
                                    move |_, _, cx| {
                                        state_ref.update(cx, |s, cx| s.debug_stop(cx));
                                    }
                                },
                            )),
                    ),
            )
            // --- M3 Card: Call Stack ---
            .child(
                m3_card(&p)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.on_surface)
                            .child(format!("调用栈 ({})", frames.len())),
                    )
                    .child(if frames.is_empty() {
                        div()
                            .text_xs()
                            .text_color(p.on_surface_variant)
                            .child("无活动调用栈")
                    } else {
                        div().flex().flex_col().gap_1().children(frames.into_iter().enumerate().map(
                            |(ix, f)| {
                                let loc = match (&f.file, f.line) {
                                    (Some(fp), Some(l)) => format!(
                                        "{}:{}",
                                        fp.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
                                        l
                                    ),
                                    _ => String::new(),
                                };
                                let file_jump = f.file.clone();
                                let line_jump = f.line;
                                let st_click = state_ref.clone();
                                div()
                                    .id(("stack-row", ix))
                                    .px_2p5()
                                    .py_1()
                                    .rounded_lg()
                                    .bg(p.surface_container_low)
                                    .text_xs()
                                    .cursor_pointer()
                                    .hover(|h| h.bg(p.surface_container_high))
                                    .on_click(move |_, window, cx| {
                                        if let (Some(fp), Some(l)) = (&file_jump, line_jump) {
                                            st_click.update(cx, |s, cx| {
                                                s.jump_to_location(fp, l, 1, window, cx);
                                            });
                                        }
                                    })
                                    .child(format!("#{} {}  {}", f.level, f.func, loc))
                            },
                        ))
                    }),
            )
            // --- M3 Card: Local Variables ---
            .child(
                m3_card(&p)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.on_surface)
                            .child(format!("局部变量 ({})", locals.len())),
                    )
                    .child(if locals.is_empty() {
                        div()
                            .text_xs()
                            .text_color(p.on_surface_variant)
                            .child("暂停时自动显示当前帧局部变量")
                    } else {
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .font_family("monospace")
                            .text_xs()
                            .children(locals.into_iter().map(|v| {
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .bg(p.surface_container_low)
                                    .child(format!("{}: {} = {}", v.name, v.var_type, v.value))
                            }))
                    }),
            )
            // --- M3 Card: Breakpoints ---
            .child(
                m3_card(&p)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.on_surface)
                            .child(format!("断点 ({})", bps.len())),
                    )
                    .child(if bps.is_empty() {
                        div()
                            .text_xs()
                            .text_color(p.on_surface_variant)
                            .child("在编辑器按 F9 或点顶部「断点」添加")
                    } else {
                        div().flex().flex_col().gap_1().children(bps.into_iter().enumerate().map(
                            |(ix, (path, line))| {
                                let fname = path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("?")
                                    .to_string();
                                let p_jump = path.clone();
                                let p_del = path.clone();
                                let st_j = state_ref.clone();
                                let st_d = state_ref.clone();
                                div()
                                    .id(("bp-row", ix))
                                    .px_2p5()
                                    .py_1()
                                    .rounded_lg()
                                    .bg(p.surface_container_low)
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_xs()
                                    .child(
                                        div()
                                            .id(("bp-jump", ix))
                                            .flex_1()
                                            .cursor_pointer()
                                            .hover(|h| h.text_color(p.primary))
                                            .on_click(move |_, window, cx| {
                                                st_j.update(cx, |s, cx| {
                                                    s.jump_to_location(&p_jump, line, 1, window, cx)
                                                });
                                            })
                                            .child(format!("● {fname}:{line}")),
                                    )
                                    .child(
                                        div()
                                            .id(("bp-del", ix))
                                            .size(px(22.0))
                                            .rounded_full()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(|h| {
                                                h.bg(p.error_container)
                                                    .text_color(p.on_error_container)
                                            })
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .on_click(move |_, _, cx| {
                                                cx.stop_propagation();
                                                st_d.update(cx, |s, cx| {
                                                    s.toggle_breakpoint(&p_del, line, cx)
                                                });
                                            })
                                            .child("×"),
                                    )
                            },
                        ))
                    }),
            )
            // --- M3 Card: GDB Console ---
            .child(
                m3_card(&p)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.on_surface)
                            .child("GDB 控制台"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(div().flex_1().child(Input::new(&self.gdb_input).small()))
                            .child(m3_button(
                                "gdb-send",
                                "发送",
                                M3ButtonKind::FilledTonal,
                                &p,
                                false,
                                cx.listener(|this, _, window, cx| {
                                    this.send_gdb_input(window, cx);
                                }),
                            )),
                    )
                    .child(
                        div()
                            .max_h(px(130.0))
                            .id("gdb-console-scroll")
                            .overflow_y_scroll()
                            .p_2()
                            .rounded_lg()
                            .bg(p.surface_container_lowest)
                            .font_family("monospace")
                            .text_xs()
                            .text_color(p.on_surface_variant)
                            .children(
                                console_lines
                                    .into_iter()
                                    .rev()
                                    .take(40)
                                    .rev()
                                    .map(|l| div().child(l)),
                            ),
                    ),
            )
            // --- M3 Card: Build Configuration ---
            .child(
                m3_card(&p)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.on_surface)
                            .child("构建配置"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(p.on_surface_variant).child("构建模式"))
                            .child(
                                div()
                                    .p_0p5()
                                    .rounded_full()
                                    .bg(p.surface_container_high)
                                    .flex()
                                    .items_center()
                                    .gap_0p5()
                                    .child(m3_segment(
                                        "cfg-debug",
                                        "Debug",
                                        mode == BuildMode::Debug,
                                        &p,
                                        {
                                            let state_ref = state_ref.clone();
                                            move |_, _, cx| {
                                                state_ref.update(cx, |s, cx| {
                                                    s.build_config.mode = BuildMode::Debug;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    ))
                                    .child(m3_segment(
                                        "cfg-release",
                                        "Release",
                                        mode == BuildMode::Release,
                                        &p,
                                        {
                                            let state_ref = state_ref.clone();
                                            move |_, _, cx| {
                                                state_ref.update(cx, |s, cx| {
                                                    s.build_config.mode = BuildMode::Release;
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(p.on_surface_variant).child("编译器"))
                            .child(
                                div()
                                    .p_0p5()
                                    .rounded_full()
                                    .bg(p.surface_container_high)
                                    .flex()
                                    .items_center()
                                    .gap_0p5()
                                    .children(["auto", "gcc", "clang"].into_iter().map(|cc| {
                                        let selected = compiler == cc;
                                        let state_ref = state_ref.clone();
                                        m3_segment(
                                            SharedString::from(format!("cfg-cc-{cc}")),
                                            cc,
                                            selected,
                                            &p,
                                            move |_, _, cx| {
                                                state_ref.update(cx, |s, cx| {
                                                    s.build_config.compiler = cc.to_string();
                                                    s.status_message =
                                                        format!("已切换编译器为: {cc}");
                                                    cx.notify();
                                                });
                                            },
                                        )
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.on_surface_variant)
                                    .child("附加编译参数"),
                            )
                            .child(Input::new(&self.flags_input).small()),
                    ),
            )
    }
}
