use std::env;
use std::path::PathBuf;

fn main() {
    let crate_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let manifest_dir = crate_dir
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.to_path_buf())
        .unwrap_or(crate_dir);

    // 链接 C++/CLI 桥接库
    println!("cargo:rustc-link-search=native={}", manifest_dir.display());
    println!("cargo:rustc-link-lib=dylib=ohm_bridge");

    // 运行时 DLL 放在 target/debug 与 exe 同目录
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".into());
    let target_dir = PathBuf::from(env::var("OUT_DIR").unwrap())
        .ancestors()
        .nth(3)
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| manifest_dir.join("target").join(&profile));
    for dll in ["ohm_bridge.dll", "LibreHardwareMonitorLib.dll"] {
        let src = manifest_dir.join(dll);
        let dst = target_dir.join(dll);
        if src.exists() && src != dst {
            let _ = std::fs::copy(&src, &dst);
        }
    }

    println!(
        "cargo:rerun-if-changed={}",
        manifest_dir.join("ohm_bridge.lib").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        manifest_dir.join("ohm_bridge.dll").display()
    );
}
