use image::{DynamicImage, Rgb, RgbImage};
use image_transformer_lib::{archive, commit, decode, imaging, model::*, scan};
use std::{
    fs,
    io::{Cursor, Read, Write},
    sync::atomic::AtomicBool,
};
fn png() -> Vec<u8> {
    let mut c = Cursor::new(vec![]);
    DynamicImage::ImageRgb8(RgbImage::from_pixel(600, 500, Rgb([30, 50, 90])))
        .write_to(&mut c, image::ImageFormat::Png)
        .unwrap();
    c.into_inner()
}
fn rule() -> RuleSet {
    RuleSet {
        min_bytes: None,
        max_bytes: None,
        geometry: Geometry {
            mode: GeometryMode::Exact,
            width: 295,
            height: 413,
        },
        allowed_formats: vec![Format::Jpeg],
    }
}
fn items(source: &SourceData) -> Vec<StoredImage> {
    let mut v = vec![];
    scan::run(source, &rule(), &AtomicBool::new(false), |u| {
        if let scan::Update::Image(i) = u {
            v.push(*i)
        }
    })
    .unwrap();
    v
}
#[test]
fn converted_file_commits_then_removes_old() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.png");
    fs::write(&path, png()).unwrap();
    let source = scan::source(path.clone(), None).unwrap();
    let item = items(&source).remove(0);
    let candidate = imaging::candidate(
        &fs::read(&path).unwrap(),
        "a.png",
        &rule(),
        &AtomicBool::new(false),
    )
    .unwrap_or_else(|p| panic!("{}", p.message));
    let result = commit::image(&item, candidate, &AtomicBool::new(false)).unwrap();
    assert_eq!(result.status, "succeeded");
    assert!(!path.exists());
    assert!(path.with_extension("jpg").exists());
}
#[test]
fn conflict_and_cancel_preserve_original() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.png");
    fs::write(&path, png()).unwrap();
    fs::write(path.with_extension("jpg"), b"do not replace").unwrap();
    let source = scan::source(path.clone(), None).unwrap();
    let item = items(&source).remove(0);
    let before = fs::read(&path).unwrap();
    let candidate = imaging::candidate(&before, "a.png", &rule(), &AtomicBool::new(false))
        .unwrap_or_else(|p| panic!("{}", p.message));
    assert_eq!(
        commit::image(&item, candidate, &AtomicBool::new(false))
            .unwrap_err()
            .code,
        "OUTPUT_NAME_CONFLICT"
    );
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(
        fs::read(path.with_extension("jpg")).unwrap(),
        b"do not replace"
    );
    fs::remove_file(path.with_extension("jpg")).unwrap();
    let candidate = imaging::candidate(&before, "a.png", &rule(), &AtomicBool::new(false))
        .unwrap_or_else(|p| panic!("{}", p.message));
    assert_eq!(
        commit::image(&item, candidate, &AtomicBool::new(true))
            .unwrap_err()
            .code,
        "CANCELLED"
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}
#[test]
fn zip_updates_only_after_whole_commit_and_preserves_content() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    z.add_directory("empty/", opts).unwrap();
    z.start_file("sub/a.png", opts).unwrap();
    z.write_all(&png()).unwrap();
    z.start_file("notes.txt", opts).unwrap();
    z.write_all(b"preserve").unwrap();
    z.finish().unwrap();
    let source = scan::source(path.clone(), None).unwrap();
    let entries = items(&source);
    let hash = commit::file_digest(&path).unwrap();
    let mut statuses = vec![];
    assert!(archive::process(
        &source,
        hash,
        &entries,
        &rule(),
        &AtomicBool::new(false),
        |p| if let archive::Progress::Item(_, r) = p {
            statuses.push(r.status)
        }
    )
    .unwrap());
    assert_eq!(statuses, vec!["running", "awaiting_commit", "succeeded"]);
    let mut z = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
    assert!(z.by_name("empty/").unwrap().is_dir());
    let mut text = String::new();
    z.by_name("notes.txt")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "preserve");
    let mut bytes = vec![];
    z.by_name("sub/a.jpg")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let (_, info) = decode::decode(&bytes, "a.jpg").unwrap();
    assert_eq!((info.width, info.height), (Some(295), Some(413)));
}
#[test]
fn zip_cancel_keeps_original_hash() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    z.start_file("a.png", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(&png()).unwrap();
    z.finish().unwrap();
    let source = scan::source(path.clone(), None).unwrap();
    let entries = items(&source);
    let hash = commit::file_digest(&path).unwrap();
    assert_eq!(
        archive::process(
            &source,
            hash,
            &entries,
            &rule(),
            &AtomicBool::new(true),
            |_| {}
        )
        .unwrap_err()
        .code,
        "CANCELLED"
    );
    assert_eq!(hash, commit::file_digest(&path).unwrap());
}
