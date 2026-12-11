use crate::error::{BatShiftError, Result};
use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
use image::imageops::FilterType;
use image::DynamicImage;
use std::io::Cursor;
use std::path::Path;

pub const ICON_SIZES: [u32; 6] = [16, 32, 48, 64, 128, 256];

#[derive(Debug, Clone)]
pub struct PeIconEntry {
    pub id: u16,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct PeIconResources {
    pub group_icon_data: Vec<u8>,
    pub icons: Vec<PeIconEntry>,
    pub ico_bytes: Vec<u8>,
}

/// Loads PNG, JPG, BMP, WEBP, SVG, or ICO from `path` and converts it into a
/// multi-resolution `.ico` (16, 32, 48, 64, 128, 256px) plus PE `RT_GROUP_ICON`
/// and `RT_ICON` resource payloads.
pub fn prepare_icon_resources_from_path(path: &Path) -> Result<PeIconResources> {
    let bytes = std::fs::read(path)?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    prepare_icon_resources_from_bytes(&bytes, &ext)
}

pub fn prepare_icon_resources_from_bytes(bytes: &[u8], ext_hint: &str) -> Result<PeIconResources> {
    let ico_bytes = if ext_hint == "ico" {
        normalize_ico_bytes(bytes)?
    } else if ext_hint == "svg" {
        rasterize_svg_to_ico(bytes)?
    } else {
        let img = image::load_from_memory(bytes)
            .map_err(|e| BatShiftError::Icon(format!("Failed to decode image: {e}")))?;
        encode_multi_res_ico(&img)?
    };

    ico_bytes_to_pe_resources(&ico_bytes)
}

fn normalize_ico_bytes(bytes: &[u8]) -> Result<Vec<u8>> {
    let icon_dir = IconDir::read(Cursor::new(bytes))
        .map_err(|e| BatShiftError::Icon(format!("Failed to parse ICO: {e}")))?;

    if icon_dir.entries().is_empty() {
        return Err(BatShiftError::Icon("ICO file contains no images".to_string()));
    }

    // Find the highest-resolution entry to synthesize any missing standard sizes.
    let mut best_rgba: Option<(u32, u32, Vec<u8>)> = None;
    let mut best_area = 0u32;
    let mut existing_sizes = std::collections::HashSet::new();

    for entry in icon_dir.entries() {
        existing_sizes.insert((entry.width(), entry.height()));
        if let Ok(decoded) = entry.decode() {
            let area = decoded.width() * decoded.height();
            if area >= best_area {
                best_area = area;
                best_rgba = Some((decoded.width(), decoded.height(), decoded.rgba_data().to_vec()));
            }
        }
    }

    let mut out_dir = IconDir::new(ResourceType::Icon);
    for entry in icon_dir.entries() {
        out_dir.add_entry(entry.clone());
    }

    if let Some((w, h, rgba)) = best_rgba {
        if let Some(base_img) = image::RgbaImage::from_raw(w, h, rgba) {
            let dyn_img = DynamicImage::ImageRgba8(base_img);
            for size in ICON_SIZES {
                if !existing_sizes.contains(&(size, size)) {
                    let resized = resize_aspect_square(&dyn_img, size);
                    let icon_img = IconImage::from_rgba_data(size, size, resized.into_raw());
                    let entry = IconDirEntry::encode(&icon_img)
                        .map_err(|e| BatShiftError::Icon(format!("Failed to encode ICO entry: {e}")))?;
                    out_dir.add_entry(entry);
                }
            }
        }
    }

    let mut out = Vec::new();
    out_dir
        .write(&mut out)
        .map_err(|e| BatShiftError::Icon(format!("Failed to write ICO: {e}")))?;
    Ok(out)
}

fn rasterize_svg_to_ico(svg_bytes: &[u8]) -> Result<Vec<u8>> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(svg_bytes, &opt)
        .map_err(|e| BatShiftError::Icon(format!("Failed to parse SVG: {e}")))?;

    let svg_size = tree.size();
    if svg_size.width() <= 0.0 || svg_size.height() <= 0.0 {
        return Err(BatShiftError::Icon(
            "SVG has invalid zero dimensions".to_string(),
        ));
    }
    let mut icon_dir = IconDir::new(ResourceType::Icon);

    for size in ICON_SIZES {
        let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)
            .ok_or_else(|| BatShiftError::Icon("Failed to allocate pixmap".to_string()))?;

        let sx = size as f32 / svg_size.width();
        let sy = size as f32 / svg_size.height();
        let scale = sx.min(sy);
        let dx = (size as f32 - svg_size.width() * scale) * 0.5;
        let dy = (size as f32 - svg_size.height() * scale) * 0.5;

        let transform = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
        resvg::render(&tree, transform, &mut pixmap.as_mut());

        // tiny-skia outputs premultiplied RGBA; convert to straight RGBA for ICO.
        let rgba = unpremultiply_rgba(pixmap.data());
        let icon_img = IconImage::from_rgba_data(size, size, rgba);
        let entry = IconDirEntry::encode(&icon_img)
            .map_err(|e| BatShiftError::Icon(format!("Failed to encode SVG icon {size}px: {e}")))?;
        icon_dir.add_entry(entry);
    }

    let mut out = Vec::new();
    icon_dir
        .write(&mut out)
        .map_err(|e| BatShiftError::Icon(format!("Failed to serialize ICO: {e}")))?;
    Ok(out)
}

