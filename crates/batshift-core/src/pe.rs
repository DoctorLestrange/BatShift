use crate::error::{BatShiftError, Result};
use crate::icon::PeIconResources;
use crate::payload::{
    inspect_payload_header, unpack_payload, PayloadHeader, PayloadMetadata, PAYLOAD_RESOURCE_NAME,
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, BOOL, HANDLE, HMODULE};
use windows::Win32::System::LibraryLoader::{
    BeginUpdateResourceW, EndUpdateResourceW, FindResourceW, LoadLibraryExW, LoadResource,
    LockResource, SizeofResource, UpdateResourceW, LOAD_LIBRARY_AS_DATAFILE,
    LOAD_LIBRARY_AS_IMAGE_RESOURCE,
};

const RT_ICON_ID: usize = 3;
const RT_RCDATA_ID: usize = 10;
const RT_GROUP_ICON_ID: usize = 14;
const RT_VERSION_ID: usize = 16;
const RT_MANIFEST_ID: usize = 24;

const LANG_NEUTRAL: u16 = 0;
const LANG_ENGLISH_US: u16 = 0x0409;

#[inline]
fn make_int_resource(id: u16) -> PCWSTR {
    PCWSTR(id as usize as *const u16)
}

struct ResourceUpdateGuard {
    handle: HANDLE,
    committed: bool,
}

impl ResourceUpdateGuard {
    fn open(exe_path: &Path, delete_existing: bool) -> Result<Self> {
        let wide_path = HSTRING::from(exe_path.as_os_str());
        let handle = unsafe { BeginUpdateResourceW(&wide_path, BOOL::from(delete_existing)) }?;
        if handle.is_invalid() {
            return Err(BatShiftError::PeResource(
                "BeginUpdateResourceW returned invalid handle".to_string(),
            ));
        }
        Ok(Self {
            handle,
            committed: false,
        })
    }

    fn update_raw(
        &self,
        res_type: PCWSTR,
        res_name: PCWSTR,
        language: u16,
        data: &[u8],
    ) -> Result<()> {
        let ptr = if data.is_empty() {
            None
        } else {
            Some(data.as_ptr() as *const std::ffi::c_void)
        };
        unsafe {
            UpdateResourceW(
                self.handle,
                res_type,
                res_name,
                language,
                ptr,
                data.len() as u32,
            )
        }?;
        Ok(())
    }

    fn commit(mut self) -> Result<()> {
        unsafe { EndUpdateResourceW(self.handle, BOOL(0)) }?;
        self.committed = true;
        Ok(())
    }
}

impl Drop for ResourceUpdateGuard {
    fn drop(&mut self) {
        if !self.committed {
            let _ = unsafe { EndUpdateResourceW(self.handle, BOOL(1)) };
        }
    }
}

struct ModuleGuard(HMODULE);

impl Drop for ModuleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            let _ = unsafe { FreeLibrary(self.0) };
        }
    }
}

pub struct ResourceInjectionBundle<'a> {
    pub payload_blob: &'a [u8],
    pub manifest_xml: &'a [u8],
    pub version_info: &'a [u8],
    pub icon: Option<&'a PeIconResources>,
}

