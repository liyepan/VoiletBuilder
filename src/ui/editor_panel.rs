use crate::project::ProjectTemplate;
use crate::theme::{M3ButtonKind, m3_badge, m3_button, m3_card};
use crate::ui::IdeState;
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::Editor;
use gpui_kit::prelude::*;
use gpui_kit::*;

pub struct EditorPanel {
    state: Entity<IdeState>,
    focus_handle: FocusHandle,
}

impl EditorPanel {
    pub fn new(state: Entity<IdeState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            focus_handle: cx.focus_handle(),
        }
    }

    fn pick_and_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    fn pick_and_create(&mut self, tpl: ProjectTemplate, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.clone();
        cx.spawn_in(window, async move |_, cx| {
            let picked = cx
                .background_spawn(async { rfd::FileDialog::new().pick_folder() })
                .await;
            if let Some(dir) = picked {
                let _ = state.update_in(cx, |st, window, cx| {
                    st.create_new_project(dir, tpl, window, cx);
                });
            }
        })
        .detach();
    }
}

impl EventEmitter<PanelEvent> for EditorPanel {}

impl Focusable for EditorPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for EditorPanel {
    fn panel_name(&self) -> &'static str {
        "EditorPanel"
    }

    fn closable(&self, _cx: &App) -> bool {
        false
    }
}

impl Panel for EditorPanel {
    fn title(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        "代码编辑器"
    }

    fn title_bar(&self, _cx: &App) -> bool {
        false
    }

    fn inner_padding(&self, _cx: &App) -> bool {
        false
    }
}

impl Render for EditorPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = self.state.read(cx);
        let p = st.palette();
        let active_idx = st.active_tab;
        let tabs_meta: Vec<(usize, String, bool)> = st
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| (i, t.title.clone(), t.dirty))
            .collect();
        let active_editor = active_idx
            .and_then(|i| st.tabs.get(i))
            .map(|t| t.editor.clone());
        let state_ref = self.state.clone();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.surface_container_lowest)
            // M3 Editor Tab Strip
            .child(
                div()
                    .h(px(40.0))
                    .w_full()
                    .px_2p5()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .bg(p.surface_container_low)
                    .border_b_1()
                    .border_color(p.outline_variant)
                    .children(tabs_meta.into_iter().map(|(ix, title, dirty)| {
                        let is_active = active_idx == Some(ix);
                        let st_sel = state_ref.clone();
                        let st_close = state_ref.clone();

                        div()
                            .id(("editor-tab", ix))
                            .h(px(30.0))
                            .pl_3()
                            .pr_1p5()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .cursor_pointer()
                            .when(is_active, |el| {
                                el.bg(p.primary_container)
                                    .text_color(p.on_primary_container)
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(!is_active, |el| {
                                el.bg(p.surface_container)
                                    .text_color(p.on_surface_variant)
                                    .hover(|h| h.bg(p.surface_container_high))
                            })
                            .on_click(move |_, _, cx| {
                                st_sel.update(cx, |s, cx| {
                                    s.active_tab = Some(ix);
                                    cx.notify();
                                });
                            })
                            .when(dirty, |el| {
                                el.child(div().size(px(7.0)).rounded_full().bg(p.primary))
                            })
                            .child(title)
                            // Distinct clickable circular close button with stop_propagation
                            .child(
                                div()
                                    .id(("close-tab", ix))
                                    .size(px(20.0))
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .cursor_pointer()
                                    .hover(|h| h.bg(p.error_container).text_color(p.on_error_container))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        st_close.update(cx, |s, cx| s.close_tab(ix, cx));
                                    })
                                    .child("×"),
                            )
                    })),
            )
            // Editor canvas or M3 Welcome Hub
            .child(if let Some(editor_state) = active_editor {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(Editor::new(&editor_state).h(relative(1.0)).bordered(false))
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_6()
                    .child(
                        m3_card(&p)
                            .w(px(520.0))
                            .p_6()
                            .gap_4()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(m3_badge("Material Design 3", p.primary_container, p.on_primary_container))
                                    .child(m3_badge("Rust + GPUI Kit", p.secondary_container, p.on_secondary_container))
                                    .child(m3_badge("零 WebView", p.tertiary_container, p.on_tertiary_container)),
                            )
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.on_surface)
                                    .child("VoiletBuilder — 原生 C 语言 IDE"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(p.on_surface_variant)
                                    .child("内置 Tree-sitter C 语法高亮、clangd LSP、GCC/Clang/CMake/Make 构建系统、GDB/MI2 调试器与 PTY 集成终端。"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(m3_button(
                                        "welcome-open",
                                        "打开项目目录 (Ctrl+O)",
                                        M3ButtonKind::Filled,
                                        &p,
                                        false,
                                        cx.listener(|this, _, window, cx| {
                                            this.pick_and_open(window, cx);
                                        }),
                                    ))
                                    .child(m3_button(
                                        "welcome-cmake",
                                        "新建 CMake 项目",
                                        M3ButtonKind::FilledTonal,
                                        &p,
                                        false,
                                        cx.listener(|this, _, window, cx| {
                                            this.pick_and_create(ProjectTemplate::CMake, window, cx);
                                        }),
                                    ))
                                    .child(m3_button(
                                        "welcome-single",
                                        "新建单文件 C",
                                        M3ButtonKind::Outlined,
                                        &p,
                                        false,
                                        cx.listener(|this, _, window, cx| {
                                            this.pick_and_create(ProjectTemplate::SingleFile, window, cx);
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .pt_2()
                                    .border_t_1()
                                    .border_color(p.outline_variant)
                                    .text_xs()
                                    .text_color(p.on_surface_variant)
                                    .child("快捷键: Ctrl+S 保存 · F7 构建 · F5 构建并运行 · F9 断点 · F10/F11 单步调试"),
                            ),
                    )
                    .into_any_element()
            })
    }
}
