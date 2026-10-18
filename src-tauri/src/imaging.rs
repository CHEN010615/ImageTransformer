use crate::{decode, model::*, rules};
use image::{codecs::jpeg::JpegEncoder, imageops::FilterType, DynamicImage, Rgb, RgbImage};
use serde_json::json;
use std::{
    io::Cursor,
    sync::atomic::{AtomicBool, Ordering},
};
pub struct Candidate {
    pub bytes: Vec<u8>,
    pub info: ImageInfo,
    pub attempts: u8,
}
fn white(image: &DynamicImage) -> DynamicImage {
    let rgba = image.to_rgba8();
    let rgb = RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let p = rgba.get_pixel(x, y);
        let a = p[3] as u16;
        Rgb([
            ((p[0] as u16 * a + 255 * (255 - a) + 127) / 255) as u8,
            ((p[1] as u16 * a + 255 * (255 - a) + 127) / 255) as u8,
            ((p[2] as u16 * a + 255 * (255 - a) + 127) / 255) as u8,
        ])
    });
    DynamicImage::ImageRgb8(rgb)
}
pub fn candidate(
    bytes: &[u8],
    name: &str,
    rule: &RuleSet,
    cancel: &AtomicBool,
) -> Result<Candidate, Problem> {
    let (original, info) = decode::decode(bytes, name).map_err(Problem::from)?;
    if let Some(reason) = rules::skip_reason(&info, rule) {
        return Err(reason);
    }
    let format = rules::target_format(&info, rule);
    let mut dims = rules::fit(original.width(), original.height(), &rule.geometry);
    if dims.0 as u64 * dims.1 as u64 > MAX_PIXELS {
        return Err(problem(
            "RESOURCE_LIMIT",
            "目标尺寸超过 2400 万像素限制",
            json!({}),
        ));
    }
    let ratio = rule.geometry.mode == GeometryMode::Ratio;
    let mut attempts = 0;
    for index in 0..5 {
        if cancel.load(Ordering::Relaxed) {
            return Err(problem("CANCELLED", "处理已取消", json!({})));
        }
        if ratio && (dims.0 < 295 || dims.1 < 413) {
            return Err(problem(
                "MIN_DIMENSIONS_NOT_FIXABLE",
                "无法满足固定 295×413 下限，已保留原件",
                json!({}),
            ));
        }
        let resized = original.resize_exact(dims.0, dims.1, FilterType::Lanczos3);
        let output = if format != Format::Png {
            white(&resized)
        } else {
            resized
        };
        let quality = if ratio {
            [100, 75, 50, 50, 50][index]
        } else {
            [100, 85, 70, 60, 50][index]
        };
        let mut buffer = Cursor::new(Vec::new());
        if format == Format::Jpeg {
            JpegEncoder::new_with_quality(&mut buffer, quality)
                .encode_image(&output)
                .map_err(|_| problem("ENCODE_FAILED", "JPEG 编码失败", json!({})))?;
        } else {
            output
                .write_to(&mut buffer, format.image())
                .map_err(|_| problem("ENCODE_FAILED", "图片编码失败", json!({})))?;
        }
        attempts += 1;
        drop(output);
        let encoded = buffer.into_inner();
        let (_, verified) =
            decode::decode(&encoded, &format!("output.{}", format.ext())).map_err(|_| {
                problem(
                    "CANDIDATE_INVALID",
                    "候选图片无法通过完整解码验证",
                    json!({}),
                )
            })?;
        if rules::inspect(&verified, rule).status == "passed" {
            return Ok(Candidate {
                bytes: encoded,
                info: verified,
                attempts,
            });
        }
        let size = encoded.len() as u64;
        if rule.min_bytes.is_some_and(|min| size < min) {
            break;
        }
        if !ratio {
            if format != Format::Jpeg {
                break;
            }
            continue;
        }
        if format == Format::Jpeg && index < 2 {
            continue;
        }
        let Some(max) = rule.max_bytes else {
            break;
        };
        if size <= max {
            break;
        }
        let factor = ((max as f64 / size as f64).sqrt() * 0.95).clamp(0.05, 0.95);
        let g = &rule.geometry;
        let min_dims = (
            295.max(rules::rounded(413 * g.width as u64, g.height as u64)),
            413.max(rules::rounded(295 * g.height as u64, g.width as u64)),
        );
        let proposed = rules::fit(
            ((dims.0 as f64 * factor).floor() as u32).max(min_dims.0),
            ((dims.1 as f64 * factor).floor() as u32).max(min_dims.1),
            g,
        );
        if proposed == dims
            || proposed.0 > dims.0
            || proposed.1 > dims.1
            || proposed.0 < 295
            || proposed.1 < 413
        {
            break;
        }
        dims = proposed;
    }
    Err(problem(
        "RULES_UNSATISFIABLE",
        "在最多 5 次尝试及画质、尺寸下限内无法同时达标，原件保留",
        json!({"attempts":attempts}),
    ))
}
