use batshift_core::config::IdentitySection;
use batshift_core::icon::{prepare_icon_resources_from_bytes, ICON_SIZES};
use batshift_core::manifest::generate_manifest;
use batshift_core::version::build_version_info;
use batshift_core::{
    pack_payload, sanitize_relative_path, unpack_payload, BatShiftError, EmbeddedAssetData,
    ExecutionMode, PackOptions, PayloadArchive, PayloadMetadata, ProjectConfig, ScriptType,
    UacLevel, WorkingDirMode,
};
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;
use windows::core::{w, PCWSTR};
use windows::Win32::Storage::FileSystem::{VerQueryValueW, VS_FIXEDFILEINFO};

fn sample_archive() -> PayloadArchive {
    PayloadArchive {
        metadata: PayloadMetadata {
            batshift_version: "0.1.0".to_string(),
            project_name: "DemoTool".to_string(),
            script_name: "run.bat".to_string(),
            script_type: ScriptType::Batch,
            execution_mode: ExecutionMode::Console,
            working_dir: WorkingDirMode::Caller,
            utf8_mode: true,
            pwsh: false,
            files: Vec::new(),
        },
        script_bytes: b"@echo off\r\necho Hello %*\r\n".to_vec(),
        files: vec![
            EmbeddedAssetData {
                relative_path: "assets/config.json".to_string(),
                data: br#"{"enabled": true}"#.to_vec(),
            },
            EmbeddedAssetData {
                relative_path: "bin/data.bin".to_string(),
                data: vec![0xDE, 0xAD, 0xBE, 0xEF, 0x00, 0xFF],
            },
        ],
    }
}

#[test]
fn payload_roundtrip_unencrypted() {
    let archive = sample_archive();
    let packed = pack_payload(
        &archive,
        PackOptions {
            compression_level: 9,
            encrypt: false,
            password: None,
        },
    )
    .expect("pack unencrypted");

    let (hdr, decoded) = unpack_payload(&packed, None).expect("unpack unencrypted");
    assert!(hdr.is_compressed());
    assert!(!hdr.is_encrypted());
    assert!(!hdr.is_password_protected());
    assert_eq!(decoded.script_bytes, archive.script_bytes);
    assert_eq!(decoded.files, archive.files);
    assert_eq!(decoded.metadata.project_name, "DemoTool");
}

#[test]
fn payload_roundtrip_obfuscated_key() {
    let archive = sample_archive();
    let packed = pack_payload(
        &archive,
        PackOptions {
            compression_level: 11,
            encrypt: true,
            password: None,
        },
    )
    .expect("pack obfuscated");

    let (hdr, decoded) = unpack_payload(&packed, None).expect("unpack obfuscated");
    assert!(hdr.is_encrypted());
    assert!(!hdr.is_password_protected());
    assert_eq!(decoded.script_bytes, archive.script_bytes);
    assert_eq!(decoded.files, archive.files);
}

#[test]
fn payload_roundtrip_password_protected() {
    let archive = sample_archive();
    let packed = pack_payload(
        &archive,
        PackOptions {
            compression_level: 6,
            encrypt: true,
            password: Some("s3cr3t-pass!"),
        },
    )
    .expect("pack password");

    assert!(matches!(
        unpack_payload(&packed, None),
        Err(BatShiftError::PasswordRequired)
    ));
    assert!(matches!(
        unpack_payload(&packed, Some("wrong")),
        Err(BatShiftError::Crypto)
    ));

    let (hdr, decoded) = unpack_payload(&packed, Some("s3cr3t-pass!")).expect("unpack password");
    assert!(hdr.is_encrypted());
    assert!(hdr.is_password_protected());
    assert_eq!(decoded.script_bytes, archive.script_bytes);
    assert_eq!(decoded.files, archive.files);
}

#[test]
fn path_traversal_rejected() {
    assert!(sanitize_relative_path("../escape.txt").is_err());
    assert!(sanitize_relative_path("a/../../escape.txt").is_err());
    assert!(sanitize_relative_path(r"C:\Windows\System32\cmd.exe").is_err());
    assert!(sanitize_relative_path("/etc/passwd").is_err());
    assert_eq!(
        sanitize_relative_path(r".\sub\dir\file.txt").unwrap(),
        "sub/dir/file.txt"
    );
}

#[test]
fn icon_png_conversion_and_grpicon_layout() {
    let img = RgbaImage::from_pixel(64, 64, Rgba([0x3B, 0x82, 0xF6, 0xFF]));
    let mut png_buf = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut png_buf, ImageFormat::Png)
        .unwrap();

    let res = prepare_icon_resources_from_bytes(&png_buf.into_inner(), "png").expect("png -> ico");
    assert_eq!(res.icons.len(), ICON_SIZES.len());
    // 6-byte GRPICONDIR + 6 * 14-byte GRPICONDIRENTRY = 90 bytes
    assert_eq!(res.group_icon_data.len(), 6 + ICON_SIZES.len() * 14);
    for (idx, entry) in res.icons.iter().enumerate() {
        assert_eq!(entry.id as usize, idx + 1);
        assert_eq!(entry.width, ICON_SIZES[idx]);
        assert!(!entry.data.is_empty());

        // Check nId at end of 14-byte GRPICONDIRENTRY
        let off = 6 + idx * 14;
        let nid = u16::from_le_bytes(res.group_icon_data[off + 12..off + 14].try_into().unwrap());
        assert_eq!(nid, entry.id);
    }
}