/// Injects `BATSHIFT_PAYLOAD`, `RT_MANIFEST`, `RT_VERSION`, and optional `RT_GROUP_ICON`/`RT_ICON`
/// into the PE resource table of `exe_path` using Win32 Resource Update APIs.
pub fn inject_resources(exe_path: &Path, bundle: ResourceInjectionBundle<'_>) -> Result<()> {
    let guard = ResourceUpdateGuard::open(exe_path, true)?;

    // 1. BATSHIFT_PAYLOAD under RT_RCDATA
    let payload_name = HSTRING::from(PAYLOAD_RESOURCE_NAME);
    guard.update_raw(
        make_int_resource(RT_RCDATA_ID as u16),
        PCWSTR(payload_name.as_ptr()),
        LANG_NEUTRAL,
        bundle.payload_blob,
    )?;

    // 2. RT_MANIFEST (ID 1)
    guard.update_raw(
        make_int_resource(RT_MANIFEST_ID as u16),
        make_int_resource(1),
        LANG_NEUTRAL,
        bundle.manifest_xml,
    )?;

    // 3. RT_VERSION (ID 1)
    guard.update_raw(
        make_int_resource(RT_VERSION_ID as u16),
        make_int_resource(1),
        LANG_ENGLISH_US,
        bundle.version_info,
    )?;

    // 4. Optional RT_GROUP_ICON (ID 1) & RT_ICON (1..N)
    if let Some(icon_res) = bundle.icon {
        guard.update_raw(
            make_int_resource(RT_GROUP_ICON_ID as u16),
            make_int_resource(1),
            LANG_ENGLISH_US,
            &icon_res.group_icon_data,
        )?;
        for entry in &icon_res.icons {
            guard.update_raw(
                make_int_resource(RT_ICON_ID as u16),
                make_int_resource(entry.id),
                LANG_ENGLISH_US,
                &entry.data,
            )?;
        }
    }

    guard.commit()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectReport {
    pub file_path: String,
    pub file_size: u64,
    pub pe_architecture: String,
    pub pe_subsystem: String,
    pub is_signed: bool,
    pub has_manifest: bool,
    pub has_version_info: bool,
    pub has_icon: bool,
    pub payload_header: Option<PayloadHeader>,
    pub payload_metadata: Option<PayloadMetadata>,
    pub payload_unlock_error: Option<String>,
    pub manifest_xml: Option<String>,
}

/// Reads the COFF `Machine` field (`0x8664` = x64, `0x014C` = x86, `0xAA64` = ARM64) from a PE file.
pub fn read_pe_machine(path: &Path) -> Result<u16> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut header = [0u8; 4096];
    let n = file.read(&mut header)?;
    let bytes = &header[..n];
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return Err(BatShiftError::PeResource("Not a valid MZ executable".to_string()));
    }
    let pe_offset = u32::from_le_bytes(bytes[0x3C..0x40].try_into().unwrap()) as usize;
    if bytes.len() < pe_offset + 6 || &bytes[pe_offset..pe_offset + 4] != b"PE\0\0" {
        return Err(BatShiftError::PeResource("Not a valid PE header".to_string()));
    }
    let coff_start = pe_offset + 4;
    Ok(u16::from_le_bytes(
        bytes[coff_start..coff_start + 2].try_into().unwrap(),
    ))
}

/// Returns `true` if `path` is a valid PE executable matching `arch`.
pub fn stub_matches_arch(path: &Path, arch: crate::types::Architecture) -> bool {
    let expected = match arch {
        crate::types::Architecture::X64 => 0x8664,
        crate::types::Architecture::X86 => 0x014C,
        crate::types::Architecture::Arm64 => 0xAA64,
    };
    matches!(read_pe_machine(path), Ok(m) if m == expected)
}

fn read_pe_headers_info(bytes: &[u8]) -> (String, String, bool) {
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return ("Unknown".into(), "Unknown".into(), false);
    }
    let pe_offset = u32::from_le_bytes(bytes[0x3C..0x40].try_into().unwrap()) as usize;
    if bytes.len() < pe_offset + 24 || &bytes[pe_offset..pe_offset + 4] != b"PE\0\0" {
        return ("Unknown".into(), "Unknown".into(), false);
    }
    let coff_start = pe_offset + 4;
    let machine = u16::from_le_bytes(bytes[coff_start..coff_start + 2].try_into().unwrap());
    let arch = match machine {
        0x8664 => "x64 (AMD64)".to_string(),
        0x014C => "x86 (i386)".to_string(),
        0xAA64 => "ARM64".to_string(),
        other => format!("0x{other:04X}"),
    };

    let opt_start = coff_start + 20;
    if bytes.len() < opt_start + 2 {
        return (arch, "Unknown".into(), false);
    }
    let opt_magic = u16::from_le_bytes(bytes[opt_start..opt_start + 2].try_into().unwrap());
    let subsystem_offset = opt_start + 68;
    let subsystem = if bytes.len() >= subsystem_offset + 2 {
        let sub = u16::from_le_bytes(
            bytes[subsystem_offset..subsystem_offset + 2]
                .try_into()
                .unwrap(),
        );
        match sub {
            2 => "Windows GUI".to_string(),
            3 => "Windows Console".to_string(),
            other => format!("Subsystem({other})"),
        }
    } else {
        "Unknown".to_string()
    };

    // IMAGE_DIRECTORY_ENTRY_SECURITY is index 4.
    let sec_dir_offset = match opt_magic {
        0x020B => opt_start + 112 + 4 * 8, // PE32+
        0x010B => opt_start + 96 + 4 * 8,  // PE32
        _ => usize::MAX,
    };
    let is_signed = if sec_dir_offset != usize::MAX && bytes.len() >= sec_dir_offset + 8 {
        let cert_offset = u32::from_le_bytes(
            bytes[sec_dir_offset..sec_dir_offset + 4]
                .try_into()
                .unwrap(),
        );
        let cert_size = u32::from_le_bytes(
            bytes[sec_dir_offset + 4..sec_dir_offset + 8]
                .try_into()
                .unwrap(),
        );
        cert_offset > 0 && cert_size > 0
    } else {
        false
    };

    (arch, subsystem, is_signed)
}

