fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/time-4-128.ico");
        res.set("ProductName", "GOOT - Get Off On Time");
        res.set("FileDescription", "GOOT - Auto Shutdown PC app");
        res.set("LegalCopyright", "ToanBB");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winres failed: {e}");
        }
    }
}
