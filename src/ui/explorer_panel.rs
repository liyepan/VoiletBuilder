use crate::project::ProjectTemplate;
use crate::theme::{M3ButtonKind, m3_button, m3_card};
use crate::ui::IdeState;
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::Sizable;
use gpui_kit::prelude::*;
use gpui_kit::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingAction {
    None,
    NewFile,
    NewFolder,
    Rename,
}

pub struct ExplorerPanel {
    state: Entity<IdeState>,
    focus_handle: FocusHandle,
    name_input: Entity<InputState>,
    pending: PendingAction,
    show_templates: bool,
    _sub: Subscription,
}

impl ExplorerPanel {
    pub fn new(state: Entity<IdeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let name_input = cx.new(|cx| InputState::new(window, cx).placeholder("输入名称后回车或点确定..."));
        let sub = cx.subscribe_in(&name_input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.commit_pending(window, cx);
            }
        });

        Self {
            state,
            focus_handle: cx.focus_handle(),
            name_input,
            pending: PendingAction::None,
            show_templates: false,
            _sub: sub,
        }
    }

    fn begin_action(&mut self, action: PendingAction, window: &mut Window, cx: &mut Context<Self>) {
        let has_workspace = self.state.read(cx).workspace_root.is_some();
        if !has_workspace {
            self.state.update(cx, |s, cx| {
                s.status_message = "请先打开一个项目目录或从下方模板新建项目".to_string();
                cx.notify();
            });
            return;
        }
        if action == PendingAction::Rename {
            let sel = self.state.read(cx).selected_tree_path.clone();
            let Some(path) = sel else {
                self.state.update(cx, |s, cx| {
                    s.status_message = "请先在文件树中单击选中要重命名的文件或目录".to_string();
                    cx.notify();
                });
                return;
            };
            let current_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            self.name_input.update(cx, |st, cx| {
                st.set_value(current_name, window, cx);
                st.focus(window, cx);
            });
        } else {
            self.name_input.update(cx, |st, cx| {
                st.set_value("", window, cx);
                st.focus(window, cx);
            });
        }
        self.pending = action;
        cx.notify();
    }

    fn commit_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name_input.read(cx).value().to_string();
        if !name.trim().is_empty() {
            match self.pending {
                PendingAction::NewFile => {
                    self.state.update(cx, |s, cx| {
                        s.create_file_in_workspace(&name, window, cx);
                    });
                }
                PendingAction::NewFolder => {
                    self.state.update(cx, |s, cx| {
                        s.create_folder_in_workspace(&name, cx);
                    });
                }
                PendingAction::Rename => {
                    self.state.update(cx, |s, cx| {
                        s.rename_selected(&name, cx);
                    });
                }
                PendingAction::None => {}
            }
        }
        self.pending = PendingAction::None;
        self.name_input.update(cx, |st, cx| st.set_value("", window, cx));
        cx.notify();
    }

    fn cancel_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending = PendingAction::None;
        self.name_input.update(cx, |st, cx| st.set_value("", window, cx));
        cx.notify();
    }

    fn create_template_in_picked_folder(
        &mut self,
        template: ProjectTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.clone();
        self.show_templates = false;
        cx.spawn_in(window, async move |_, cx| {
            let picked = cx
                .background_spawn(async { rfd::FileDialog::new().pick_folder() })
                .await;
            if let Some(dir) = picked {
                let _ = state.update_in(cx, |st, window, cx| {
                    st.create_new_project(dir, template, window, cx);
                });
            }
        })
        .detach();
        cx.notify();
    }
}

impl EventEmitter<PanelEvent> for ExplorerPanel {}

impl Focusable for ExplorerPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for ExplorerPanel {
    fn panel_name(&self) -> &'static str {
        "ExplorerPanel"
    }

    fn closable(&self, _cx: &App) -> bool {
        false
    }
}

impl Panel for ExplorerPanel {
    fn title(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        "文件资源管理器"
    }

    fn inner_padding(&self, _cx: &App) -> bool {
        false
    }
}

