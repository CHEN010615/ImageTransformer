use image::{DynamicImage, Rgb, RgbImage};
use image_transformer_lib::{decode, model::*, presets::*, rules, scan};
use std::{
    io::{Cursor, Write},
    sync::atomic::AtomicBool,
};
fn rule() -> RuleSet {
    RuleSet {
        min_bytes: None,
        max_bytes: None,
        geometry: Geometry {
            mode: GeometryMode::Ratio,
            width: 1,
            height: 1,
        },
        allowed_formats: vec![Format::Jpeg, Format::Png, Format::Bmp],
    }
}
fn png(w: u32, h: u32) -> Vec<u8> {
    let im = DynamicImage::ImageRgb8(RgbImage::from_pixel(w, h, Rgb([30, 90, 170])));
    let mut out = Cursor::new(vec![]);
    im.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}
#[test]
fn ratio_fit_and_fixed_floor() {
    let g = Geometry {
        mode: GeometryMode::Ratio,
        width: 2,
        height: 3,
    };
    assert_eq!(rules::fit(1200, 800, &g), (533, 800));
    let mut r = rule();
    r.geometry = Geometry {
        mode: GeometryMode::Ratio,
        width: 4,
        height: 3,
    };
    let (_, info) = decode::decode(&png(400, 300), "small.png").unwrap();
    assert!(rules::inspect(&info, &r)
        .failures
        .iter()
        .any(|p| p.code == "DIMENSIONS_BELOW_MIN"));
    assert!(rules::skip_reason(&info, &r).is_some());
    r.geometry = Geometry {
        mode: GeometryMode::Exact,
        width: 100,
        height: 100,
    };
    assert!(rules::skip_reason(&info, &r).is_none());
}
#[test]
fn inclusive_bytes_null_zero_and_format_order() {
    let (_, info) = decode::decode(&png(600, 600), "x.png").unwrap();
    let n = info.bytes.unwrap();
    let mut r = rule();
    r.min_bytes = Some(n);
    r.max_bytes = Some(n);
    assert_eq!(rules::inspect(&info, &r).status, "passed");
    r.max_bytes = Some(0);
    r.min_bytes = None;
    assert!(rules::inspect(&info, &r)
        .failures
        .iter()
        .any(|p| p.code == "SIZE_ABOVE_MAX"));
    r.allowed_formats = vec![Format::Jpeg, Format::Png];
    assert_eq!(rules::target_format(&info, &r), Format::Png);
    r.allowed_formats = vec![Format::Bmp, Format::Jpeg];
    assert_eq!(rules::target_format(&info, &r), Format::Bmp);
}
#[test]
fn low_bytes_keeps_all_reasons_and_skips() {
    let (_, info) = decode::decode(&png(600, 500), "x.png").unwrap();
    let mut r = rule();
    r.min_bytes = Some(info.bytes.unwrap() + 1);
    r.allowed_formats = vec![Format::Jpeg];
    let inspection = rules::inspect(&info, &r);
    assert_eq!(inspection.failures.len(), 3);
    assert_eq!(
        rules::skip_reason(&info, &r).unwrap().code,
        "BELOW_MIN_NOT_FIXABLE"
    );
}
#[test]
fn validates_and_normalizes_rules() {
    let mut r = rule();
    r.geometry.width = 6;
    r.geometry.height = 4;
    let normalized = rules::validate(r.clone()).unwrap();
    assert_eq!(normalized.geometry.width, 3);
    assert_eq!(normalized.geometry.height, 2);
    r.allowed_formats = vec![Format::Jpeg, Format::Jpeg];
    assert!(rules::validate(r).is_err());
    assert!(serde_json::from_str::<RuleSet>(r#"{"minBytes":null,"maxBytes":null,"geometry":{"mode":"ratio","width":1,"height":1},"allowedFormats":["jpeg"],"unknown":1}"#).is_err());
}
#[test]
fn persisted_rules_reload_and_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Presets::new(dir.path().join("rules.json"));
    assert_eq!(store.list().unwrap().store_revision, 0);
    let saved = store
        .save(SaveRequest {
            mode: "create".into(),
            expected_store_revision: 0,
            rule_id: None,
            expected_revision: None,
            name: " 一寸 ".into(),
            rule: rule(),
        })
        .unwrap();
    let data = store.list().unwrap();
    assert_eq!(data.rules[0].name, "一寸");
    assert_eq!(data.store_revision, 1);
    assert!(store
        .save(SaveRequest {
            mode: "create".into(),
            expected_store_revision: 0,
            rule_id: None,
            expected_revision: None,
            name: "old".into(),
            rule: rule()
        })
        .is_err());
    let mut reloaded = Presets::new(store.path.clone());
    assert_eq!(reloaded.list().unwrap().rules.len(), 1);
    store
        .delete(DeleteRequest {
            rule_id: saved["savedRule"]["id"].as_str().unwrap().into(),
            expected_revision: 1,
            expected_store_revision: 1,
        })
        .unwrap();
    assert!(store.list().unwrap().rules.is_empty());
}
#[test]
fn corrupt_rules_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rules.json");
    std::fs::write(&path, b"broken").unwrap();
    let mut store = Presets::new(path.clone());
    assert!(store.list().is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"broken");
}
#[test]
fn scans_nested_directory_and_sniffs_extensions() {
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("中文");
    std::fs::create_dir(&sub).unwrap();
    std::fs::write(sub.join("actual.data"), png(600, 600)).unwrap();
    std::fs::write(sub.join("broken.jpg"), b"not an image").unwrap();
    std::fs::write(sub.join("notes.txt"), b"notes").unwrap();
    let source = scan::source(dir.path().into(), None).unwrap();
    let mut records = vec![];
    scan::run(&source, &rule(), &AtomicBool::new(false), |u| {
        if let scan::Update::Image(i) = u {
            records.push(i.record)
        }
    })
    .unwrap();
    assert_eq!(records.len(), 2);
    assert!(records.iter().any(|r| r.inspection.status == "unreadable"));
    assert!(records.iter().any(|r| r
        .inspection
        .warnings
        .iter()
        .any(|p| p.code == "EXTENSION_MISMATCH")));
}
#[test]
fn zip_scan_and_path_rejection() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("图片.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    zip.add_directory("目录/", opts).unwrap();
    zip.start_file("目录/a.png", opts).unwrap();
    zip.write_all(&png(600, 600)).unwrap();
    zip.start_file("readme.txt", opts).unwrap();
    zip.write_all(b"keep").unwrap();
    zip.finish().unwrap();
    let src = scan::source(path, None).unwrap();
    let mut count = 0;
    scan::run(&src, &rule(), &AtomicBool::new(false), |u| {
        if matches!(u, scan::Update::Image(_)) {
            count += 1
        }
    })
    .unwrap();
    assert_eq!(count, 1);
    let unsafe_path = dir.path().join("unsafe.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&unsafe_path).unwrap());
    zip.start_file("../bad.png", opts).unwrap();
    zip.write_all(&png(600, 600)).unwrap();
    zip.finish().unwrap();
    let src = scan::source(unsafe_path, None).unwrap();
    assert!(scan::run(&src, &rule(), &AtomicBool::new(false), |_| {}).is_err());
}
#[test]
fn cancelled_scan_does_not_read_all() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.png"), png(600, 600)).unwrap();
    let src = scan::source(dir.path().into(), None).unwrap();
    assert_eq!(
        scan::run(&src, &rule(), &AtomicBool::new(true), |_| panic!(
            "should not report images"
        ))
        .unwrap_err()
        .code,
        "CANCELLED"
    );
}

