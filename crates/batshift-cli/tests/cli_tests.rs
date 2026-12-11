use std::path::{Path, PathBuf};
use std::process::Command;

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn cli_init_build_inspect_and_run_roundtrip() {
    let tmp = std::env::temp_dir().join(format!(
        "batshift_cli_test_{}_{:08x}",
        std::process::id(),
        rand::random::<u32>()
    ));
    std::fs::create_dir_all(&tmp).unwrap();

    let cli_bin = env!("CARGO_BIN_EXE_batshift");
    let stub_dir = workspace_root().join("target").join("release");

    // 1. batshift init
    let init_out = Command::new(cli_bin)
        .args(["init", "--name", "CliDemo"])
        .arg(&tmp)
        .output()
        .expect("run batshift init");
    assert!(
        init_out.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&init_out.stderr)
    );
    assert!(tmp.join("batshift.toml").is_file());
    assert!(tmp.join("main.bat").is_file());

    // 2. batshift build
    let out_exe = tmp.join("dist").join("cli_demo.exe");
    let build_out = Command::new(cli_bin)
        .arg("build")
        .arg(tmp.join("batshift.toml"))
        .arg("-o")
        .arg(&out_exe)
        .arg("--stub-dir")
        .arg(&stub_dir)
        .output()
        .expect("run batshift build");
    assert!(
        build_out.status.success(),
        "build failed: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );
    assert!(out_exe.is_file());

    // 3. batshift inspect --json
    let inspect_out = Command::new(cli_bin)
        .args(["inspect", "--json"])
        .arg(&out_exe)
        .output()
        .expect("run batshift inspect");
    assert!(
        inspect_out.status.success(),
        "inspect failed: {}",
        String::from_utf8_lossy(&inspect_out.stderr)
    );
    let json_val: serde_json::Value =
        serde_json::from_slice(&inspect_out.stdout).expect("valid inspect json");
    assert_eq!(json_val["payload_metadata"]["project_name"], "CliDemo");
    assert_eq!(json_val["has_manifest"], true);
    assert_eq!(json_val["has_version_info"], true);

    // 4. Run generated exe
    let run_out = Command::new(&out_exe).output().expect("run built exe");
    assert!(run_out.status.success());
    let stdout = String::from_utf8_lossy(&run_out.stdout);
    assert!(stdout.contains("Running "), "stdout:\n{stdout}");

    let _ = std::fs::remove_dir_all(&tmp);
}
