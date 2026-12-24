use crate::project::ProjectTemplate;
use crate::ui::IdeState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::theme::ActiveTheme;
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
    _sub: Subscription,
}

impl ExplorerPanel {
    pub fn new(state: Entity<IdeState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("输入名称后按回车...")
        });
        let sub = cx.subscribe_in(&name_input, window, |this, input, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                let name = input.read(cx).value().to_string();
                if !name.trim().is_empty() {
                    match this.pending {
                        PendingAction::NewFile => {
                            this.state.update(cx, |s, cx| {
                                s.create_file_in_workspace(&name, window, cx);
                            });
                        }
                        PendingAction::NewFolder => {
                            this.state.update(cx, |s, cx| {
                                s.create_folder_in_workspace(&name, cx);
                            });
                        }
                        PendingAction::Rename => {
                            this.state.update(cx, |s, cx| {
                                s.rename_selected(&name, cx);
                            });
                        }
                        PendingAction::None => {}
                    }
                }
                this.pending = PendingAction::None;
                input.update(cx, |st, cx| st.set_value("", window, cx));
                cx.notify();
            }
        });

        Self {
            state,
            focus_handle: cx.focus_handle(),
            name_input,
            pending: PendingAction::None,
            _sub: sub,
        }
    }

    fn create_template_in_picked_folder(
        &mut self,
        template: ProjectTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.state.clone();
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
        let has_workspace = st.workspace_root.is_some();
        let entries = st.tree_entries.clone();
        let selected = st.selected_tree_path.clone();
        let state_ref = self.state.clone();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().sidebar)
            .child(
                div()
                    .px_2()
                    .py_1p5()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        Button::new("exp-new-file")
                            .ghost()
                            .xsmall()
                            .label("+文件")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pending = PendingAction::NewFile;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("exp-new-dir")
                            .ghost()
                            .xsmall()
                            .label("+目录")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pending = PendingAction::NewFolder;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("exp-rename")
                            .ghost()
                            .xsmall()
                            .label("重命名")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pending = PendingAction::Rename;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("exp-delete")
                            .ghost()
                            .xsmall()
                            .label("删除")
                            .on_click({
                                let state_ref = state_ref.clone();
                                move |_, _, cx| {
                                    state_ref.update(cx, |s, cx| s.delete_selected(cx));
                                }
                            }),
                    )
                    .child(
                        Button::new("exp-refresh")
                            .ghost()
                            .xsmall()
                            .label("刷新")
                            .on_click({
                                let state_ref = state_ref.clone();
                                move |_, _, cx| {
                                    state_ref.update(cx, |s, cx| {
                                        s.refresh_tree();
                                        cx.notify();
                                    });
                                }
                            }),
                    ),
            )
            .when(self.pending != PendingAction::None, |d| {
                let label = match self.pending {
                    PendingAction::NewFile => "新建文件:",
                    PendingAction::NewFolder => "新建目录:",
                    PendingAction::Rename => "重命名为:",
                    PendingAction::None => "",
                };
                d.child(
                    div()
                        .px_2()
                        .py_1()
                        .flex()
                        .items_center()
                        .gap_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(div().text_xs().text_color(cx.theme().muted_foreground).child(label))
                        .child(div().flex_1().child(Input::new(&self.name_input).xsmall())),
                )
            })
            .child(if !has_workspace {
                div()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("尚未打开工作区。可从上方打开目录，或直接基于模板新建 C 项目："),
                    )
                    .child(
                        Button::new("tpl-single")
                            .outline()
                            .small()
                            .label("新建：单文件 C 项目")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.create_template_in_picked_folder(
                                    ProjectTemplate::SingleFile,
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("tpl-make")
                            .outline()
                            .small()
                            .label("新建：Makefile 项目")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.create_template_in_picked_folder(
                                    ProjectTemplate::Makefile,
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("tpl-cmake")
                            .outline()
                            .small()
                            .label("新建：CMake 项目")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.create_template_in_picked_folder(
                                    ProjectTemplate::CMake,
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .into_any_element()
            } else {
                div()
                    .id("explorer-tree-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .py_1()
                    .children(entries.into_iter().enumerate().map(|(ix, entry)| {
                        let is_selected = selected.as_ref() == Some(&entry.path);
                        let indent = px((entry.depth as f32) * 14.0 + 8.0);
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

                        div()
                            .id(("tree-row", ix))
                            .w_full()
                            .pl(indent)
                            .pr_2()
                            .py_0p5()
                            .text_xs()
                            .cursor_pointer()
                            .when(is_selected, |el| el.bg(cx.theme().accent).text_color(cx.theme().accent_foreground))
                            .hover(|el| el.bg(cx.theme().secondary))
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
                    }))
                    .into_any_element()
            })
    }
}