unsafe fn read_resource_bytes(
    hmodule: HMODULE,
    res_type: PCWSTR,
    res_name: PCWSTR,
) -> Option<Vec<u8>> {
    let hrsrc = FindResourceW(hmodule, res_name, res_type);
    if hrsrc.is_invalid() {
        return None;
    }
    let hglobal = LoadResource(hmodule, hrsrc).ok()?;
    let ptr = LockResource(hglobal);
    if ptr.is_null() {
        return None;
    }
    let size = SizeofResource(hmodule, hrsrc) as usize;
    let slice = std::slice::from_raw_parts(ptr as *const u8, size);
    Some(slice.to_vec())
}

/// Inspects a compiled `.exe` and extracts PE details and embedded BatShift metadata.
pub fn inspect_executable(exe_path: &Path, password: Option<&str>) -> Result<InspectReport> {
    let raw_file = std::fs::read(exe_path)?;
    let file_size = raw_file.len() as u64;
    let (pe_architecture, pe_subsystem, is_signed) = read_pe_headers_info(&raw_file);

    let wide_path = HSTRING::from(exe_path.as_os_str());
    let hmodule = unsafe {
        LoadLibraryExW(
            &wide_path,
            None,
            LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
        )
    }?;
    let _guard = ModuleGuard(hmodule);

    let payload_name = HSTRING::from(PAYLOAD_RESOURCE_NAME);
    let payload_bytes = unsafe {
        read_resource_bytes(
            hmodule,
            make_int_resource(RT_RCDATA_ID as u16),
            PCWSTR(payload_name.as_ptr()),
        )
    };

    let manifest_bytes = unsafe {
        read_resource_bytes(
            hmodule,
            make_int_resource(RT_MANIFEST_ID as u16),
            make_int_resource(1),
        )
    };
    let has_manifest = manifest_bytes.is_some();
    let manifest_xml = manifest_bytes.and_then(|b| String::from_utf8(b).ok());

    let has_version_info = unsafe {
        read_resource_bytes(
            hmodule,
            make_int_resource(RT_VERSION_ID as u16),
            make_int_resource(1),
        )
        .is_some()
    };

    let has_icon = unsafe {
        read_resource_bytes(
            hmodule,
            make_int_resource(RT_GROUP_ICON_ID as u16),
            make_int_resource(1),
        )
        .is_some()
    };

    let mut payload_header = None;
    let mut payload_metadata = None;
    let mut payload_unlock_error = None;

    if let Some(blob) = payload_bytes {
        if let Ok(hdr) = inspect_payload_header(&blob) {
            let password_protected = hdr.is_password_protected();
            payload_header = Some(hdr);
            if !password_protected || password.is_some() {
                match unpack_payload(&blob, password) {
                    Ok((_, archive)) => payload_metadata = Some(archive.metadata),
                    Err(err) => payload_unlock_error = Some(err.to_string()),
                }
            }
        }
    }

    Ok(InspectReport {
        file_path: exe_path.display().to_string(),
        file_size,
        pe_architecture,
        pe_subsystem,
        is_signed,
        has_manifest,
        has_version_info,
        has_icon,
        payload_header,
        payload_metadata,
        payload_unlock_error,
        manifest_xml,
    })
}
