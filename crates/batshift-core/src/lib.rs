pub mod error;
pub mod payload;
pub mod types;

#[cfg(feature = "builder")]
pub mod builder;
#[cfg(feature = "builder")]
pub mod config;
#[cfg(feature = "builder")]
pub mod icon;
#[cfg(feature = "builder")]
pub mod manifest;
#[cfg(feature = "builder")]
pub mod pe;
#[cfg(feature = "builder")]
pub mod signing;
#[cfg(feature = "builder")]
pub mod version;

pub use error::{BatShiftError, Result};
pub use payload::{
    inspect_payload_header, pack_payload, sanitize_relative_path, unpack_payload,
    ArchivedFileMeta, EmbeddedAssetData, PackOptions, PayloadArchive, PayloadHeader,
    PayloadMetadata, FLAG_COMPRESSED, FLAG_ENCRYPTED, FLAG_PASSWORD_PROTECTED,
    PAYLOAD_FORMAT_VERSION, PAYLOAD_HEADER_SIZE, PAYLOAD_MAGIC, PAYLOAD_RESOURCE_NAME,
};
pub use types::{
    Architecture, EncryptionMode, ExecutionMode, ScriptType, UacLevel, WorkingDirMode,
};

#[cfg(feature = "builder")]
pub use builder::{build_executable, BuildOutput, BuildRequest, BuildSecrets};
#[cfg(feature = "builder")]
pub use config::ProjectConfig;
#[cfg(feature = "builder")]
pub use pe::{inspect_executable, InspectReport};
