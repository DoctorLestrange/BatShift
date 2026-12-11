use crate::config::ProjectConfig;
use crate::error::{BatShiftError, Result};
use crate::icon::prepare_icon_resources_from_path;
use crate::manifest::generate_manifest;
use crate::payload::{
    pack_payload, sanitize_relative_path, EmbeddedAssetData, PackOptions, PayloadArchive,
    PayloadMetadata,
};
use crate::pe::{inject_resources, stub_matches_arch, ResourceInjectionBundle};
use crate::signing::sign_executable;
use crate::types::{EncryptionMode, ScriptType};
use crate::version::build_version_info;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Clone, Default)]
pub struct BuildSecrets {
    pub payload_password: Option<String>,
    pub pfx_password: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BuildRequest<'a> {
    pub config: &'a ProjectConfig,
    pub base_dir: &'a Path,
    pub stub_exe_path: &'a Path,
    pub output_exe_path: &'a Path,
    pub secrets: BuildSecrets,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildOutput {
    pub output_path: String,
    pub final_exe_size: u64,
    pub raw_archive_size: u64,
    pub packed_payload_size: u64,
    pub embedded_file_count: usize,
    pub signed: bool,
    pub signing_note: Option<String>,
    pub elapsed_ms: u64,
}

struct StagingCleanupGuard(Option<PathBuf>);

impl Drop for StagingCleanupGuard {
    fn drop(&mut self) {
        if let Some(ref p) = self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Normalizes lone LF (`\n`) to CRLF (`\r\n`) and strips UTF-8 BOM for Batch scripts
/// so `cmd.exe` `goto :label` and line-1 directives behave reliably.
pub fn normalize_batch_bytes(bytes: &[u8]) -> Vec<u8> {
    let stripped = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let mut out = Vec::with_capacity(stripped.len() + stripped.len() / 16);
    let mut prev_cr = false;
    for &b in stripped {
        if b == b'\n' && !prev_cr {
            out.push(b'\r');
        }
        out.push(b);
        prev_cr = b == b'\r';
    }
    out
}

/// Executes the complete BatShift build pipeline:
/// 1. Validates stub architecture, signing preconditions, main script, & embedded files
/// 2. Packs, compresses (Zstd), and optionally encrypts (AES-256-GCM) payload
/// 3. Copies the target stub binary to a staging file
/// 4. Injects `BATSHIFT_PAYLOAD`, `RT_MANIFEST`, `RT_VERSION`, and optional `RT_GROUP_ICON`/`RT_ICON`
/// 5. Atomically moves staging file to `output_exe_path` and optionally Authenticode-signs it
pub fn build_executable(req: BuildRequest<'_>) -> Result<BuildOutput> {
    let started = Instant::now();
    let cfg = req.config;

    if !req.stub_exe_path.is_file() {
        return Err(BatShiftError::Config(format!(
            "Stub executable not found at {}",
            req.stub_exe_path.display()
        )));
    }
    if !stub_matches_arch(req.stub_exe_path, cfg.build.architecture) {
        return Err(BatShiftError::Config(format!(
            "Stub '{}' does not match target architecture {}",
            req.stub_exe_path.display(),
            cfg.build.architecture.display_name()
        )));
    }
    if cfg.signing.enabled && cfg.signing.pfx_path.is_none() {
        return Err(BatShiftError::Signing(
            "Code signing is enabled, but no .pfx certificate path is configured".to_string(),
        ));
    }

    // 1. Resolve script bytes & script filename
    let (script_name, raw_script_bytes) = if let Some(ref script_path) = cfg.project.script {
        let resolved = ProjectConfig::resolve_path(req.base_dir, script_path);
        if !resolved.is_file() {
            return Err(BatShiftError::Config(format!(
                "Script file not found: {}",
                resolved.display()
            )));
        }
        let name = resolved
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("main.{}", cfg.project.script_type.default_extension()));
        let bytes = std::fs::read(&resolved)?;
        (name, bytes)
    } else if let Some(ref inline) = cfg.project.inline_script {
        let name = format!("main.{}", cfg.project.script_type.default_extension());
        (name, inline.as_bytes().to_vec())
    } else {
        return Err(BatShiftError::Config(
            "Project has neither a script file path nor inline script content".to_string(),
        ));
    };

    let script_bytes = match cfg.project.script_type {
        ScriptType::Batch => normalize_batch_bytes(&raw_script_bytes),
        ScriptType::PowerShell => raw_script_bytes,
    };

    // 2. Load embedded files
    let mut embedded_assets = Vec::with_capacity(cfg.embedded_files.len());
    for entry in &cfg.embedded_files {
        let resolved_src = ProjectConfig::resolve_path(req.base_dir, &entry.source);
        if !resolved_src.is_file() {
            return Err(BatShiftError::Config(format!(
                "Embedded file not found: {}",
                resolved_src.display()
            )));
        }
        let rel = sanitize_relative_path(&entry.target)?;
        let data = std::fs::read(&resolved_src)?;
        embedded_assets.push(EmbeddedAssetData {
            relative_path: rel,
            data,
        });
    }

    let project_name = if cfg.project.name.trim().is_empty() {
        "BatShiftApp".to_string()
    } else {
        cfg.project.name.trim().to_string()
    };

    let archive = PayloadArchive {
        metadata: PayloadMetadata {
            batshift_version: env!("CARGO_PKG_VERSION").to_string(),
            project_name: project_name.clone(),
            script_name,
            script_type: cfg.project.script_type,
            execution_mode: cfg.build.execution_mode,
            working_dir: cfg.build.working_dir,
            utf8_mode: cfg.build.utf8_mode,
            pwsh: cfg.build.pwsh,
            files: Vec::new(),
        },
        script_bytes,
        files: embedded_assets,
    };

    let raw_archive_size = archive.encode_raw()?.len() as u64;

    let (encrypt, password) = match cfg.security.encryption_mode {
        EncryptionMode::None => (false, None),
        EncryptionMode::ObfuscatedKey => (true, None),
        EncryptionMode::Password => {
            let pw = req
                .secrets
                .payload_password
                .as_deref()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    BatShiftError::Config(
                        "Password encryption is enabled, but no encryption password was provided"
                            .to_string(),
                    )
                })?;
            (true, Some(pw))
        }
    };

