fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        let icon = std::path::Path::new("../../assets/app.ico");
        if icon.exists() {
            res.set_icon("../../assets/app.ico");
        }
        res.set("ProductName", "WinScript");
        res.set(
            "FileDescription",
            "WinScript - Pure Rust Windows Script & Daemon Manager",
        );
        res.set("LegalCopyright", "MIT License");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource compile failed: {err}");
        }
    }
    println!("cargo:rerun-if-changed=../../assets/app.ico");
}
