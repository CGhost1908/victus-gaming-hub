//! Embeds the admin manifest and the app icon.

use std::path::PathBuf;
use std::process::Command;

/// Newest x64 rc.exe of the installed Windows SDKs.
fn find_rc() -> Option<PathBuf> {
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&kits)
        .ok()?
        .filter_map(|entry| entry.ok().map(|e| e.path().join(r"x64\rc.exe")))
        .filter(|path| path.exists())
        .collect();
    versions.sort();
    versions.pop()
}

fn main() {
    // BIOS WMI calls need admin rights, so the manifest asks for elevation.
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bins=/MANIFESTUAC:level='requireAdministrator' uiAccess='false'"
    );
    println!("cargo:rerun-if-changed=build.rs");
    // The Store build takes its logo and icons from a folder of its own.
    let assets = if std::env::var_os("CARGO_FEATURE_STORE").is_some() {
        "assets/store"
    } else {
        "assets"
    };
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
    println!("cargo:rustc-env=BRAND_ASSETS={manifest}/{assets}");
    println!("cargo:rerun-if-changed={assets}/app.ico");

    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let icon = std::fs::canonicalize(format!("{assets}/app.ico")).expect("app.ico is missing");
    let script = out.join("app.rc");
    let resource = out.join("app.res");
    let icon_path = icon
        .display()
        .to_string()
        .replace(r"\\?\", "")
        .replace('\\', "\\\\");
    std::fs::write(&script, format!("1 ICON \"{icon_path}\"\n")).expect("write app.rc");
    let Some(rc) = find_rc() else {
        println!("cargo:warning=rc.exe not found; building without an icon");
        return;
    };
    let status = Command::new(rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&resource)
        .arg(&script)
        .status()
        .expect("run rc.exe");
    assert!(status.success(), "rc.exe failed");
    println!("cargo:rustc-link-arg-bins={}", resource.display());
}
