use crate::error::{BatShiftError, Result};
use crate::types::{ExecutionMode, ScriptType, WorkingDirMode};
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use hmac::Hmac;
use pbkdf2::pbkdf2;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const PAYLOAD_RESOURCE_NAME: &str = "BATSHIFT_PAYLOAD";
pub const PAYLOAD_MAGIC: [u8; 8] = *b"BTSHIFT\0";
pub const PAYLOAD_FORMAT_VERSION: u16 = 1;
pub const PAYLOAD_HEADER_SIZE: usize = 64;

pub const FLAG_COMPRESSED: u16 = 1 << 0;
pub const FLAG_ENCRYPTED: u16 = 1 << 1;
pub const FLAG_PASSWORD_PROTECTED: u16 = 1 << 2;

const PBKDF2_ITERATIONS: u32 = 100_000;

/// Fixed-size 64-byte header prepended to the `BATSHIFT_PAYLOAD` PE resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayloadHeader {
    pub magic: [u8; 8],
    pub format_version: u16,
    pub flags: u16,
    pub nonce: [u8; 12],
    pub salt: [u8; 32],
    pub payload_len: u64,
}

impl PayloadHeader {
    pub fn is_compressed(&self) -> bool {
        (self.flags & FLAG_COMPRESSED) != 0
    }

    pub fn is_encrypted(&self) -> bool {
        (self.flags & FLAG_ENCRYPTED) != 0
    }

    pub fn is_password_protected(&self) -> bool {
        (self.flags & FLAG_PASSWORD_PROTECTED) != 0
    }

