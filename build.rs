fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        if std::path::Path::new("assets/icon.ico").exists() {
            res.set_icon("assets/icon.ico");
        }
        res.set("ProductName", "RustyGet");
        res.set("FileDescription", "RustyGet — Built with Rust. Designed for Windows.");
        res.set("OriginalFilename", "RustyGet.exe");
        res.set("InternalName", "RustyGet");
        res.set("CompanyName", "Tombytee");
        res.set("LegalCopyright", "Copyright (c) 2026 Tombytee. MIT License.");
        let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "1.0.0".into());
        res.set("FileVersion", &version);
        res.set("ProductVersion", &version);
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows resources: {err}");
        }
    }
}