#[test]
fn icon_svg_conversion() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
        <rect width="100" height="100" rx="20" fill="#18181b"/>
        <circle cx="50" cy="50" r="28" fill="#3b82f6"/>
    </svg>"##;
    let res = prepare_icon_resources_from_bytes(svg, "svg").expect("svg -> ico");
    assert_eq!(res.icons.len(), ICON_SIZES.len());
}

#[test]
fn version_info_valid_with_win32_verqueryvalue() {
    let identity = IdentitySection {
        icon: None,
        file_version: "2.4.1.9".to_string(),
        product_version: "2.4.0.0".to_string(),
        product_name: "BatShift Test App".to_string(),
        company_name: "BatShift Labs".to_string(),
        file_description: "Automated Test Executable".to_string(),
        legal_copyright: "Copyright (c) 2026 BatShift".to_string(),
        original_filename: "test_app.exe".to_string(),
    };

    let buf = build_version_info(&identity);

    unsafe {
        let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut len: u32 = 0;
        let ok = VerQueryValueW(
            buf.as_ptr() as *const std::ffi::c_void,
            w!("\\"),
            &mut ptr,
            &mut len,
        );
        assert!(ok.as_bool(), "VerQueryValueW(\\) failed");
        assert_eq!(len as usize, std::mem::size_of::<VS_FIXEDFILEINFO>());
        let ffi = &*(ptr as *const VS_FIXEDFILEINFO);
        assert_eq!(ffi.dwSignature, 0xFEEF04BD);
        assert_eq!(ffi.dwFileVersionMS, (2 << 16) | 4);
        assert_eq!(ffi.dwFileVersionLS, (1 << 16) | 9);

        let mut str_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut str_len: u32 = 0;
        let ok_prod = VerQueryValueW(
            buf.as_ptr() as *const std::ffi::c_void,
            w!(r"\StringFileInfo\040904B0\ProductName"),
            &mut str_ptr,
            &mut str_len,
        );
        assert!(ok_prod.as_bool(), "VerQueryValueW(ProductName) failed");
        let wide = std::slice::from_raw_parts(str_ptr as *const u16, str_len as usize);
        let decoded = PCWSTR(wide.as_ptr()).to_string().unwrap();
        assert_eq!(decoded, "BatShift Test App");
    }
}

#[test]
fn manifest_generation_contains_uac_and_dpi() {
    let xml = String::from_utf8(generate_manifest("MyApp", UacLevel::RequireAdministrator)).unwrap();
    assert!(xml.contains(r#"level="requireAdministrator""#));
    assert!(xml.contains("PerMonitorV2"));
    assert!(xml.contains("{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"));
}

#[test]
fn config_toml_roundtrip() {
    let cfg = ProjectConfig::default();
    let dir = std::env::temp_dir().join("batshift_cfg_test");
    let path = dir.join("test.batshift.toml");
    cfg.save(&path).unwrap();
    let loaded = ProjectConfig::load(&path).unwrap();
    assert_eq!(cfg, loaded);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn signing_missing_pfx_returns_clean_error() {
    let mut cfg = ProjectConfig::default();
    cfg.signing.enabled = true;
    cfg.signing.pfx_path = Some(std::path::PathBuf::from("nonexistent_cert.pfx"));
    let res = batshift_core::signing::sign_executable(
        std::path::Path::new("nonexistent.exe"),
        &cfg.signing,
        None,
        None,
    );
    assert!(matches!(res, Err(BatShiftError::Signing(_))));
}

#[test]
fn normalize_batch_lf_and_bom() {
    let input = b"\xEF\xBB\xBF@echo off\necho line1\r\necho line2\n";
    let out = batshift_core::builder::normalize_batch_bytes(input);
    assert_eq!(out, b"@echo off\r\necho line1\r\necho line2\r\n");
}

#[test]
fn icon_non_square_and_zero_svg_handled() {
    let rect_img = RgbaImage::from_pixel(120, 40, Rgba([0xEF, 0x44, 0x44, 0xFF]));
    let mut png_buf = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(rect_img)
        .write_to(&mut png_buf, ImageFormat::Png)
        .unwrap();
    let res = prepare_icon_resources_from_bytes(&png_buf.into_inner(), "png").expect("rect png");
    assert_eq!(res.icons.len(), ICON_SIZES.len());

    let bad_svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="0"></svg>"#;
    assert!(matches!(
        prepare_icon_resources_from_bytes(bad_svg, "svg"),
        Err(BatShiftError::Icon(_))
    ));
}