fn unpremultiply_rgba(premul: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(premul.len());
    for px in premul.as_chunks::<4>().0 {
        let a = px[3];
        if a == 0 || a == 255 {
            out.extend_from_slice(px);
        } else {
            let af = a as f32 / 255.0;
            let r = ((px[0] as f32 / af).round()).clamp(0.0, 255.0) as u8;
            let g = ((px[1] as f32 / af).round()).clamp(0.0, 255.0) as u8;
            let b = ((px[2] as f32 / af).round()).clamp(0.0, 255.0) as u8;
            out.extend_from_slice(&[r, g, b, a]);
        }
    }
    out
}

fn resize_aspect_square(img: &DynamicImage, size: u32) -> image::RgbaImage {
    let fitted = img.resize(size, size, FilterType::Lanczos3).to_rgba8();
    if fitted.width() == size && fitted.height() == size {
        return fitted;
    }
    let mut canvas = image::RgbaImage::new(size, size);
    let x = ((size - fitted.width()) / 2) as i64;
    let y = ((size - fitted.height()) / 2) as i64;
    image::imageops::overlay(&mut canvas, &fitted, x, y);
    canvas
}

fn encode_multi_res_ico(img: &DynamicImage) -> Result<Vec<u8>> {
    let mut icon_dir = IconDir::new(ResourceType::Icon);
    for size in ICON_SIZES {
        let resized = resize_aspect_square(img, size);
        let icon_img = IconImage::from_rgba_data(size, size, resized.into_raw());
        let entry = IconDirEntry::encode(&icon_img)
            .map_err(|e| BatShiftError::Icon(format!("Failed to encode {size}px icon: {e}")))?;
        icon_dir.add_entry(entry);
    }
    let mut out = Vec::new();
    icon_dir
        .write(&mut out)
        .map_err(|e| BatShiftError::Icon(format!("Failed to write ICO: {e}")))?;
    Ok(out)
}

/// Converts a raw `.ico` file into PE `RT_GROUP_ICON` (14-byte `GRPICONDIRENTRY` entries)
/// and individual `RT_ICON` entries with sequential 1-based `nId` values.
pub fn ico_bytes_to_pe_resources(ico_bytes: &[u8]) -> Result<PeIconResources> {
    if ico_bytes.len() < 6 {
        return Err(BatShiftError::Icon("ICO header truncated".to_string()));
    }
    let reserved = u16::from_le_bytes(ico_bytes[0..2].try_into().unwrap());
    let res_type = u16::from_le_bytes(ico_bytes[2..4].try_into().unwrap());
    let count = u16::from_le_bytes(ico_bytes[4..6].try_into().unwrap());

    if reserved != 0 || res_type != 1 || count == 0 {
        return Err(BatShiftError::Icon("Invalid ICO header".to_string()));
    }

    let dir_end = 6usize + (count as usize) * 16;
    if ico_bytes.len() < dir_end {
        return Err(BatShiftError::Icon("ICO directory truncated".to_string()));
    }

    let mut group = Vec::with_capacity(6 + (count as usize) * 14);
    group.extend_from_slice(&0u16.to_le_bytes()); // idReserved
    group.extend_from_slice(&1u16.to_le_bytes()); // idType = 1 (ICON)
    group.extend_from_slice(&count.to_le_bytes()); // idCount

    let mut icons = Vec::with_capacity(count as usize);

    for i in 0..(count as usize) {
        let off = 6 + i * 16;
        let entry = &ico_bytes[off..off + 16];

        let b_width = entry[0];
        let b_height = entry[1];
        let b_color_count = entry[2];
        let b_reserved = entry[3];
        let w_planes = u16::from_le_bytes(entry[4..6].try_into().unwrap());
        let w_bit_count = u16::from_le_bytes(entry[6..8].try_into().unwrap());
        let dw_bytes_in_res = u32::from_le_bytes(entry[8..12].try_into().unwrap());
        let dw_image_offset = u32::from_le_bytes(entry[12..16].try_into().unwrap());

        let img_start = dw_image_offset as usize;
        let img_end = img_start
            .checked_add(dw_bytes_in_res as usize)
            .ok_or_else(|| BatShiftError::Icon("ICO image offset overflow".to_string()))?;
        if img_end > ico_bytes.len() {
            return Err(BatShiftError::Icon(
                "ICO image payload extends beyond EOF".to_string(),
            ));
        }

        let n_id = u16::try_from(i + 1)
            .map_err(|_| BatShiftError::Icon("Too many icon entries".to_string()))?;

        // 14-byte GRPICONDIRENTRY
        group.push(b_width);
        group.push(b_height);
        group.push(b_color_count);
        group.push(b_reserved);
        group.extend_from_slice(&w_planes.to_le_bytes());
        group.extend_from_slice(&w_bit_count.to_le_bytes());
        group.extend_from_slice(&dw_bytes_in_res.to_le_bytes());
        group.extend_from_slice(&n_id.to_le_bytes());

        icons.push(PeIconEntry {
            id: n_id,
            width: if b_width == 0 { 256 } else { b_width as u32 },
            height: if b_height == 0 { 256 } else { b_height as u32 },
            data: ico_bytes[img_start..img_end].to_vec(),
        });
    }

    Ok(PeIconResources {
        group_icon_data: group,
        icons,
        ico_bytes: ico_bytes.to_vec(),
    })
}
