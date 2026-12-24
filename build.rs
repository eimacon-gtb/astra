//! Embed the Astra icon and version strings in the Windows executable,
//! so Explorer, the taskbar and Alt-Tab show the same A logo as the app.

fn main() {
    println!("cargo:rerun-if-changed=assets/astra.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");

    // The build script runs on the host, so ask Cargo what is being built.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let version = format!("{}.0", env!("CARGO_PKG_VERSION"));

    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/astra.ico");
    res.set("FileDescription", "Astra");
    res.set("ProductName", "Astra");
    res.set("FileVersion", &version);
    res.set("ProductVersion", &version);
    res.set("OriginalFilename", "Astra.exe");
    res.set("LegalCopyright", "Astra");

    if let Err(error) = res.compile() {
        println!("cargo:warning=Windows icon/version resource skipped: {error}");
    }
}
