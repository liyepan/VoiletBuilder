use crate::ui::IdeState;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::Editor;
use gpui_kit::component::theme::ActiveTheme;
use gpui_kit::component::Sizable;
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
            .bg(cx.theme().background)
            .child(
                div()
                    .h(px(34.0))
                    .w_full()
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_1()
                    .bg(cx.theme().tab_bar)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .children(tabs_meta.into_iter().map(|(ix, title, dirty)| {
                        let is_active = active_idx == Some(ix);
                        let label = if dirty {
                            format!("● {title}")
                        } else {
                            title
                        };
                        let st_sel = state_ref.clone();
                        let st_close = state_ref.clone();
                        div()
                            .id(("editor-tab", ix))
                            .px_2p5()
                            .py_1()
                            .rounded_t_sm()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .cursor_pointer()
                            .when(is_active, |el| {
                                el.bg(cx.theme().background)
                                    .text_color(cx.theme().foreground)
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(!is_active, |el| {
                                el.text_color(cx.theme().muted_foreground)
                                    .hover(|h| h.bg(cx.theme().secondary))
                            })
                            .on_click(move |_, _, cx| {
                                st_sel.update(cx, |s, cx| {
                                    s.active_tab = Some(ix);
                                    cx.notify();
                                });
                            })
                            .child(label)
                            .child(
                                Button::new(("close-tab", ix))
                                    .ghost()
                                    .xsmall()
                                    .label("×")
                                    .on_click(move |_, _, cx| {
                                        st_close.update(cx, |s, cx| s.close_tab(ix, cx));
                                    }),
                            )
                    })),
            )
            .child(if let Some(editor_state) = active_editor {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(Editor::new(&editor_state).h(relative(1.0)).bordered(false))
            } else {
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().foreground)
                            .child("VoiletBuilder — 原生 C 语言 IDE"),
                    )
                    .child(div().text_sm().child("基于 Rust + GPUI Kit 构建，零 WebView 依赖"))
                    .child(
                        div()
                            .text_xs()
                            .child("快捷键: Ctrl+O 打开目录 · Ctrl+S 保存 · F7 构建 · F5 构建并运行 · F9 断点"),
                    )
            })
    }
}
