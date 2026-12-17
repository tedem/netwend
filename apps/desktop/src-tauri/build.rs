use std::path::Path;

fn main() {
    let target = std::env::var("TARGET").expect("Cargo sets TARGET");
    stand_in(
        &target,
        "usque",
        "no built-in WARP client in this build: run scripts/build-usque.sh to add it",
    );
    // Only the macOS app carries wireproxy (tauri.macos.conf.json).
    if target.ends_with("-apple-darwin") {
        stand_in(
            &target,
            "wireproxy",
            "no WireGuard in this build: run scripts/build-wireproxy.sh to add it",
        );
    }
    tauri_build::build()
}

/// Tauri refuses to build without the files `externalBin` names. When the
/// script that builds `name` has not been run, an empty stand-in lets the
/// app build anyway; Netwend treats an empty file as missing.
///
/// A universal macOS build compiles each architecture on its own, but
/// bundles the one `<name>-universal-apple-darwin`; with that file there, the
/// stand-ins are never bundled and need no warning.
fn stand_in(target: &str, name: &str, warning: &str) {
    let suffix = if target.contains("windows") {
        ".exe"
    } else {
        ""
    };
    let path = format!("binaries/{name}-{target}{suffix}");
    let universal = format!("binaries/{name}-universal-apple-darwin");
    println!("cargo:rerun-if-changed={path}");
    println!("cargo:rerun-if-changed={universal}");
    if !Path::new(&path).exists() {
        let bundled = target.ends_with("-apple-darwin")
            && std::fs::metadata(&universal).is_ok_and(|file| file.len() > 0);
        if !bundled {
            println!("cargo:warning={warning}");
        }
        std::fs::create_dir_all("binaries").expect("binaries folder");
        std::fs::write(&path, b"").expect("stand-in");
    }
}