    let payload_blob = pack_payload(
        &archive,
        PackOptions {
            compression_level: cfg.build.compression_level,
            encrypt,
            password,
        },
    )?;
    let packed_payload_size = payload_blob.len() as u64;

    // 3. Prepare manifest, version info, and optional icon
    let app_name = if !cfg.identity.product_name.trim().is_empty() {
        cfg.identity.product_name.trim()
    } else {
        &project_name
    };
    let manifest_xml = generate_manifest(app_name, cfg.build.uac_level);

    let mut identity = cfg.identity.clone();
    if identity.original_filename.trim().is_empty() {
        if let Some(fname) = req.output_exe_path.file_name().and_then(|s| s.to_str()) {
            identity.original_filename = fname.to_string();
        }
    }
    let version_info = build_version_info(&identity);

    let icon_resources = if let Some(ref icon_path) = cfg.identity.icon {
        let resolved_icon = ProjectConfig::resolve_path(req.base_dir, icon_path);
        if !resolved_icon.is_file() {
            return Err(BatShiftError::Icon(format!(
                "Icon file not found: {}",
                resolved_icon.display()
            )));
        }
        Some(prepare_icon_resources_from_path(&resolved_icon)?)
    } else {
        None
    };

    // 4. Copy stub to staging file, inject PE resources, then move atomically to final output path
    if let Some(parent) = req.output_exe_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let staging_path = temp_staging_path(req.output_exe_path);
    std::fs::copy(req.stub_exe_path, &staging_path)?;
    let mut staging_guard = StagingCleanupGuard(Some(staging_path.clone()));

    inject_resources(
        &staging_path,
        ResourceInjectionBundle {
            payload_blob: &payload_blob,
            manifest_xml: &manifest_xml,
            version_info: &version_info,
            icon: icon_resources.as_ref(),
        },
    )?;

    rename_with_retry(&staging_path, req.output_exe_path)?;
    staging_guard.0 = None;

    // 5. Optional Authenticode signing
    let mut signed = false;
    let mut signing_note = None;
    if cfg.signing.enabled {
        let note = sign_executable(
            req.output_exe_path,
            &cfg.signing,
            req.secrets.pfx_password.as_deref(),
            Some(req.base_dir),
        )?;
        signed = true;
        signing_note = Some(note);
    }

    let final_exe_size = std::fs::metadata(req.output_exe_path)?.len();

    Ok(BuildOutput {
        output_path: req.output_exe_path.display().to_string(),
        final_exe_size,
        raw_archive_size,
        packed_payload_size,
        embedded_file_count: archive.files.len(),
        signed,
        signing_note,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

fn rename_with_retry(src: &Path, dst: &Path) -> Result<()> {
    let mut last_err = None;
    for attempt in 0..5 {
        match std::fs::rename(src, dst) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt < 4 {
                    std::thread::sleep(std::time::Duration::from_millis(40));
                }
            }
        }
    }
    Err(BatShiftError::Io(last_err.unwrap()))
}

fn temp_staging_path(output: &Path) -> PathBuf {
    let pid = std::process::id();
    let rnd: u32 = rand::random();
    let file_name = output
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("batshift_out.exe");
    output.with_file_name(format!(".{file_name}.{pid}.{rnd:08x}.tmp"))
}
