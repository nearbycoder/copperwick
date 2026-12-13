//! Windows: embed the app icon and version info in the executable.
//! macOS: link clang's runtime builtins (see below).
fn main() {
    println!("cargo:rerun-if-changed=../packaging/icons/Copperwick.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../packaging/icons/Copperwick.ico");
        res.set("ProductName", "Copperwick");
        res.set("FileDescription", "Copperwick");
        res.set("CompanyName", "Copperwick");
        res.set("LegalCopyright", "Copyright 2026 nearbycoder and contributors (MIT)");
        if let Err(e) = res.compile() {
            println!("cargo:warning=couldn't embed the Windows icon: {e}");
        }
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        // Match macOS/Linux's 8 MiB main-thread stack (MSVC defaults to 1 MiB, which debug
        // headless smoke renders can exceed).
        println!("cargo:rustc-link-arg=/STACK:8388608");
    }
    // llama.cpp's Metal code checks `@available(macOS …)` above our deployment target. Some Apple
    // clangs compile that to a call to `__isPlatformVersionAtLeast` in compiler-rt, which rustc's
    // link line (`-nodefaultlibs`) leaves out. Link clang's builtins archive so either toolchain
    // links; only the members that resolve something are pulled in.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && let Ok(out) = std::process::Command::new("xcrun").args(["clang", "--print-resource-dir"]).output()
    {
        let dir = std::path::PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()).join("lib/darwin");
        if dir.join("libclang_rt.osx.a").exists() {
            println!("cargo:rustc-link-search=native={}", dir.display());
            println!("cargo:rustc-link-lib=static=clang_rt.osx");
        } else {
            println!("cargo:warning=libclang_rt.osx.a not found in {}", dir.display());
        }
    }
}