#[test]
fn disguised_unsupported_file_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake.jpg");
    std::fs::write(&path, b"GIF89a1234567890").unwrap();
    assert_eq!(
        scan::source(path, None).unwrap_err().code,
        "UNSUPPORTED_SOURCE"
    );
    let source = scan::source(dir.path().into(), None).unwrap();
    let mut records = vec![];
    scan::run(&source, &rule(), &AtomicBool::new(false), |u| {
        if let scan::Update::Image(i) = u {
            records.push(i.record)
        }
    })
    .unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].inspection.status, "unreadable");
}
#[test]
fn special_variants_are_rejected() {
    let mut animated = png(600, 600);
    animated.splice(8..8, [0, 0, 0, 0, b'a', b'c', b'T', b'L', 0, 0, 0, 0]);
    assert_eq!(
        decode::decode(&animated, "animated.png").unwrap_err().code,
        "UNSUPPORTED_IMAGE_VARIANT"
    );
    let cmyk = [
        0xff, 0xd8, 0xff, 0xc0, 0, 20, 8, 0, 100, 0, 100, 4, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0, 4,
        0x11, 0, 0xff, 0xd9,
    ];
    assert_eq!(
        decode::decode(&cmyk, "cmyk.jpg").unwrap_err().code,
        "UNSUPPORTED_IMAGE_VARIANT"
    );
    let large = image::DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(
        10,
        10,
        image::Rgb([300u16, 400, 500]),
    ));
    let mut bytes = Cursor::new(vec![]);
    large.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    assert_eq!(
        decode::decode(bytes.get_ref(), "16bit.png")
            .unwrap_err()
            .code,
        "UNSUPPORTED_IMAGE_VARIANT"
    );
}
#[test]
fn oversized_rule_store_stays_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rules.json");
    let file = std::fs::File::create(&path).unwrap();
    file.set_len(3 * 1024 * 1024).unwrap();
    let mut presets = Presets::new(path.clone());
    assert_eq!(presets.list().unwrap_err().code, "RULE_STORE_CORRUPT");
    assert_eq!(std::fs::metadata(path).unwrap().len(), 3 * 1024 * 1024);
}
