// Embeds the application icon and version info into the Windows executable,
// so Explorer, shortcuts and the taskbar show the VoiletBuilder icon.
fn main() {
    println!("cargo:rerun-if-changed=packaging/voiletbuilder.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("packaging/voiletbuilder.ico")
            .set("ProductName", "VoiletBuilder")
            .set("FileDescription", "VoiletBuilder C IDE")
            .set("CompanyName", "liyepan");
        if let Err(e) = res.compile() {
            panic!("failed to embed Windows icon: {e}");
        }
    }
}
