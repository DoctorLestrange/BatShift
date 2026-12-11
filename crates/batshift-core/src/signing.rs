use crate::config::SigningSection;
use crate::error::{BatShiftError, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Locates `signtool.exe` from an explicit path, `PATH`, or Windows Kits 10/8.1 directories.
pub fn locate_signtool(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        if p.is_file() {
            return Some(p.to_path_buf());
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("signtool.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let kits_roots = [
        Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin"),
        Path::new(r"C:\Program Files\Windows Kits\10\bin"),
        Path::new(r"C:\Program Files (x86)\Windows Kits\8.1\bin"),
    ];

    for root in kits_roots {
        if !root.is_dir() {
            continue;
        }
        let mut versions: Vec<PathBuf> = std::fs::read_dir(root)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        versions.reverse();

        for ver_dir in versions {
            for arch in ["x64", "x86", "arm64"] {
                let candidate = ver_dir.join(arch).join("signtool.exe");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        let direct = root.join("x64").join("signtool.exe");
        if direct.is_file() {
            return Some(direct);
        }
    }

    None
}

/// Signs `exe_path` using `signtool.exe` with SHA-256 and RFC 3161 timestamping.
pub fn sign_executable(
    exe_path: &Path,
    signing: &SigningSection,
    pfx_password: Option<&str>,
    base_dir: Option<&Path>,
) -> Result<String> {
    let pfx_raw = signing
        .pfx_path
        .as_ref()
        .ok_or_else(|| BatShiftError::Signing("No .pfx certificate path configured".to_string()))?;

    let pfx_path = match base_dir {
        Some(dir) if !pfx_raw.is_absolute() => dir.join(pfx_raw),
        _ => pfx_raw.to_path_buf(),
    };
    if !pfx_path.is_file() {
        return Err(BatShiftError::Signing(format!(
            "Certificate file not found: {}",
            pfx_path.display()
        )));
    }

    let signtool_explicit = signing.signtool_path.as_ref().map(|p| match base_dir {
        Some(dir) if !p.is_absolute() => dir.join(p),
        _ => p.to_path_buf(),
    });
    let signtool = locate_signtool(signtool_explicit.as_deref()).ok_or_else(|| {
        BatShiftError::Signing(
            "Could not locate signtool.exe. Install Windows SDK or set custom signtool path."
                .to_string(),
        )
    })?;

    let timestamp_url = if signing.timestamp_url.trim().is_empty() {
        "http://timestamp.digicert.com"
    } else {
        signing.timestamp_url.trim()
    };

    let mut cmd = Command::new(&signtool);
    cmd.arg("sign")
        .arg("/fd")
        .arg("SHA256")
        .arg("/f")
        .arg(&pfx_path);

    if let Some(pw) = pfx_password {
        if !pw.is_empty() {
            cmd.arg("/p").arg(pw);
        }
    }

    cmd.arg("/tr")
        .arg(timestamp_url)
        .arg("/td")
        .arg("SHA256")
        .arg(exe_path);

    let output = cmd.output().map_err(|e| {
        BatShiftError::Signing(format!("Failed to launch {}: {e}", signtool.display()))
    })?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() {
        return Err(BatShiftError::Signing(format!(
            "signtool.exe failed (exit {:?}): {} {}",
            output.status.code(),
            stdout,
            stderr
        )));
    }

    Ok(format!("Signed via {}: {}", signtool.display(), stdout))
}
