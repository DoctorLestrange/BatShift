use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../crates/batshift-stub/src");
    println!("cargo:rerun-if-changed=../crates/batshift-stub/Cargo.toml");
    println!("cargo:rerun-if-changed=../crates/batshift-core/src");
    println!("cargo:rerun-if-changed=../crates/batshift-core/Cargo.toml");

    build_and_stage_stubs();
    tauri_build::build();
}

fn build_and_stage_stubs() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let workspace_root = manifest_dir.parent().unwrap();
    let stub_target_dir = workspace_root.join("target").join("stub-cache");
    let staged_dir = manifest_dir.join("stubs");
    std::fs::create_dir_all(&staged_dir).expect("create src-tauri/stubs");

    // Use a dedicated CARGO_TARGET_DIR so invoking cargo inside build.rs never deadlocks
    // on the parent Cargo invocation's target directory lock.
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let status = Command::new(cargo)
        .args(["build", "--release", "-p", "batshift-stub"])
        .env("CARGO_TARGET_DIR", &stub_target_dir)
        .current_dir(workspace_root)
        .status()
        .expect("failed to invoke cargo for batshift-stub");

    if !status.success() {
        panic!("Failed to compile batshift-stub binaries");
    }

    let target_triple = std::env::var("TARGET").unwrap_or_else(|_| "x86_64-pc-windows-msvc".to_string());
    let staged_arch_dir = staged_dir.join(&target_triple);
    std::fs::create_dir_all(&staged_arch_dir).expect("create src-tauri/stubs/<target>");

    let built_release_dir = stub_target_dir.join("release");
    for bin_name in ["batshift-stub-console.exe", "batshift-stub-gui.exe"] {
        let src = built_release_dir.join(bin_name);
        copy_if_changed(&src, &staged_arch_dir.join(bin_name));
        copy_if_changed(&src, &staged_dir.join(bin_name));
    }

    println!("cargo:rustc-env=BATSHIFT_STUBS_DIR={}", staged_dir.display());
}

fn copy_if_changed(src: &Path, dst: &Path) {
    let src_bytes = std::fs::read(src)
        .unwrap_or_else(|e| panic!("Missing built stub at {}: {e}", src.display()));
    if let Ok(existing) = std::fs::read(dst) {
        if existing == src_bytes {
            return;
        }
    }
    std::fs::write(dst, &src_bytes)
        .unwrap_or_else(|e| panic!("Failed to stage stub to {}: {e}", dst.display()));
}
