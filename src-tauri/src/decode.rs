use crate::model::*;
use image::{ColorType, DynamicImage, ImageDecoder, ImageReader, Limits};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

pub fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}
pub fn known_extension(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "jpg" | "jpeg" | "png" | "bmp"
    )
}
pub fn read_limited(mut reader: impl Read) -> Result<Vec<u8>, ApiError> {
    let mut bytes = vec![];
    reader
        .by_ref()
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| error("IMAGE_READ_FAILED", "文件无法读取"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(error("RESOURCE_LIMIT", "文件超过 128 MiB 限制"));
    }
    Ok(bytes)
}
pub fn read_file(path: &Path) -> Result<Vec<u8>, ApiError> {
    let file = File::open(path).map_err(|_| error("IMAGE_READ_FAILED", "文件无法读取"))?;
    if file
        .metadata()
        .map_err(|_| error("IMAGE_READ_FAILED", "无法读取文件属性"))?
        .len()
        > MAX_BYTES
    {
        return Err(error("RESOURCE_LIMIT", "文件超过 128 MiB 限制"));
    }
    read_limited(file)
}
pub fn decode(bytes: &[u8], name: &str) -> Result<(DynamicImage, ImageInfo), ApiError> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(error("RESOURCE_LIMIT", "文件超过 128 MiB 限制"));
    }
    let format = image::guess_format(bytes)
        .ok()
        .and_then(Format::from_image)
        .ok_or_else(|| {
            error(
                "IMAGE_DECODE_FAILED",
                "文件无法处理：不支持或损坏的图片编码",
            )
        })?;
    if format == Format::Jpeg {
        jpeg_variant(bytes)?;
    }
    if format == Format::Png {
        let mut offset = 8usize;
        while offset + 12 <= bytes.len() {
            let len = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
            if &bytes[offset + 4..offset + 8] == b"acTL" {
                return Err(error(
                    "UNSUPPORTED_IMAGE_VARIANT",
                    "文件无法处理：不支持动画 PNG",
                ));
            }
            offset = offset
                .checked_add(len + 12)
                .ok_or_else(|| error("IMAGE_DECODE_FAILED", "PNG 块无效"))?;
        }
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format.image());
    let mut limits = Limits::default();
    limits.max_alloc = Some(256 * 1024 * 1024);
    limits.max_image_width = Some(1_000_000);
    limits.max_image_height = Some(1_000_000);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| error("IMAGE_DECODE_FAILED", "文件无法处理：解码失败"))?;
    let (rw, rh) = decoder.dimensions();
    if rw == 0 || rh == 0 || rw as u64 * rh as u64 > MAX_PIXELS {
        return Err(error("RESOURCE_LIMIT", "图片超过 2400 万像素限制"));
    }
    if !matches!(
        decoder.color_type(),
        ColorType::L8 | ColorType::La8 | ColorType::Rgb8 | ColorType::Rgba8
    ) {
        return Err(error(
            "UNSUPPORTED_IMAGE_VARIANT",
            "文件无法处理：不支持此位深",
        ));
    }
    if decoder
        .icc_profile()
        .map_err(|_| error("IMAGE_DECODE_FAILED", "色彩配置损坏"))?
        .is_some()
    {
        return Err(error(
            "UNSUPPORTED_IMAGE_VARIANT",
            "文件无法处理：暂不支持嵌入式 ICC 色彩配置",
        ));
    }
    let orientation = decoder
        .orientation()
        .map_err(|_| error("IMAGE_DECODE_FAILED", "方向信息损坏"))?;
    let mut image = DynamicImage::from_decoder(decoder)
        .map_err(|_| error("IMAGE_DECODE_FAILED", "文件无法处理：图片内容损坏或不完整"))?;
    image.apply_orientation(orientation);
    let extension = Path::new(name)
        .extension()
        .and_then(|x| x.to_str())
        .map(str::to_ascii_lowercase);
    let info = ImageInfo {
        bytes: Some(bytes.len() as u64),
        actual_format: Some(format),
        extension,
        raw_width: Some(rw),
        raw_height: Some(rh),
        width: Some(image.width()),
        height: Some(image.height()),
        orientation: Some(orientation.to_exif()),
        has_alpha: Some(image.color().has_alpha()),
    };
    Ok((image, info))
}

// JPEG decoder converts CMYK internally; reject it before that conversion loses source color space.
fn jpeg_variant(bytes: &[u8]) -> Result<(), ApiError> {
    let mut offset = 2;
    while offset + 1 < bytes.len() {
        if bytes[offset] != 0xff {
            break;
        }
        while offset < bytes.len() && bytes[offset] == 0xff {
            offset += 1;
        }
        let Some(&marker) = bytes.get(offset) else {
            break;
        };
        offset += 1;
        if marker == 0xda || marker == 0xd9 {
            break;
        }
        if marker == 0x01 || (0xd0..=0xd8).contains(&marker) {
            continue;
        }
        let Some(length) = bytes.get(offset..offset + 2) else {
            break;
        };
        let len = u16::from_be_bytes([length[0], length[1]]) as usize;
        if len < 2 || offset + len > bytes.len() {
            break;
        }
        if matches!(marker,0xc0..=0xc3|0xc5..=0xc7|0xc9..=0xcb|0xcd..=0xcf) {
            if len < 8 {
                return Err(error("IMAGE_DECODE_FAILED", "文件无法处理：JPEG 帧头损坏"));
            }
            if bytes[offset + 2] != 8 || !matches!(bytes[offset + 7], 1 | 3) {
                return Err(error(
                    "UNSUPPORTED_IMAGE_VARIANT",
                    "文件无法处理：不支持 CMYK 或特殊位深 JPEG",
                ));
            }
            break;
        }
        offset += len;
    }
    Ok(())
}
