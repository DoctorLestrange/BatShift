use crate::error::{BatShiftError, Result};
use crate::types::{
    Architecture, EncryptionMode, ExecutionMode, ScriptType, UacLevel, WorkingDirMode,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectSection {
    pub name: String,
    #[serde(default)]
    pub script: Option<PathBuf>,
    #[serde(default)]
    pub inline_script: Option<String>,
    #[serde(default)]
    pub script_type: ScriptType,
}

impl Default for ProjectSection {
    fn default() -> Self {
        Self {
            name: "New Project".to_string(),
            script: None,
            inline_script: Some("@echo off\r\necho Hello from BatShift!\r\n".to_string()),
            script_type: ScriptType::Batch,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BuildSection {
    #[serde(default)]
    pub execution_mode: ExecutionMode,
    #[serde(default)]
    pub architecture: Architecture,
    #[serde(default)]
    pub uac_level: UacLevel,
    #[serde(default)]
    pub working_dir: WorkingDirMode,
    #[serde(default = "default_true")]
    pub utf8_mode: bool,
    #[serde(default)]
    pub pwsh: bool,
    #[serde(default = "default_compression_level")]
    pub compression_level: i32,
    #[serde(default)]
    pub output: Option<PathBuf>,
}

fn default_true() -> bool {
    true
}

fn default_compression_level() -> i32 {
    11
}

impl Default for BuildSection {
    fn default() -> Self {
        Self {
            execution_mode: ExecutionMode::Console,
            architecture: Architecture::X64,
            uac_level: UacLevel::AsInvoker,
            working_dir: WorkingDirMode::Caller,
            utf8_mode: true,
            pwsh: false,
            compression_level: 11,
            output: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmbeddedFileEntry {
    pub source: PathBuf,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct IdentitySection {
    #[serde(default)]
    pub icon: Option<PathBuf>,
    #[serde(default = "default_version")]
    pub file_version: String,
    #[serde(default = "default_version")]
    pub product_version: String,
    #[serde(default)]
    pub product_name: String,
    #[serde(default)]
    pub company_name: String,
    #[serde(default)]
    pub file_description: String,
    #[serde(default)]
    pub legal_copyright: String,
    #[serde(default)]
    pub original_filename: String,
}

fn default_version() -> String {
    "1.0.0.0".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct SecuritySection {
    #[serde(default)]
    pub encryption_mode: EncryptionMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SigningSection {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub pfx_path: Option<PathBuf>,
    #[serde(default = "default_timestamp_url")]
    pub timestamp_url: String,
    #[serde(default)]
    pub signtool_path: Option<PathBuf>,
}

fn default_timestamp_url() -> String {
    "http://timestamp.digicert.com".to_string()
}

impl Default for SigningSection {
    fn default() -> Self {
        Self {
            enabled: false,
            pfx_path: None,
            timestamp_url: default_timestamp_url(),
            signtool_path: None,
        }
    }
}

/// Complete `batshift.toml` project configuration.
/// Passwords (encryption or `.pfx` signing) are never stored in this struct or serialized to disk.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ProjectConfig {
    #[serde(default)]
    pub project: ProjectSection,
    #[serde(default)]
    pub build: BuildSection,
    #[serde(default)]
    pub embedded_files: Vec<EmbeddedFileEntry>,
    #[serde(default)]
    pub identity: IdentitySection,
    #[serde(default)]
    pub security: SecuritySection,
    #[serde(default)]
    pub signing: SigningSection,
}

impl ProjectConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        toml::from_str(&content)
            .map_err(|e| BatShiftError::Config(format!("Failed to parse {}: {e}", path.display())))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let content = toml::to_string_pretty(self)
            .map_err(|e| BatShiftError::Config(format!("Failed to serialize config: {e}")))?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Resolves a possibly relative path against `base_dir`.
    pub fn resolve_path(base_dir: &Path, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            base_dir.join(path)
        }
    }
}
