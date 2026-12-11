use crate::config::IdentitySection;

/// Parses a dotted version string like `"1.2.3.4"` into 4 `u16` components.
pub fn parse_version_quad(version: &str) -> [u16; 4] {
    let mut parts = [0u16; 4];
    for (idx, seg) in version.trim().split('.').take(4).enumerate() {
        let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(val) = digits.parse::<u16>() {
            parts[idx] = val;
        }
    }
    parts
}

fn push_utf16_z(buf: &mut Vec<u8>, s: &str) {
    for u in s.encode_utf16() {
        buf.extend_from_slice(&u.to_le_bytes());
    }
    buf.extend_from_slice(&0u16.to_le_bytes());
}

fn pad_dword(buf: &mut Vec<u8>) {
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

/// Builds a binary `VS_VERSIONINFO` resource (`RT_VERSION`, ID 1) with DWORD-aligned UTF-16LE blocks.
pub fn build_version_info(identity: &IdentitySection) -> Vec<u8> {
    let file_ver = parse_version_quad(if identity.file_version.trim().is_empty() {
        "1.0.0.0"
    } else {
        &identity.file_version
    });
    let prod_ver = parse_version_quad(if identity.product_version.trim().is_empty() {
        "1.0.0.0"
    } else {
        &identity.product_version
    });

    let fixed_info = build_fixed_file_info(file_ver, prod_ver);

    let file_version_str = if identity.file_version.trim().is_empty() {
        "1.0.0.0"
    } else {
        identity.file_version.trim()
    };
    let product_version_str = if identity.product_version.trim().is_empty() {
        file_version_str
    } else {
        identity.product_version.trim()
    };

    let internal_name = if !identity.original_filename.trim().is_empty() {
        identity.original_filename.trim()
    } else if !identity.product_name.trim().is_empty() {
        identity.product_name.trim()
    } else {
        "BatShiftApp"
    };

    let strings = [
        ("CompanyName", identity.company_name.trim()),
        ("FileDescription", identity.file_description.trim()),
        ("FileVersion", file_version_str),
        ("InternalName", internal_name),
        ("LegalCopyright", identity.legal_copyright.trim()),
        ("OriginalFilename", identity.original_filename.trim()),
        ("ProductName", identity.product_name.trim()),
        ("ProductVersion", product_version_str),
    ];

    let string_table = build_string_table("040904B0", &strings);
    let string_file_info = build_block("StringFileInfo", 0, 1, &[], &[string_table]);
    let var_translation = build_var_translation(0x0409, 0x04B0);
    let var_file_info = build_block("VarFileInfo", 0, 1, &[], &[var_translation]);

    build_block(
        "VS_VERSION_INFO",
        fixed_info.len() as u16,
        0,
        &fixed_info,
        &[string_file_info, var_file_info],
    )
}

fn build_fixed_file_info(file_ver: [u16; 4], prod_ver: [u16; 4]) -> Vec<u8> {
    let mut v = Vec::with_capacity(52);
    let file_ver_ms = ((file_ver[0] as u32) << 16) | (file_ver[1] as u32);
    let file_ver_ls = ((file_ver[2] as u32) << 16) | (file_ver[3] as u32);
    let prod_ver_ms = ((prod_ver[0] as u32) << 16) | (prod_ver[1] as u32);
    let prod_ver_ls = ((prod_ver[2] as u32) << 16) | (prod_ver[3] as u32);

    v.extend_from_slice(&0xFEEF04BDu32.to_le_bytes()); // dwSignature
    v.extend_from_slice(&0x00010000u32.to_le_bytes()); // dwStrucVersion
    v.extend_from_slice(&file_ver_ms.to_le_bytes()); // dwFileVersionMS
    v.extend_from_slice(&file_ver_ls.to_le_bytes()); // dwFileVersionLS
    v.extend_from_slice(&prod_ver_ms.to_le_bytes()); // dwProductVersionMS
    v.extend_from_slice(&prod_ver_ls.to_le_bytes()); // dwProductVersionLS
    v.extend_from_slice(&0x0000003Fu32.to_le_bytes()); // dwFileFlagsMask (VS_FFI_FILEFLAGSMASK)
    v.extend_from_slice(&0u32.to_le_bytes()); // dwFileFlags
    v.extend_from_slice(&0x00040004u32.to_le_bytes()); // dwFileOS (VOS_NT_WINDOWS32)
    v.extend_from_slice(&0x00000001u32.to_le_bytes()); // dwFileType (VFT_APP)
    v.extend_from_slice(&0u32.to_le_bytes()); // dwFileSubtype
    v.extend_from_slice(&0u32.to_le_bytes()); // dwFileDateMS
    v.extend_from_slice(&0u32.to_le_bytes()); // dwFileDateLS
    debug_assert_eq!(v.len(), 52);
    v
}

fn build_string_table(lang_cp: &str, entries: &[(&str, &str)]) -> Vec<u8> {
    let mut children = Vec::with_capacity(entries.len());
    for (k, val) in entries {
        if val.is_empty() {
            continue;
        }
        let mut val_utf16 = Vec::new();
        push_utf16_z(&mut val_utf16, val);
        // For String blocks, wValueLength is the length in WCHARs (16-bit code units), including null terminator.
        let wchar_len = (val_utf16.len() / 2) as u16;
        children.push(build_block(k, wchar_len, 1, &val_utf16, &[]));
    }
    build_block(lang_cp, 0, 1, &[], &children)
}

fn build_var_translation(lang_id: u16, codepage: u16) -> Vec<u8> {
    let mut value = Vec::with_capacity(4);
    value.extend_from_slice(&lang_id.to_le_bytes());
    value.extend_from_slice(&codepage.to_le_bytes());
    build_block("Translation", value.len() as u16, 0, &value, &[])
}

fn build_block(
    key: &str,
    w_value_length: u16,
    w_type: u16,
    value: &[u8],
    children: &[Vec<u8>],
) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&0u16.to_le_bytes()); // placeholder wLength
    buf.extend_from_slice(&w_value_length.to_le_bytes());
    buf.extend_from_slice(&w_type.to_le_bytes());
    push_utf16_z(&mut buf, key);
    pad_dword(&mut buf);

    if !value.is_empty() {
        buf.extend_from_slice(value);
        if !children.is_empty() {
            pad_dword(&mut buf);
        }
    }

    for (idx, child) in children.iter().enumerate() {
        pad_dword(&mut buf);
        buf.extend_from_slice(child);
        if idx + 1 < children.len() {
            pad_dword(&mut buf);
        }
    }

    let total_len = buf.len() as u16;
    buf[0..2].copy_from_slice(&total_len.to_le_bytes());
    buf
}