    pub fn to_bytes(&self) -> [u8; PAYLOAD_HEADER_SIZE] {
        let mut buf = [0u8; PAYLOAD_HEADER_SIZE];
        buf[0..8].copy_from_slice(&self.magic);
        buf[8..10].copy_from_slice(&self.format_version.to_le_bytes());
        buf[10..12].copy_from_slice(&self.flags.to_le_bytes());
        buf[12..24].copy_from_slice(&self.nonce);
        buf[24..56].copy_from_slice(&self.salt);
        buf[56..64].copy_from_slice(&self.payload_len.to_le_bytes());
        buf
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        if data.len() < PAYLOAD_HEADER_SIZE {
            return Err(BatShiftError::PayloadFormat(format!(
                "Payload too small for header: {} bytes",
                data.len()
            )));
        }
        let magic: [u8; 8] = data[0..8].try_into().unwrap();
        if magic != PAYLOAD_MAGIC {
            return Err(BatShiftError::PayloadFormat(
                "Invalid BatShift payload magic".to_string(),
            ));
        }
        let format_version = u16::from_le_bytes(data[8..10].try_into().unwrap());
        if format_version != PAYLOAD_FORMAT_VERSION {
            return Err(BatShiftError::PayloadFormat(format!(
                "Unsupported payload format version: {format_version}"
            )));
        }
        let flags = u16::from_le_bytes(data[10..12].try_into().unwrap());
        let nonce: [u8; 12] = data[12..24].try_into().unwrap();
        let salt: [u8; 32] = data[24..56].try_into().unwrap();
        let payload_len = u64::from_le_bytes(data[56..64].try_into().unwrap());

        Ok(Self {
            magic,
            format_version,
            flags,
            nonce,
            salt,
            payload_len,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchivedFileMeta {
    pub relative_path: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PayloadMetadata {
    pub batshift_version: String,
    pub project_name: String,
    pub script_name: String,
    pub script_type: ScriptType,
    pub execution_mode: ExecutionMode,
    pub working_dir: WorkingDirMode,
    pub utf8_mode: bool,
    pub pwsh: bool,
    pub files: Vec<ArchivedFileMeta>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedAssetData {
    pub relative_path: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadArchive {
    pub metadata: PayloadMetadata,
    pub script_bytes: Vec<u8>,
    pub files: Vec<EmbeddedAssetData>,
}

#[derive(Debug, Clone, Copy)]
pub struct PackOptions<'a> {
    pub compression_level: i32,
    pub encrypt: bool,
    pub password: Option<&'a str>,
}

impl Default for PackOptions<'_> {
    fn default() -> Self {
        Self {
            compression_level: 11,
            encrypt: false,
            password: None,
        }
    }
}

/// Validates and normalizes a relative path inside `%BATSHIFT_DIR%` to prevent traversal.
pub fn sanitize_relative_path(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BatShiftError::PayloadFormat(
            "Embedded file target path cannot be empty".to_string(),
        ));
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.contains(':') {
        return Err(BatShiftError::PayloadFormat(format!(
            "Embedded file path must be relative: {raw}"
        )));
    }
    let mut normalized_parts = Vec::new();
    for part in trimmed.split(['/', '\\']) {
        match part {
            "" | "." => continue,
            ".." => {
                return Err(BatShiftError::PayloadFormat(format!(
                    "Embedded file path cannot contain '..': {raw}"
                )));
            }
            p => normalized_parts.push(p),
        }
    }
    if normalized_parts.is_empty() {
        return Err(BatShiftError::PayloadFormat(format!(
            "Invalid embedded file path: {raw}"
        )));
    }
    Ok(normalized_parts.join("/"))
}

fn derive_obfuscated_key(salt: &[u8; 32]) -> [u8; 32] {
    // Domain-separated key derivation using embedded shard constants + per-build random salt.
    const SHARD_A: [u8; 16] = [
        0x7b, 0x42, 0x91, 0x0e, 0x55, 0xc3, 0x19, 0x8a, 0xd4, 0x2f, 0x67, 0xb0, 0x3c, 0xe8, 0x11,
        0x9d,
    ];
    const SHARD_B: [u8; 16] = [
        0xa4, 0x18, 0x6f, 0xd2, 0x30, 0x89, 0x4c, 0xe1, 0x07, 0x5b, 0x93, 0x2a, 0xf6, 0x74, 0xc8,
        0x35,
    ];
    let mut hasher = Sha256::new();
    hasher.update(b"BatShift-ObfuscatedKey-v1");
    hasher.update(SHARD_A);
    hasher.update(salt);
    hasher.update(SHARD_B);
    hasher.finalize().into()
}

fn derive_password_key(password: &str, salt: &[u8; 32]) -> [u8; 32] {
    let mut key = [0u8; 32];
    pbkdf2::<Hmac<Sha256>>(password.as_bytes(), salt, PBKDF2_ITERATIONS, &mut key)
        .expect("HMAC-SHA256 PBKDF2 never fails");
    key
}

impl PayloadArchive {
    /// Serializes the archive into `[u32 meta_len][meta_json][u64 script_len][script][files...]`.
    pub fn encode_raw(&self) -> Result<Vec<u8>> {
        let mut metadata = self.metadata.clone();
        metadata.files.clear();

        let mut clean_files = Vec::with_capacity(self.files.len());
        for f in &self.files {
            let rel = sanitize_relative_path(&f.relative_path)?;
            metadata.files.push(ArchivedFileMeta {
                relative_path: rel,
                size: f.data.len() as u64,
            });
            clean_files.push(&f.data);
        }

        let meta_json = serde_json::to_vec(&metadata)?;
        let meta_len = u32::try_from(meta_json.len())
            .map_err(|_| BatShiftError::PayloadFormat("Metadata JSON too large".to_string()))?;
        let script_len = self.script_bytes.len() as u64;

        let total_files_len: usize = clean_files.iter().map(|d| d.len()).sum();
        let mut out =
            Vec::with_capacity(4 + meta_json.len() + 8 + self.script_bytes.len() + total_files_len);

        out.extend_from_slice(&meta_len.to_le_bytes());
        out.extend_from_slice(&meta_json);
        out.extend_from_slice(&script_len.to_le_bytes());
        out.extend_from_slice(&self.script_bytes);
        for data in clean_files {
            out.extend_from_slice(data);
        }
        Ok(out)
    }

    pub fn decode_raw(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < 12 {
            return Err(BatShiftError::PayloadFormat(
                "Archive buffer truncated".to_string(),
            ));
        }
        let meta_len = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
        let meta_end = 4usize
            .checked_add(meta_len)
            .ok_or_else(|| BatShiftError::PayloadFormat("Metadata length overflow".to_string()))?;
        if bytes.len() < meta_end + 8 {
            return Err(BatShiftError::PayloadFormat(
                "Archive buffer truncated before script length".to_string(),
            ));
        }
        let metadata: PayloadMetadata = serde_json::from_slice(&bytes[4..meta_end])?;
        let script_len = u64::from_le_bytes(bytes[meta_end..meta_end + 8].try_into().unwrap()) as usize;
        let script_start = meta_end + 8;
        let script_end = script_start
            .checked_add(script_len)
            .ok_or_else(|| BatShiftError::PayloadFormat("Script length overflow".to_string()))?;
        if bytes.len() < script_end {
            return Err(BatShiftError::PayloadFormat(
                "Archive buffer truncated inside script".to_string(),
            ));
        }
        let script_bytes = bytes[script_start..script_end].to_vec();

        let mut cursor = script_end;
        let mut files = Vec::with_capacity(metadata.files.len());
        for file_meta in &metadata.files {
            let rel = sanitize_relative_path(&file_meta.relative_path)?;
            let size = usize::try_from(file_meta.size)
                .map_err(|_| BatShiftError::PayloadFormat("File size overflow".to_string()))?;
            let end = cursor
                .checked_add(size)
                .ok_or_else(|| BatShiftError::PayloadFormat("File offset overflow".to_string()))?;
            if bytes.len() < end {
                return Err(BatShiftError::PayloadFormat(format!(
                    "Archive truncated inside file '{}'",
                    rel
                )));
            }
            files.push(EmbeddedAssetData {
                relative_path: rel,
                data: bytes[cursor..end].to_vec(),
            });
            cursor = end;
        }

        if cursor != bytes.len() {
            return Err(BatShiftError::PayloadFormat(format!(
                "Trailing bytes in archive: {} unexpected bytes",
                bytes.len() - cursor
            )));
        }

        Ok(Self {
            metadata,
            script_bytes,
            files,
        })
    }
}

/// Compresses and optionally encrypts `archive` into a complete `BATSHIFT_PAYLOAD` byte blob.
pub fn pack_payload(archive: &PayloadArchive, options: PackOptions<'_>) -> Result<Vec<u8>> {
    let raw = archive.encode_raw()?;
    let level = options.compression_level.clamp(1, 22);
    let compressed =
        zstd::bulk::compress(&raw, level).map_err(|e| BatShiftError::Compression(e.to_string()))?;

    let mut flags = FLAG_COMPRESSED;
    let mut nonce_bytes = [0u8; 12];
    let mut salt = [0u8; 32];

    let body = if options.encrypt || options.password.is_some() {
        flags |= FLAG_ENCRYPTED;
        let mut rng = rand::thread_rng();
        rng.fill_bytes(&mut nonce_bytes);
        rng.fill_bytes(&mut salt);

        let key_bytes = match options.password {
            Some(pw) if !pw.is_empty() => {
                flags |= FLAG_PASSWORD_PROTECTED;
                derive_password_key(pw, &salt)
            }
            _ => derive_obfuscated_key(&salt),
        };

        let key = Key::<Aes256Gcm>::from_slice(&key_bytes);
        let cipher = Aes256Gcm::new(key);
        let nonce = Nonce::from_slice(&nonce_bytes);
        cipher
            .encrypt(nonce, compressed.as_slice())
            .map_err(|_| BatShiftError::Crypto)?
    } else {
        compressed
    };

    let header = PayloadHeader {
        magic: PAYLOAD_MAGIC,
        format_version: PAYLOAD_FORMAT_VERSION,
        flags,
        nonce: nonce_bytes,
        salt,
        payload_len: body.len() as u64,
    };

    let mut out = Vec::with_capacity(PAYLOAD_HEADER_SIZE + body.len());
    out.extend_from_slice(&header.to_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// Parses just the 64-byte header from a `BATSHIFT_PAYLOAD` blob.
pub fn inspect_payload_header(blob: &[u8]) -> Result<PayloadHeader> {
    PayloadHeader::from_bytes(blob)
}

/// Decrypts (if needed) and decompresses a `BATSHIFT_PAYLOAD` blob back into a `PayloadArchive`.
pub fn unpack_payload(blob: &[u8], password: Option<&str>) -> Result<(PayloadHeader, PayloadArchive)> {
    let header = PayloadHeader::from_bytes(blob)?;
    let body = &blob[PAYLOAD_HEADER_SIZE..];
    let expected_len = usize::try_from(header.payload_len)
        .map_err(|_| BatShiftError::PayloadFormat("Payload length overflow".to_string()))?;
    if body.len() < expected_len {
        return Err(BatShiftError::PayloadFormat(format!(
            "Payload truncated: expected {expected_len} bytes, got {}",
            body.len()
        )));
    }
    let body = &body[..expected_len];

    let compressed = if header.is_encrypted() {
        let key_bytes = if header.is_password_protected() {
            let pw = password.ok_or(BatShiftError::PasswordRequired)?;
            derive_password_key(pw, &header.salt)
        } else {
            derive_obfuscated_key(&header.salt)
        };
        let key = Key::<Aes256Gcm>::from_slice(&key_bytes);
        let cipher = Aes256Gcm::new(key);
        let nonce = Nonce::from_slice(&header.nonce);
        cipher
            .decrypt(nonce, body)
            .map_err(|_| BatShiftError::Crypto)?
    } else {
        body.to_vec()
    };

    let raw = if header.is_compressed() {
        zstd::stream::decode_all(compressed.as_slice())
            .map_err(|e| BatShiftError::Compression(e.to_string()))?
    } else {
        compressed
    };

    let archive = PayloadArchive::decode_raw(&raw)?;
    Ok((header, archive))
}
