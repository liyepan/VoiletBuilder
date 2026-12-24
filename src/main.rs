mod debugger;
mod lsp;
mod project;
mod terminal;
mod theme;
mod toolchain;
mod ui;

use gpui_kit::component::theme::ThemeMode;
use gpui_kit::*;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            theme::apply_m3_theme(ThemeMode::Dark, None, cx);
            ui::register_keybindings(cx);

            let bounds = Bounds::centered(None, size(px(1440.0), px(900.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("VoiletBuilder — C 语言 IDE".into()),
                    ..Default::default()
                }),
                window_min_size: Some(size(px(960.0), px(640.0))),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| ui::IdeWorkspace::new(window, cx))
            })
            .detach_and_log_err(cx);
        });
}
