//! Windows: embed the app icon and version info in the executable.
fn main() {
    println!("cargo:rerun-if-changed=../packaging/icons/Copperwick.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../packaging/icons/Copperwick.ico");
        res.set("ProductName", "Copperwick");
        res.set("FileDescription", "Copperwick");
        res.set("CompanyName", "Copperwick");
        res.set("LegalCopyright", "Copyright 2026 Copperwick");
        if let Err(e) = res.compile() {
            println!("cargo:warning=couldn't embed the Windows icon: {e}");
        }
    }
}
