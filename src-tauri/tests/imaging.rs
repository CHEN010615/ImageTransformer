use image::{DynamicImage, Rgb, RgbImage, Rgba, RgbaImage};
use image_transformer_lib::{decode, imaging, model::*, rules};
use std::{io::Cursor, sync::atomic::AtomicBool};
fn encode(image: DynamicImage) -> Vec<u8> {
    let mut c = Cursor::new(vec![]);
    image.write_to(&mut c, image::ImageFormat::Png).unwrap();
    c.into_inner()
}
fn rule(mode: GeometryMode, w: u32, h: u32, formats: Vec<Format>) -> RuleSet {
    RuleSet {
        min_bytes: None,
        max_bytes: None,
        geometry: Geometry {
            mode,
            width: w,
            height: h,
        },
        allowed_formats: formats,
    }
}
#[test]
fn stretches_within_original_and_obeys_floor() {
    let input = encode(DynamicImage::ImageRgb8(RgbImage::from_pixel(
        1200,
        800,
        Rgb([50, 80, 140]),
    )));
    let r = rule(GeometryMode::Ratio, 2, 3, vec![Format::Jpeg]);
    let out = imaging::candidate(&input, "a.png", &r, &AtomicBool::new(false))
        .unwrap_or_else(|p| panic!("{}", p.message));
    assert_eq!((out.info.width, out.info.height), (Some(533), Some(800)));
    assert_eq!(rules::inspect(&out.info, &r).status, "passed");
    let small = encode(DynamicImage::ImageRgb8(RgbImage::from_pixel(
        400,
        300,
        Rgb([0, 0, 0]),
    )));
    assert_eq!(
        imaging::candidate(
            &small,
            "a.png",
            &rule(GeometryMode::Ratio, 4, 3, vec![Format::Png]),
            &AtomicBool::new(false)
        )
        .err()
        .unwrap()
        .code,
        "MIN_DIMENSIONS_NOT_FIXABLE"
    );
}
#[test]
fn alpha_composited_white_and_png_keeps_alpha() {
    let input = encode(DynamicImage::ImageRgba8(RgbaImage::from_pixel(
        500,
        500,
        Rgba([255, 0, 0, 0]),
    )));
    for f in [Format::Jpeg, Format::Bmp] {
        let out = imaging::candidate(
            &input,
            "a.png",
            &rule(GeometryMode::Exact, 295, 413, vec![f]),
            &AtomicBool::new(false),
        )
        .unwrap_or_else(|p| panic!("{}", p.message));
        let (im, _) = decode::decode(&out.bytes, "a.jpg").unwrap();
        let rgb = im.to_rgb8();
        let p = rgb.get_pixel(10, 10);
        assert!(p[0] > 250 && p[1] > 250 && p[2] > 250);
    }
    let out = imaging::candidate(
        &input,
        "a.png",
        &rule(GeometryMode::Exact, 295, 413, vec![Format::Png]),
        &AtomicBool::new(false),
    )
    .unwrap_or_else(|p| panic!("{}", p.message));
    assert_eq!(out.info.has_alpha, Some(true));
}
#[test]
fn fixed_size_never_shrinks_and_budget_at_most_five() {
    let input = encode(DynamicImage::ImageRgb8(RgbImage::from_fn(
        600,
        600,
        |x, y| Rgb([(x % 256) as u8, (y % 256) as u8, ((x * y) % 256) as u8]),
    )));
    let mut r = rule(GeometryMode::Exact, 295, 413, vec![Format::Jpeg]);
    r.max_bytes = Some(1);
    let err = imaging::candidate(&input, "a.png", &r, &AtomicBool::new(false))
        .err()
        .unwrap();
    assert_eq!(err.code, "RULES_UNSATISFIABLE");
    assert_eq!(err.details["attempts"], 5);
    r.min_bytes = Some(input.len() as u64 + 1);
    r.max_bytes = None;
    assert_eq!(
        imaging::candidate(&input, "a.png", &r, &AtomicBool::new(false))
            .err()
            .unwrap()
            .code,
        "BELOW_MIN_NOT_FIXABLE"
    );
}
#[test]
fn cancelled_candidate_never_encodes() {
    let input = encode(DynamicImage::ImageRgb8(RgbImage::from_pixel(
        600,
        600,
        Rgb([0, 0, 0]),
    )));
    assert_eq!(
        imaging::candidate(
            &input,
            "a.png",
            &rule(GeometryMode::Ratio, 1, 1, vec![Format::Jpeg]),
            &AtomicBool::new(true)
        )
        .err()
        .unwrap()
        .code,
        "CANCELLED"
    );
}
