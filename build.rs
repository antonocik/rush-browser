fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=installer/windows/rush.ico");
    #[cfg(windows)]
    windows_metadata();
}

/// Explorer, the installer and the uninstall entry all read these values, so the exe needs a real
/// icon and version resource instead of the anonymous default.
#[cfg(windows)]
fn windows_metadata() {
    let parts: Vec<u64> = std::env::var("CARGO_PKG_VERSION")
        .unwrap_or_default()
        .split('.')
        .map(|p| p.parse().unwrap_or(0))
        .collect();
    let part = |i: usize| parts.get(i).copied().unwrap_or(0);
    let packed = (part(0) << 48) | (part(1) << 32) | (part(2) << 16);

    let mut res = winresource::WindowsResource::new();
    res.set_icon("installer/windows/rush.ico");
    res.set("ProductName", "Rush Browser");
    res.set("FileDescription", "Rush Browser - a small browser shell with a Rust engine");
    res.set("CompanyName", "Rush");
    res.set("LegalCopyright", "Rush");
    res.set("OriginalFilename", "rush-browser.exe");
    res.set("InternalName", "rush-browser");
    res.set_version_info(winresource::VersionInfo::FILEVERSION, packed);
    res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, packed);

    // A resource-compiler hiccup must not sink the whole Windows build; the installer still works
    // without the icon.
    if let Err(e) = res.compile() {
        println!("cargo:warning=gagal menyematkan resource Windows: {e}");
    }
}
