use anyhow::Context;
use base64::Engine;
use batshift_core::builder::normalize_batch_bytes;
use batshift_core::config::{
    BuildSection, EmbeddedFileEntry, IdentitySection, ProjectConfig, ProjectSection,
    SecuritySection, SigningSection,
};
use batshift_core::icon::prepare_icon_resources_from_path;
use batshift_core::pe::stub_matches_arch;
use batshift_core::signing::locate_signtool;
use batshift_core::{
    build_executable, sanitize_relative_path, Architecture, BuildOutput, BuildRequest,
    BuildSecrets, EncryptionMode, ExecutionMode, ScriptType, UacLevel, WorkingDirMode,
};
use ico::IconDir;
use image::ImageFormat;
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::Mutex;

#[derive(Default)]
pub struct AppState {
    pub active_test_pid: Arc<Mutex<Option<u32>>>,
    pub mica_applied: Arc<Mutex<bool>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub signtool_path: Option<String>,
    pub stubs_ready: bool,
    pub available_architectures: Vec<Architecture>,
    pub mica_applied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedFileDto {
    pub source: String,
    pub target: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDto {
    pub name: String,
    pub script_path: Option<String>,
    pub script_content: String,
    pub script_type: ScriptType,
    pub execution_mode: ExecutionMode,
    pub architecture: Architecture,
    pub uac_level: UacLevel,
    pub working_dir: WorkingDirMode,
    pub utf8_mode: bool,
    pub pwsh: bool,
    pub compression_level: i32,
    pub output_path: Option<String>,
    pub embedded_files: Vec<EmbeddedFileDto>,
    pub icon_path: Option<String>,
    pub file_version: String,
    pub product_version: String,
    pub product_name: String,
    pub company_name: String,
    pub file_description: String,
    pub legal_copyright: String,
    pub original_filename: String,
    pub encryption_mode: EncryptionMode,
    pub signing_enabled: bool,
    pub pfx_path: Option<String>,
    pub timestamp_url: String,
    pub signtool_path: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedProjectResponse {
    pub project_file_path: String,
    pub project: ProjectDto,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildExePayload {
    pub project: ProjectDto,
    pub project_file_path: Option<String>,
    pub output_path: String,
    pub payload_password: Option<String>,
    pub pfx_password: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildLogEvent {
    pub level: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconPreviewResult {
    pub data_url_16: String,
    pub data_url_32: String,
    pub data_url_64: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMetaResult {
    pub path: String,
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestRunPayload {
    pub script_content: String,
    pub script_type: ScriptType,
    pub working_dir: WorkingDirMode,
    pub utf8_mode: bool,
    pub pwsh: bool,
    pub embedded_files: Vec<EmbeddedFileDto>,
    pub base_dir: Option<String>,
    pub args: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestRunOutputEvent {
    pub stream: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestRunExitEvent {
    pub exit_code: i32,
    pub error: Option<String>,
}

fn stub_filename(mode: ExecutionMode) -> &'static str {
    match mode {
        ExecutionMode::Console => "batshift-stub-console.exe",
        ExecutionMode::Gui => "batshift-stub-gui.exe",
    }
}

const EMBEDDED_STUB_X64_CONSOLE: &[u8] = include_bytes!(concat!(
    env!("BATSHIFT_STUBS_DIR"),
    "/batshift-stub-console.exe"
));
const EMBEDDED_STUB_X64_GUI: &[u8] = include_bytes!(concat!(
    env!("BATSHIFT_STUBS_DIR"),
    "/batshift-stub-gui.exe"
));

fn ensure_embedded_x64_stub(app: &AppHandle, mode: ExecutionMode) -> Option<PathBuf> {
    let fname = stub_filename(mode);
    let bytes = match mode {
        ExecutionMode::Console => EMBEDDED_STUB_X64_CONSOLE,
        ExecutionMode::Gui => EMBEDDED_STUB_X64_GUI,
    };
    let base = app
        .path()
        .app_local_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("BatShift"));
    let target_dir = base
        .join("stubs")
        .join(env!("CARGO_PKG_VERSION"))
        .join(Architecture::X64.target_triple());
    let dest = target_dir.join(fname);

    let needs_write = match std::fs::metadata(&dest) {
        Ok(meta) => meta.len() != bytes.len() as u64,
        Err(_) => true,
    };
    if needs_write {
        if std::fs::create_dir_all(&target_dir).is_err() {
            return None;
        }
        if std::fs::write(&dest, bytes).is_err() {
            return None;
        }
    }
    if dest.is_file() && stub_matches_arch(&dest, Architecture::X64) {
        Some(dest)
    } else {
        None
    }
}

fn locate_stub_for_tauri(
    app: &AppHandle,
    mode: ExecutionMode,
    arch: Architecture,
) -> Result<PathBuf, String> {
    let fname = stub_filename(mode);
    let mut candidates = Vec::new();

    if let Ok(res_dir) = app.path().resource_dir() {
        candidates.push(res_dir.join("stubs").join(arch.target_triple()).join(fname));
        candidates.push(res_dir.join("stubs").join(fname));
        candidates.push(res_dir.join(fname));
    }

    if let Some(env_dir) = option_env!("BATSHIFT_STUBS_DIR") {
        let p = PathBuf::from(env_dir);
        candidates.push(p.join(arch.target_triple()).join(fname));
        candidates.push(p.join(fname));
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("stubs").join(arch.target_triple()).join(fname));
            candidates.push(parent.join("stubs").join(fname));
            let mut cur = Some(parent);
            for _ in 0..5 {
                if let Some(d) = cur {
                    candidates.push(
                        d.join("src-tauri")
                            .join("stubs")
                            .join(arch.target_triple())
                            .join(fname),
                    );
                    candidates.push(d.join("src-tauri").join("stubs").join(fname));
                    candidates.push(d.join("target").join(arch.target_triple()).join("release").join(fname));
                    candidates.push(d.join("target").join("release").join(fname));
                    cur = d.parent();
                }
            }
        }
    }

    for c in &candidates {
        if c.is_file() && stub_matches_arch(c, arch) {
            return Ok(c.clone());
        }
    }

    if arch == Architecture::X64 {
        if let Some(extracted) = ensure_embedded_x64_stub(app, mode) {
            return Ok(extracted);
        }
    }

    Err(format!(
        "Stub executable '{fname}' for {} could not be found. Install target `{}` and build with `cargo build --release --target {} -p batshift-stub`.",
        arch.display_name(),
        arch.target_triple(),
        arch.target_triple()
    ))
}

fn dto_to_config(dto: &ProjectDto, store_inline_if_no_path: bool) -> ProjectConfig {
    let script_path = dto
        .script_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    let inline_script = if script_path.is_some() && !store_inline_if_no_path {
        None
    } else if script_path.is_none() {
        Some(dto.script_content.clone())
    } else {
        None
    };

    ProjectConfig {
        project: ProjectSection {
            name: dto.name.clone(),
            script: script_path,
            inline_script,
            script_type: dto.script_type,
        },
        build: BuildSection {
            execution_mode: dto.execution_mode,
            architecture: dto.architecture,
            uac_level: dto.uac_level,
            working_dir: dto.working_dir,
            utf8_mode: dto.utf8_mode,
            pwsh: dto.pwsh,
            compression_level: dto.compression_level,
            output: dto
                .output_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
        },
        embedded_files: dto
            .embedded_files
            .iter()
            .map(|e| EmbeddedFileEntry {
                source: PathBuf::from(&e.source),
                target: e.target.clone(),
            })
            .collect(),
        identity: IdentitySection {
            icon: dto
                .icon_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            file_version: dto.file_version.clone(),
            product_version: dto.product_version.clone(),
            product_name: dto.product_name.clone(),
            company_name: dto.company_name.clone(),
            file_description: dto.file_description.clone(),
            legal_copyright: dto.legal_copyright.clone(),
            original_filename: dto.original_filename.clone(),
        },
        security: SecuritySection {
            encryption_mode: dto.encryption_mode,
        },
        signing: SigningSection {
            enabled: dto.signing_enabled,
            pfx_path: dto
                .pfx_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            timestamp_url: dto.timestamp_url.clone(),
            signtool_path: dto
                .signtool_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
        },
    }
}

#[tauri::command]
pub async fn get_app_info(app: AppHandle, state: State<'_, AppState>) -> Result<AppInfo, String> {
    let mut available_architectures = Vec::new();
    for arch in [Architecture::X64, Architecture::X86, Architecture::Arm64] {
        if locate_stub_for_tauri(&app, ExecutionMode::Console, arch).is_ok()
            && locate_stub_for_tauri(&app, ExecutionMode::Gui, arch).is_ok()
        {
            available_architectures.push(arch);
        }
    }
    let stubs_ready = !available_architectures.is_empty();
    let signtool_path = locate_signtool(None).map(|p| p.display().to_string());
    let mica_applied = *state.mica_applied.lock().await;

    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        signtool_path,
        stubs_ready,
        available_architectures,
        mica_applied,
    })
}

#[tauri::command]
pub async fn load_project(path: String) -> Result<LoadedProjectResponse, String> {
    let cfg_path = PathBuf::from(&path);
    let base_dir = cfg_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let cfg = ProjectConfig::load(&cfg_path).map_err(|e| e.to_string())?;

    let script_content = if let Some(ref rel_script) = cfg.project.script {
        let resolved = ProjectConfig::resolve_path(&base_dir, rel_script);
        std::fs::read_to_string(&resolved).map_err(|e| {
            format!(
                "Failed to read script '{}': {e}",
                resolved.display()
            )
        })?
    } else {
        cfg.project.inline_script.clone().unwrap_or_default()
    };

    let embedded_files = cfg
        .embedded_files
        .iter()
        .map(|entry| {
            let resolved = ProjectConfig::resolve_path(&base_dir, &entry.source);
            let size = std::fs::metadata(&resolved).map(|m| m.len()).unwrap_or(0);
            EmbeddedFileDto {
                source: resolved.display().to_string(),
                target: entry.target.clone(),
                size,
            }
        })
        .collect();

    let icon_path = cfg
        .identity
        .icon
        .as_ref()
        .map(|p| ProjectConfig::resolve_path(&base_dir, p).display().to_string());
    let pfx_path = cfg
        .signing
        .pfx_path
        .as_ref()
        .map(|p| ProjectConfig::resolve_path(&base_dir, p).display().to_string());
    let signtool_path = cfg
        .signing
        .signtool_path
        .as_ref()
        .map(|p| ProjectConfig::resolve_path(&base_dir, p).display().to_string());
    let output_path = cfg
        .build
        .output
        .as_ref()
        .map(|p| ProjectConfig::resolve_path(&base_dir, p).display().to_string());

    Ok(LoadedProjectResponse {
        project_file_path: cfg_path.display().to_string(),
        project: ProjectDto {
            name: cfg.project.name,
            script_path: cfg
                .project
                .script
                .map(|p| ProjectConfig::resolve_path(&base_dir, &p).display().to_string()),
            script_content,
            script_type: cfg.project.script_type,
            execution_mode: cfg.build.execution_mode,
            architecture: cfg.build.architecture,
            uac_level: cfg.build.uac_level,
            working_dir: cfg.build.working_dir,
            utf8_mode: cfg.build.utf8_mode,
            pwsh: cfg.build.pwsh,
            compression_level: cfg.build.compression_level,
            output_path,
            embedded_files,
            icon_path,
            file_version: cfg.identity.file_version,
            product_version: cfg.identity.product_version,
            product_name: cfg.identity.product_name,
            company_name: cfg.identity.company_name,
            file_description: cfg.identity.file_description,
            legal_copyright: cfg.identity.legal_copyright,
            original_filename: cfg.identity.original_filename,
            encryption_mode: cfg.security.encryption_mode,
            signing_enabled: cfg.signing.enabled,
            pfx_path,
            timestamp_url: cfg.signing.timestamp_url,
            signtool_path,
        },
    })
}

#[tauri::command]
pub async fn save_project(path: String, project: ProjectDto) -> Result<String, String> {
    let cfg_path = PathBuf::from(&path);
    let base_dir = cfg_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();

    // If linked to a script file, write the script file as well.
    if let Some(ref sp) = project.script_path {
        if !sp.trim().is_empty() {
            let resolved = ProjectConfig::resolve_path(&base_dir, Path::new(sp));
            if let Some(parent) = resolved.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(&resolved, project.script_content.as_bytes())
                .map_err(|e| format!("Failed to save script file {}: {e}", resolved.display()))?;
        }
    }

    let cfg = dto_to_config(&project, false);
    cfg.save(&cfg_path).map_err(|e| e.to_string())?;
    Ok(cfg_path.display().to_string())
}

#[tauri::command]
pub async fn read_script_file(path: String) -> Result<(String, ScriptType), String> {
    let p = PathBuf::from(&path);
    let content = std::fs::read_to_string(&p)
        .map_err(|e| format!("Failed to read script {}: {e}", p.display()))?;
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let script_type = if ext == "ps1" {
        ScriptType::PowerShell
    } else {
        ScriptType::Batch
    };
    Ok((content, script_type))
}

#[tauri::command]
pub async fn get_file_metadata(path: String) -> Result<FileMetaResult, String> {
    let p = PathBuf::from(&path);
    let meta = std::fs::metadata(&p)
        .map_err(|e| format!("Failed to inspect file {}: {e}", p.display()))?;
    if !meta.is_file() {
        return Err(format!("Path is not a regular file: {}", p.display()));
    }
    let name = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("asset.bin")
        .to_string();
    Ok(FileMetaResult {
        path: p.display().to_string(),
        name,
        size: meta.len(),
    })
}

#[tauri::command]
pub async fn inspect_icon_preview(path: String) -> Result<IconPreviewResult, String> {
    tokio::task::spawn_blocking(move || {
        let p = PathBuf::from(&path);
        let pe_icon = prepare_icon_resources_from_path(&p).map_err(|e| e.to_string())?;
        let icon_dir = IconDir::read(Cursor::new(&pe_icon.ico_bytes))
            .map_err(|e| format!("Failed to parse generated ICO preview: {e}"))?;

        let encode_size = |target_size: u32| -> Result<String, String> {
            let entry = icon_dir
                .entries()
                .iter()
                .find(|e| e.width() == target_size && e.height() == target_size)
                .or_else(|| icon_dir.entries().last())
                .ok_or_else(|| "ICO preview has no entries".to_string())?;
            let decoded = entry
                .decode()
                .map_err(|e| format!("Failed to decode ICO frame: {e}"))?;
            let rgba = image::RgbaImage::from_raw(
                decoded.width(),
                decoded.height(),
                decoded.rgba_data().to_vec(),
            )
            .ok_or_else(|| "Invalid RGBA buffer".to_string())?;
            let resized = image::DynamicImage::ImageRgba8(rgba).resize(
                target_size,
                target_size,
                image::imageops::FilterType::Lanczos3,
            );
            let mut png = Cursor::new(Vec::new());
            resized
                .write_to(&mut png, ImageFormat::Png)
                .map_err(|e| format!("Failed to encode PNG preview: {e}"))?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(png.into_inner());
            Ok(format!("data:image/png;base64,{b64}"))
        };

        Ok(IconPreviewResult {
            data_url_16: encode_size(16)?,
            data_url_32: encode_size(32)?,
            data_url_64: encode_size(64)?,
        })
    })
    .await
    .map_err(|e| format!("Icon preview task failed: {e}"))?
}

fn emit_log(app: &AppHandle, level: &str, message: impl Into<String>) {
    let _ = app.emit(
        "build-log",
        BuildLogEvent {
            level: level.to_string(),
            message: message.into(),
        },
    );
}

#[tauri::command]
pub async fn build_exe(app: AppHandle, payload: BuildExePayload) -> Result<BuildOutput, String> {
    let out_path = PathBuf::from(payload.output_path.trim());
    if payload.output_path.trim().is_empty() {
        return Err("Output executable path is required".to_string());
    }

    let base_dir = payload
        .project_file_path
        .as_deref()
        .and_then(|p| Path::new(p).parent())
        .map(PathBuf::from)
        .or_else(|| out_path.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));

    // Always build from the live editor content so unsaved edits in Monaco are compiled directly.
    let mut cfg = dto_to_config(&payload.project, true);
    cfg.project.script = None;
    cfg.project.inline_script = Some(payload.project.script_content.clone());

    let stub_path = locate_stub_for_tauri(&app, cfg.build.execution_mode, cfg.build.architecture)?;

    emit_log(
        &app,
        "info",
        format!(
            "Starting build: {} ({:?}, {}, Zstd level {})",
            out_path.display(),
            cfg.build.execution_mode,
            cfg.build.architecture.display_name(),
            cfg.build.compression_level
        ),
    );
    emit_log(&app, "info", format!("Using stub: {}", stub_path.display()));
    if !cfg.embedded_files.is_empty() {
        emit_log(
            &app,
            "info",
            format!("Packaging {} embedded file(s)...", cfg.embedded_files.len()),
        );
    }

    let app_clone = app.clone();
    let res = tokio::task::spawn_blocking(move || {
        build_executable(BuildRequest {
            config: &cfg,
            base_dir: &base_dir,
            stub_exe_path: &stub_path,
            output_exe_path: &out_path,
            secrets: BuildSecrets {
                payload_password: payload.payload_password,
                pfx_password: payload.pfx_password,
            },
        })
    })
    .await
    .map_err(|e| format!("Build task panicked: {e}"))?;

    match res {
        Ok(report) => {
            emit_log(
                &app_clone,
                "success",
                format!(
                    "Build succeeded in {} ms -> {} ({} bytes, payload {} -> {} bytes)",
                    report.elapsed_ms,
                    report.output_path,
                    report.final_exe_size,
                    report.raw_archive_size,
                    report.packed_payload_size
                ),
            );
            if let Some(ref note) = report.signing_note {
                emit_log(&app_clone, "success", note.clone());
            }
            Ok(report)
        }
        Err(err) => {
            emit_log(&app_clone, "error", format!("Build failed: {err}"));
            Err(err.to_string())
        }
    }
}

#[tauri::command]
pub async fn open_in_explorer(path: String) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(format!("Path does not exist: {}", p.display()));
    }
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", p.display()))
        .spawn()
        .map_err(|e| format!("Failed to open Explorer: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return Err("Only HTTPS URLs are permitted".to_string());
    }
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide_url = HSTRING::from(trimmed);
    let res = unsafe {
        ShellExecuteW(
            HWND::default(),
            w!("open"),
            &wide_url,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(format!("Failed to open URL in browser (code {})", res.0 as isize));
    }
    Ok(())
}

#[tauri::command]
pub async fn stop_test_run(state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.active_test_pid.lock().await;
    if let Some(pid) = guard.take() {
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .creation_flags_win32_no_window()
            .output();
    }
    Ok(())
}

trait CommandNoWindowExt {
    fn creation_flags_win32_no_window(&mut self) -> &mut Self;
}

impl CommandNoWindowExt for std::process::Command {
    fn creation_flags_win32_no_window(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(0x08000000);
        self
    }
}

#[tauri::command]
pub async fn start_test_run(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: TestRunPayload,
) -> Result<(), String> {
    // Kill any previous test run first.
    {
        let mut guard = state.active_test_pid.lock().await;
        if let Some(old_pid) = guard.take() {
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/T", "/PID", &old_pid.to_string()])
                .creation_flags_win32_no_window()
                .output();
        }
    }

    let temp_dir = std::env::temp_dir().join(format!(
        "batshift_test_{}_{:08x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(1)
    ));
    std::fs::create_dir_all(&temp_dir)
        .map_err(|e| format!("Failed to create test temp dir: {e}"))?;

    let base_dir = payload
        .base_dir
        .as_deref()
        .and_then(|p| Path::new(p).parent())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    for item in &payload.embedded_files {
        let src = ProjectConfig::resolve_path(&base_dir, Path::new(&item.source));
        let rel = match sanitize_relative_path(&item.target) {
            Ok(r) => r,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&temp_dir);
                return Err(e.to_string());
            }
        };
        let dest = temp_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = dest.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                let _ = std::fs::remove_dir_all(&temp_dir);
                return Err(e.to_string());
            }
        }
        if let Err(e) = std::fs::copy(&src, &dest)
            .with_context(|| format!("Copy embedded test asset {}", src.display()))
        {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return Err(e.to_string());
        }
    }

    let script_name = match payload.script_type {
        ScriptType::Batch => "test_main.bat",
        ScriptType::PowerShell => "test_main.ps1",
    };
    let script_path = temp_dir.join(script_name);
    let write_res = if payload.script_type == ScriptType::Batch {
        let mut content = Vec::new();
        if payload.utf8_mode {
            content.extend_from_slice(
                b"@if exist \"%SystemRoot%\\System32\\chcp.com\" \"%SystemRoot%\\System32\\chcp.com\" 65001 >nul 2>nul & verify >nul\r\n",
            );
        }
        content.extend_from_slice(&normalize_batch_bytes(payload.script_content.as_bytes()));
        std::fs::write(&script_path, content)
    } else {
        let raw_script = payload.script_content.trim_start_matches('\u{FEFF}');
        std::fs::write(&script_path, raw_script)
    };
    if let Err(e) = write_res {
        let _ = std::fs::remove_dir_all(&temp_dir);
        return Err(e.to_string());
    }

    let args_trimmed = payload.args.trim();
    let mut cmd = match payload.script_type {
        ScriptType::Batch => {
            let mut c = Command::new("cmd.exe");
            let inner = if args_trimmed.is_empty() {
                format!("\"{}\"", script_path.display())
            } else {
                format!("\"{}\" {args_trimmed}", script_path.display())
            };
            c.raw_arg(format!("/d /s /c \"{inner}\""));
            c
        }
        ScriptType::PowerShell => {
            let exe = if payload.pwsh { "pwsh.exe" } else { "powershell.exe" };
            let mut c = Command::new(exe);
            c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]);
            c.arg(&script_path);
            if !args_trimmed.is_empty() {
                c.raw_arg(args_trimmed);
            }
            c
        }
    };

    if payload.working_dir == WorkingDirMode::TempDir {
        cmd.current_dir(&temp_dir);
    } else if base_dir.is_dir() {
        cmd.current_dir(&base_dir);
    }

    cmd.env("BATSHIFT_DIR", &temp_dir);
    if let Ok(cur_exe) = std::env::current_exe() {
        cmd.env("BATSHIFT_EXE", cur_exe);
    }

    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return Err(format!("Failed to spawn script host: {e}"));
        }
    };

    let pid = child.id();
    {
        let mut guard = state.active_test_pid.lock().await;
        *guard = pid;
    }

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let pid_store = state.active_test_pid.clone();

    tokio::spawn(async move {
        let app_out = app.clone();
        let out_task = tokio::spawn(async move {
            if let Some(s) = stdout {
                stream_lossy_lines(s, "stdout", &app_out).await;
            }
        });

        let app_err = app.clone();
        let err_task = tokio::spawn(async move {
            if let Some(s) = stderr {
                stream_lossy_lines(s, "stderr", &app_err).await;
            }
        });

        let wait_res = child.wait().await;
        let _ = tokio::join!(out_task, err_task);

        {
            let mut guard = pid_store.lock().await;
            *guard = None;
        }
        let _ = std::fs::remove_dir_all(&temp_dir);

        match wait_res {
            Ok(status) => {
                let _ = app.emit(
                    "test-run-exit",
                    TestRunExitEvent {
                        exit_code: status.code().unwrap_or(-1),
                        error: None,
                    },
                );
            }
            Err(e) => {
                let _ = app.emit(
                    "test-run-exit",
                    TestRunExitEvent {
                        exit_code: -1,
                        error: Some(e.to_string()),
                    },
                );
            }
        }
    });

    Ok(())
}

async fn stream_lossy_lines<R: tokio::io::AsyncRead + Unpin>(
    reader: R,
    stream: &str,
    app: &AppHandle,
) {
    let mut buf_reader = BufReader::new(reader);
    let mut buf = Vec::with_capacity(256);
    loop {
        buf.clear();
        match buf_reader.read_until(b'\n', &mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                while buf.last().is_some_and(|&b| b == b'\n' || b == b'\r') {
                    buf.pop();
                }
                let line = String::from_utf8_lossy(&buf).into_owned();
                let _ = app.emit(
                    "test-run-output",
                    TestRunOutputEvent {
                        stream: stream.to_string(),
                        line,
                    },
                );
            }
        }
    }
}
