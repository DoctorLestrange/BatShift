use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScriptType {
    #[default]
    Batch,
    PowerShell,
}

impl ScriptType {
    pub fn default_extension(&self) -> &'static str {
        match self {
            ScriptType::Batch => "bat",
            ScriptType::PowerShell => "ps1",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    #[default]
    Console,
    Gui,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Architecture {
    #[default]
    X64,
    X86,
    Arm64,
}

impl Architecture {
    pub fn target_triple(&self) -> &'static str {
        match self {
            Architecture::X64 => "x86_64-pc-windows-msvc",
            Architecture::X86 => "i686-pc-windows-msvc",
            Architecture::Arm64 => "aarch64-pc-windows-msvc",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Architecture::X64 => "x64",
            Architecture::X86 => "x86",
            Architecture::Arm64 => "ARM64",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UacLevel {
    #[default]
    AsInvoker,
    RequireAdministrator,
}

impl UacLevel {
    pub fn manifest_value(&self) -> &'static str {
        match self {
            UacLevel::AsInvoker => "asInvoker",
            UacLevel::RequireAdministrator => "requireAdministrator",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WorkingDirMode {
    #[default]
    Caller,
    TempDir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EncryptionMode {
    #[default]
    None,
    ObfuscatedKey,
    Password,
}
