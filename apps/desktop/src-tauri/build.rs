use std::path::Path;

fn main() {
    stand_in_for_usque();
    tauri_build::build()
}

/// Tauri refuses to build without the files `externalBin` names. When
/// `scripts/build-usque.sh` has not been run, an empty stand-in lets the
/// app build anyway; Netwend treats an empty file as no built-in WARP.
///
/// A universal macOS build compiles each architecture on its own, but
/// bundles the one `usque-universal-apple-darwin`; with that file there, the
/// stand-ins are never bundled and need no warning.
fn stand_in_for_usque() {
    let target = std::env::var("TARGET").expect("Cargo sets TARGET");
    let suffix = if target.contains("windows") {
        ".exe"
    } else {
        ""
    };
    let path = format!("binaries/usque-{target}{suffix}");
    let universal = "binaries/usque-universal-apple-darwin";
    println!("cargo:rerun-if-changed={path}");
    println!("cargo:rerun-if-changed={universal}");
    if !Path::new(&path).exists() {
        let bundled = target.ends_with("-apple-darwin")
            && std::fs::metadata(universal).is_ok_and(|file| file.len() > 0);
        if !bundled {
            println!(
                "cargo:warning=no built-in WARP client in this build: run scripts/build-usque.sh to add it"
            );
        }
        std::fs::create_dir_all("binaries").expect("binaries folder");
        std::fs::write(&path, b"").expect("usque stand-in");
    }
}
