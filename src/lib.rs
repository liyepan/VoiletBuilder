//! VoiletBuilder — a native C language IDE on Native Shell (all Rust, no WebView).

pub mod debugger;
pub mod lsp;
pub mod project;
pub mod terminal;
pub mod toolchain;
pub mod compilers;
pub mod vbproj;
pub mod buildsys;
pub mod ui;

pub use ui::App;
