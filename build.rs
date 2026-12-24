fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("packaging/voiletbuilder.ico");
        res.set("ProductName", "VoiletBuilder");
        res.set("FileDescription", "VoiletBuilder - Native C Language IDE (Rust + GPUI Kit)");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winres failed: {err}");
        }
    }
}
