use batshift_core::config::{EmbeddedFileEntry, IdentitySection};
use batshift_core::{
    build_executable, inspect_executable, BuildRequest, BuildSecrets, EncryptionMode,
    ExecutionMode, ProjectConfig, ScriptType, UacLevel, WorkingDirMode,
};
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;
use std::os::windows::process::CommandExt;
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

fn find_stub_binary(name: &str) -> PathBuf {
    let root = workspace_root();
    let rel = root.join("target").join("release").join(name);
    if rel.is_file() {
        return rel;
    }
    let dbg = root.join("target").join("debug").join(name);
    if dbg.is_file() {
        return dbg;
    }
    let status = Command::new("cargo")
        .args(["build", "-p", "batshift-stub"])
        .current_dir(&root)
        .status()
        .expect("failed to build batshift-stub");
    assert!(status.success(), "cargo build -p batshift-stub failed");
    assert!(dbg.is_file(), "stub binary still missing at {}", dbg.display());
    dbg
}

fn make_temp_test_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "batshift_e2e_{tag}_{}_{:08x}",
        std::process::id(),
        rand::random::<u32>()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn e2e_batch_console_args_assets_exitcode_and_cleanup() {
    let stub = find_stub_binary("batshift-stub-console.exe");
    let work = make_temp_test_dir("bat_console");
    let caller_cwd = work.join("caller_cwd");
    std::fs::create_dir_all(&caller_cwd).unwrap();

    let asset_path = work.join("embedded_note.txt");
    std::fs::write(&asset_path, "SECRET_ASSET_CONTENT_12345").unwrap();

    let script = r#"@echo off
setlocal enabledelayedexpansion
echo BATSHIFT_DIR=%BATSHIFT_DIR%
echo BATSHIFT_EXE=%BATSHIFT_EXE%
echo CWD=%CD%
set "A1=%~1"
set "A2=%~2"
set "A3=%~3"
set "A4=%~4"
echo ARG1=[!A1!]
echo ARG2=[!A2!]
echo ARG3=[!A3!]
echo ARG4=[!A4!]
type "%BATSHIFT_DIR%\nested\note.txt"
echo.
exit /b 42
"#;

    let mut cfg = ProjectConfig::default();
    cfg.project.name = "E2EBatchTest".to_string();
    cfg.project.script_type = ScriptType::Batch;
    cfg.project.inline_script = Some(script.to_string());
    cfg.build.execution_mode = ExecutionMode::Console;
    cfg.build.working_dir = WorkingDirMode::Caller;
    cfg.build.utf8_mode = true;
    cfg.embedded_files.push(EmbeddedFileEntry {
        source: asset_path,
        target: "nested/note.txt".to_string(),
    });

    let out_exe = work.join("e2e_batch_app.exe");
    let report = build_executable(BuildRequest {
        config: &cfg,
        base_dir: &work,
        stub_exe_path: &stub,
        output_exe_path: &out_exe,
        secrets: BuildSecrets::default(),
    })
    .expect("build_executable failed");

    assert!(out_exe.is_file());
    assert_eq!(report.embedded_file_count, 1);

    // Execute with spaces, unquoted & special chars, quoted spaces/equals, and key:value
    let output = Command::new(&out_exe)
        .args(["plainArg", "hello world", "foo&bar"])
        .raw_arg(r#""k=v""#)
        .current_dir(&caller_cwd)
        .output()
        .expect("failed to execute built exe");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(42),
        "Expected exit code 42. stdout:\n{stdout}\nstderr:\n{stderr}"
    );

    // Parse BATSHIFT_DIR from stdout and verify it was completely deleted after exit
    let batshift_dir = stdout
        .lines()
        .find_map(|l| l.strip_prefix("BATSHIFT_DIR="))
        .map(|s| s.trim())
        .expect("BATSHIFT_DIR missing from stdout");
    assert!(
        !Path::new(batshift_dir).exists(),
        "Temp extraction directory was NOT deleted: {batshift_dir}"
    );

    let batshift_exe = stdout
        .lines()
        .find_map(|l| l.strip_prefix("BATSHIFT_EXE="))
        .map(|s| s.trim())
        .expect("BATSHIFT_EXE missing from stdout");
    assert_eq!(
        batshift_exe.to_ascii_lowercase(),
        out_exe.to_string_lossy().to_ascii_lowercase()
    );

    let cwd_line = stdout
        .lines()
        .find_map(|l| l.strip_prefix("CWD="))
        .map(|s| s.trim())
        .expect("CWD missing from stdout");
    assert_eq!(
        cwd_line.to_ascii_lowercase(),
        caller_cwd.to_string_lossy().to_ascii_lowercase()
    );

    assert!(stdout.contains("ARG1=[plainArg]"), "stdout:\n{stdout}");
    assert!(stdout.contains("ARG2=[hello world]"), "stdout:\n{stdout}");
    assert!(stdout.contains("ARG3=[foo&bar]"), "stdout:\n{stdout}");
    assert!(stdout.contains("ARG4=[k=v]"), "stdout:\n{stdout}");
    assert!(stdout.contains("SECRET_ASSET_CONTENT_12345"), "stdout:\n{stdout}");

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn e2e_powershell_console_args_assets_and_cleanup() {
    let stub = find_stub_binary("batshift-stub-console.exe");
    let work = make_temp_test_dir("ps1_console");

    let asset_path = work.join("ps_asset.txt");
    std::fs::write(&asset_path, "PS_EMBEDDED_PAYLOAD_OK").unwrap();

    let script = r#"
Write-Output ("PS_ARG0=" + $args[0])
Write-Output ("PS_ARG1=" + $args[1])
Write-Output ("PS_DIR=" + $env:BATSHIFT_DIR)
Write-Output ("PS_FILE=" + (Get-Content -Raw (Join-Path $env:BATSHIFT_DIR "data.txt")))
exit 7
"#;

    let mut cfg = ProjectConfig::default();
    cfg.project.name = "E2EPowerShellTest".to_string();
    cfg.project.script_type = ScriptType::PowerShell;
    cfg.project.inline_script = Some(script.to_string());
    cfg.build.execution_mode = ExecutionMode::Console;
    cfg.embedded_files.push(EmbeddedFileEntry {
        source: asset_path,
        target: "data.txt".to_string(),
    });

    let out_exe = work.join("e2e_ps_app.exe");
    build_executable(BuildRequest {
        config: &cfg,
        base_dir: &work,
        stub_exe_path: &stub,
        output_exe_path: &out_exe,
        secrets: BuildSecrets::default(),
    })
    .expect("build_executable ps1 failed");

    let output = Command::new(&out_exe)
        .args(["first arg", "a&b"])
        .output()
        .expect("failed to execute ps1 exe");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(7),
        "Expected exit code 7. stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(stdout.contains("PS_ARG0=first arg"), "stdout:\n{stdout}");
    assert!(stdout.contains("PS_ARG1=a&b"), "stdout:\n{stdout}");
    assert!(stdout.contains("PS_FILE=PS_EMBEDDED_PAYLOAD_OK"), "stdout:\n{stdout}");

    let ps_dir = stdout
        .lines()
        .find_map(|l| l.strip_prefix("PS_DIR="))
        .map(|s| s.trim())
        .expect("PS_DIR missing");
    assert!(!Path::new(ps_dir).exists(), "PS temp dir not deleted: {ps_dir}");

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn e2e_gui_stub_and_pe_inspection() {
    let stub = find_stub_binary("batshift-stub-gui.exe");
    let work = make_temp_test_dir("gui_inspect");

    // Generate a PNG icon to test icon + version + manifest + obfuscated encryption + inspect
    let img = RgbaImage::from_pixel(64, 64, Rgba([0x10, 0xB9, 0x81, 0xFF]));
    let mut png_buf = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut png_buf, ImageFormat::Png)
        .unwrap();
    let icon_path = work.join("app_icon.png");
    std::fs::write(&icon_path, png_buf.into_inner()).unwrap();

    let marker_file = work.join("gui_ran.txt");
    let script = format!(
        "@echo off\r\necho GUI_OK>%1\r\necho %BATSHIFT_DIR%>\"{}\"\r\n",
        work.join("temp_dir_seen.txt").display()
    );

    let mut cfg = ProjectConfig::default();
    cfg.project.name = "GuiDemo".to_string();
    cfg.project.script_type = ScriptType::Batch;
    cfg.project.inline_script = Some(script);
    cfg.build.execution_mode = ExecutionMode::Gui;
    cfg.build.uac_level = UacLevel::AsInvoker;
    cfg.security.encryption_mode = EncryptionMode::ObfuscatedKey;
    cfg.identity = IdentitySection {
        icon: Some(icon_path),
        file_version: "3.1.4.1".to_string(),
        product_version: "3.1.4.0".to_string(),
        product_name: "GuiDemo Product".to_string(),
        company_name: "BatShift QA".to_string(),
        file_description: "GUI Stub E2E Binary".to_string(),
        legal_copyright: "MIT".to_string(),
        original_filename: "gui_demo.exe".to_string(),
    };

    let out_exe = work.join("gui_demo.exe");
    build_executable(BuildRequest {
        config: &cfg,
        base_dir: &work,
        stub_exe_path: &stub,
        output_exe_path: &out_exe,
        secrets: BuildSecrets::default(),
    })
    .expect("build_executable gui failed");

    let status = Command::new(&out_exe)
        .arg(&marker_file)
        .status()
        .expect("run gui exe");
    assert_eq!(status.code(), Some(0));
    assert_eq!(std::fs::read_to_string(&marker_file).unwrap().trim(), "GUI_OK");

    let temp_dir_seen = std::fs::read_to_string(work.join("temp_dir_seen.txt")).unwrap();
    assert!(!Path::new(temp_dir_seen.trim()).exists());

    let report = inspect_executable(&out_exe, None).expect("inspect_executable failed");
    assert_eq!(report.pe_subsystem, "Windows GUI");
    assert!(report.has_manifest);
    assert!(report.has_version_info);
    assert!(report.has_icon);
    let hdr = report.payload_header.expect("payload header");
    assert!(hdr.is_encrypted());
    assert!(hdr.is_compressed());
    let meta = report.payload_metadata.expect("payload metadata");
    assert_eq!(meta.project_name, "GuiDemo");
    assert_eq!(meta.execution_mode, ExecutionMode::Gui);

    // Verify Windows GetFileVersionInfoW + VerQueryValueW directly on the compiled .exe on disk
    unsafe {
        use windows::core::{w, HSTRING, PCWSTR};
        use windows::Win32::Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
        };
        let wide_exe = HSTRING::from(out_exe.as_os_str());
        let mut handle = 0u32;
        let size = GetFileVersionInfoSizeW(&wide_exe, Some(&mut handle));
        assert!(size > 0, "GetFileVersionInfoSizeW returned 0 for built exe");
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(
            &wide_exe,
            handle,
            size,
            buf.as_mut_ptr() as *mut std::ffi::c_void,
        )
        .expect("GetFileVersionInfoW failed on built exe");

        let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let ok = VerQueryValueW(
            buf.as_ptr() as *const std::ffi::c_void,
            w!(r"\StringFileInfo\040904B0\CompanyName"),
            &mut ptr,
            &mut len,
        );
        assert!(ok.as_bool(), "VerQueryValueW(CompanyName) failed on built exe");
        let wide = std::slice::from_raw_parts(ptr as *const u16, len as usize);
        let company = PCWSTR(wide.as_ptr()).to_string().unwrap();
        assert_eq!(company, "BatShift QA");
    }

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn e2e_batch_lf_goto_and_arch_mismatch_guard() {
    let stub = find_stub_binary("batshift-stub-console.exe");
    let work = make_temp_test_dir("lf_and_arch");

    // 1. Verify architecture mismatch is rejected before building
    let mut bad_cfg = ProjectConfig::default();
    bad_cfg.build.architecture = batshift_core::Architecture::X86;
    let bad_res = build_executable(BuildRequest {
        config: &bad_cfg,
        base_dir: &work,
        stub_exe_path: &stub,
        output_exe_path: &work.join("should_fail.exe"),
        secrets: BuildSecrets::default(),
    });
    assert!(bad_res.is_err(), "Expected arch mismatch error");

    // 2. Verify LF-only .bat with goto :target works properly
    let lf_script = "\u{FEFF}@echo off\ngoto :jump_target\necho SHOULD_NOT_PRINT\n:jump_target\necho JUMP_OK\nexit /b 9\n";
    let mut cfg = ProjectConfig::default();
    cfg.project.name = "LfGotoTest".to_string();
    cfg.project.inline_script = Some(lf_script.to_string());
    cfg.build.utf8_mode = true;

    let out_exe = work.join("lf_goto.exe");
    build_executable(BuildRequest {
        config: &cfg,
        base_dir: &work,
        stub_exe_path: &stub,
        output_exe_path: &out_exe,
        secrets: BuildSecrets::default(),
    })
    .expect("build lf goto exe");

    let output = Command::new(&out_exe).output().expect("run lf_goto.exe");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(9), "stdout:\n{stdout}");
    assert!(stdout.contains("JUMP_OK"), "stdout:\n{stdout}");
    assert!(!stdout.contains("SHOULD_NOT_PRINT"), "stdout:\n{stdout}");

    let _ = std::fs::remove_dir_all(&work);
}