impl Render for ExplorerPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.state.read(cx);
        let p = st.palette();
        let has_workspace = st.workspace_root.is_some();
        let entries = st.tree_entries.clone();
        let selected = st.selected_tree_path.clone();
        let state_ref = self.state.clone();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.surface_container_low)
            // M3 Action bar
            .child(
                div()
                    .px_2p5()
                    .py_2()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .border_b_1()
                    .border_color(p.outline_variant)
                    .child(m3_button(
                        "exp-new-file",
                        "+ 文件",
                        M3ButtonKind::FilledTonal,
                        &p,
                        false,
                        cx.listener(|this, _, window, cx| {
                            this.begin_action(PendingAction::NewFile, window, cx);
                        }),
                    ))
                    .child(m3_button(
                        "exp-new-dir",
                        "+ 目录",
                        M3ButtonKind::FilledTonal,
                        &p,
                        false,
                        cx.listener(|this, _, window, cx| {
                            this.begin_action(PendingAction::NewFolder, window, cx);
                        }),
                    ))
                    .child(m3_button(
                        "exp-rename",
                        "重命名",
                        M3ButtonKind::Outlined,
                        &p,
                        false,
                        cx.listener(|this, _, window, cx| {
                            this.begin_action(PendingAction::Rename, window, cx);
                        }),
                    ))
                    .child(m3_button(
                        "exp-delete",
                        "删除",
                        M3ButtonKind::Outlined,
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, _, cx| {
                                state_ref.update(cx, |s, cx| s.delete_selected(cx));
                            }
                        },
                    ))
                    .child(m3_button(
                        "exp-refresh",
                        "刷新",
                        M3ButtonKind::Text,
                        &p,
                        false,
                        {
                            let state_ref = state_ref.clone();
                            move |_, _, cx| {
                                state_ref.update(cx, |s, cx| {
                                    s.refresh_tree();
                                    s.status_message = "文件树已刷新".to_string();
                                    cx.notify();
                                });
                            }
                        },
                    ))
                    .when(has_workspace, |d| {
                        d.child(m3_button(
                            "exp-tpl-toggle",
                            "新建项目",
                            M3ButtonKind::Text,
                            &p,
                            false,
                            cx.listener(|this, _, _, cx| {
                                this.show_templates = !this.show_templates;
                                cx.notify();
                            }),
                        ))
                    }),
            )
            // Inline input prompt with explicit Confirm / Cancel buttons
            .when(self.pending != PendingAction::None, |d| {
                let label = match self.pending {
                    PendingAction::NewFile => "新建文件",
                    PendingAction::NewFolder => "新建目录",
                    PendingAction::Rename => "重命名为",
                    PendingAction::None => "",
                };
                d.child(
                    div()
                        .p_2p5()
                        .bg(p.surface_container)
                        .border_b_1()
                        .border_color(p.outline_variant)
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.primary)
                                .child(label),
                        )
                        .child(Input::new(&self.name_input).small())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(m3_button(
                                    "exp-confirm",
                                    "确定",
                                    M3ButtonKind::Filled,
                                    &p,
                                    false,
                                    cx.listener(|this, _, window, cx| {
                                        this.commit_pending(window, cx);
                                    }),
                                ))
                                .child(m3_button(
                                    "exp-cancel",
                                    "取消",
                                    M3ButtonKind::Outlined,
                                    &p,
                                    false,
                                    cx.listener(|this, _, window, cx| {
                                        this.cancel_pending(window, cx);
                                    }),
                                )),
                        ),
                )
            })
            // Template picker card (when no workspace or toggled)
            .when(!has_workspace || self.show_templates, |d| {
                d.child(
                    div().p_3().child(
                        m3_card(&p)
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.on_surface)
                                    .child("基于模板新建 C 项目"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.on_surface_variant)
                                    .child("选择目标目录后将自动生成项目骨架并打开主源文件："),
                            )
                            .child(m3_button(
                                "tpl-single",
                                "单文件 C 项目 (main.c)",
                                M3ButtonKind::FilledTonal,
                                &p,
                                false,
                                cx.listener(|this, _, window, cx| {
                                    this.create_template_in_picked_folder(
                                        ProjectTemplate::SingleFile,
                                        window,
                                        cx,
                                    );
                                }),
                            ))
                            .child(m3_button(
                                "tpl-make",
                                "Makefile 多文件项目",
                                M3ButtonKind::FilledTonal,
                                &p,
                                false,
                                cx.listener(|this, _, window, cx| {
                                    this.create_template_in_picked_folder(
                                        ProjectTemplate::Makefile,
                                        window,
                                        cx,
                                    );
                                }),
                            ))
                            .child(m3_button(
                                "tpl-cmake",
                                "CMake 标准 C 项目",
                                M3ButtonKind::Filled,
                                &p,
                                false,
                                cx.listener(|this, _, window, cx| {
                                    this.create_template_in_picked_folder(
                                        ProjectTemplate::CMake,
                                        window,
                                        cx,
                                    );
                                }),
                            )),
                    ),
                )
            })
            // File tree list with M3 pill active selection
            .when(has_workspace, |d| {
                d.child(
                    div()
                        .id("explorer-tree-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .px_2()
                        .py_1p5()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .children(entries.into_iter().enumerate().map(|(ix, entry)| {
                            let is_selected = selected.as_ref() == Some(&entry.path);
                            let indent = px((entry.depth as f32) * 14.0 + 10.0);
                            let prefix = if entry.is_dir {
                                if entry.is_expanded { "▾ 📁 " } else { "▸ 📁 " }
                            } else if entry.name.ends_with(".c") {
                                "   🇨 "
                            } else if entry.name.ends_with(".h") {
                                "   🇭 "
                            } else {
                                "   📄 "
                            };
                            let path_click = entry.path.clone();
                            let is_dir = entry.is_dir;
                            let state_click = state_ref.clone();
                            let hover_bg = if is_selected {
                                p.primary_container_hover
                            } else {
                                p.surface_container_high
                            };

                            div()
                                .id(("tree-row", ix))
                                .w_full()
                                .pl(indent)
                                .pr_2p5()
                                .py_1p5()
                                .rounded_full()
                                .text_xs()
                                .cursor_pointer()
                                .when(is_selected, |el| {
                                    el.bg(p.primary_container)
                                        .text_color(p.on_primary_container)
                                        .font_weight(FontWeight::SEMIBOLD)
                                })
                                .when(!is_selected, |el| el.text_color(p.on_surface))
                                .hover(move |el| el.bg(hover_bg))
                                .on_click(move |_, window, cx| {
                                    state_click.update(cx, |s, cx| {
                                        s.selected_tree_path = Some(path_click.clone());
                                        if is_dir {
                                            s.toggle_dir(&path_click, cx);
                                        } else {
                                            s.open_file(&path_click, window, cx);
                                        }
                                    });
                                })
                                .child(format!("{prefix}{}", entry.name))
                        })),
                )
            })
    }
}
