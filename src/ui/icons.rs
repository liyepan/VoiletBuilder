use nsh_core::prelude::*;

/// Consistent 24-unit line icons, drawn as native SVG.
pub fn ico(name: &str, size: f32) -> View {
    let path = match name {
        "play" => "<path d=\"M7 4.5v15l12-7.5z\"/>",
        "hammer" => "<path d=\"m14 6 4-4 6 6-4 4z\"/><path d=\"m15 9-11 11a1.5 1.5 0 0 1-2-2L13 7\"/><path d=\"m10 8 4-4\"/>",
        "bug" => "<rect x=\"8\" y=\"7\" width=\"8\" height=\"13\" rx=\"4\"/><path d=\"M9 7a3 3 0 0 1 6 0M3 11h5m8 0h5M3 17h5m8 0h5M5 5l3 3m11-3-3 3M5 21l3-3m11 3-3-3M12 10v10\"/>",
        "stop" => "<rect x=\"6\" y=\"6\" width=\"12\" height=\"12\" rx=\"1\"/>",
        "clean" => "<path d=\"m14 4 6 6\"/><path d=\"m17 7-7 7\"/><path d=\"m8 13 5 5-3 3H4v-5z\"/><path d=\"M4 3v4M2 5h4\"/>",
        "save" => "<path d=\"M5 3h12l4 4v14H3V3z\"/><path d=\"M7 3v6h10V3M7 21v-8h10v8\"/>",
        "files" => "<path d=\"M15 2H9a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z\"/><path d=\"M3 7v13a2 2 0 0 0 2 2h12M15 2v6h6\"/>",
        "folder" => "<path d=\"M3 6a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z\"/>",
        "folderopen" => "<path d=\"M3 18V5a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v2\"/><path d=\"M3 18 6 11h16l-3 8H5a2 2 0 0 1-2-1z\"/>",
        "folderplus" => "<path d=\"M3 19V5a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v11z\"/><path d=\"M12 9v8m-4-4h8\"/>",
        "file" => "<path d=\"M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z\"/><path d=\"M14 2v6h6\"/>",
        "filecode" => "<path d=\"M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z\"/><path d=\"M14 2v6h6M10 12l-2 3 2 3m4-6 2 3-2 3\"/>",
        "fileplus" => "<path d=\"M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z\"/><path d=\"M14 2v6h6M12 11v8m-4-4h8\"/>",
        "buildfile" => "<path d=\"M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z\"/><path d=\"M14 2v6h6M8 13h8M8 17h8\"/>",
        "search" => "<circle cx=\"11\" cy=\"11\" r=\"7\"/><path d=\"m20 20-4-4\"/>",
        "terminal" => "<rect x=\"3\" y=\"4\" width=\"18\" height=\"16\" rx=\"2\"/><path d=\"m7 9 3 3-3 3m6 0h4\"/>",
        "sun" => "<circle cx=\"12\" cy=\"12\" r=\"4\"/><path d=\"M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5\"/>",
        "moon" => "<path d=\"M21 13A9 9 0 1 1 11 3a7 7 0 0 0 10 10z\"/>",
        "closeproject" => "<path d=\"M10 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h5\"/><path d=\"M14 16l4-4-4-4m4 4H8\"/>",
        "refresh" => "<path d=\"M20 7v5h-5M4 17v-5h5\"/><path d=\"M6.1 7a7 7 0 0 1 11.6-2L20 8M4 16l2.3 3A7 7 0 0 0 17.9 17\"/>",
        "right" => "<path d=\"m9 6 6 6-6 6\"/>",
        "up" => "<path d=\"m6 15 6-6 6 6\"/>",
        "down" => "<path d=\"m6 9 6 6 6-6\"/>",
        "edit" => "<path d=\"m15 5 4 4M4 20l4.5-1L20 7.5a2.1 2.1 0 0 0-3-3L5.5 16z\"/>",
        "trash" => "<path d=\"M3 6h18M8 6V3h8v3m-11 0 1 15h12l1-15M10 10v7m4-7v7\"/>",
        "close" => "<path d=\"m6 6 12 12M18 6 6 18\"/>",
        "clear" => "<path d=\"m4 14 10-10 7 7-10 10H8z\"/><path d=\"m9 9 7 7m-4 5h10\"/>",
        "error" => "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"m9 9 6 6m0-6-6 6\"/>",
        "warning" => "<path d=\"M12 3 2 21h20z\"/><path d=\"M12 9v5m0 3v.5\"/>",
        "info" => "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M12 11v6m0-10v.5\"/>",
        "code" => "<path d=\"m8 7-5 5 5 5m8-10 5 5-5 5m-3-14-2 18\"/>",
        "compiler" => "<rect x=\"5\" y=\"5\" width=\"14\" height=\"14\" rx=\"2\"/><path d=\"M9 1v4m6-4v4m-6 14v4m6-4v4M1 9h4m-4 6h4m14-6h4m-4 6h4M9 9h6v6H9z\"/>",
        _ => "",
    };
    let markup = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{path}</svg>"
    );
    view()
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(nsh_core::element::svg(nsh_core::element::ImageSrc::svg_markup(&markup)).w(px(size)).h(px(size)))
}
