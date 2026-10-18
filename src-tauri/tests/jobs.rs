use image::{DynamicImage, Rgb, RgbImage};
use image_transformer_lib::{jobs::Job, model::*, scan};
use std::fs;
fn setup() -> (tempfile::TempDir, SourceData, RuleSet) {
    let dir = tempfile::tempdir().unwrap();
    DynamicImage::ImageRgb8(RgbImage::from_pixel(600, 500, Rgb([20, 60, 90])))
        .save(dir.path().join("a.png"))
        .unwrap();
    let source = scan::source(dir.path().into(), None).unwrap();
    let rule = RuleSet {
        min_bytes: None,
        max_bytes: None,
        geometry: Geometry {
            mode: GeometryMode::Exact,
            width: 295,
            height: 413,
        },
        allowed_formats: vec![Format::Jpeg],
    };
    (dir, source, rule)
}
#[test]
fn one_use_plan_and_counts_match_real_files() {
    let (dir, source, rule) = setup();
    let job = Job::new(source, rule, None);
    job.run_scan();
    assert_eq!(job.snapshot().state, "ready");
    assert_eq!(job.snapshot().scan.noncompliant, 1);
    let plan = job.prepare().unwrap();
    let id = plan.plan_id.unwrap();
    job.start_processing(&id, None).unwrap();
    assert!(job.start_processing(&id, None).is_err());
    job.run_processing();
    let s = job.snapshot();
    assert_eq!(s.state, "completed");
    let c = s.processing.unwrap();
    assert_eq!(c.scope, 1);
    assert_eq!(c.succeeded, 1);
    assert_eq!(c.queued + c.running + c.awaiting_commit, 0);
    assert!(dir.path().join("a.jpg").exists());
    assert!(!dir.path().join("a.png").exists());
    assert!(s.can_release);
}
#[test]
fn new_plan_invalidates_old_and_cancel_before_process_keeps_source() {
    let (dir, source, rule) = setup();
    let original = fs::read(dir.path().join("a.png")).unwrap();
    let job = Job::new(source, rule, None);
    job.run_scan();
    let old = job.prepare().unwrap().plan_id.unwrap();
    let new = job.prepare().unwrap().plan_id.unwrap();
    assert!(job.start_processing(&old, None).is_err());
    job.start_processing(&new, None).unwrap();
    assert_eq!(job.request_cancel(), "requested");
    job.run_processing();
    assert_eq!(job.snapshot().state, "cancelled");
    assert_eq!(fs::read(dir.path().join("a.png")).unwrap(), original);
    assert_eq!(job.snapshot().processing.unwrap().cancelled, 1);
}
#[test]
fn no_work_plan_and_stored_rule_snapshot() {
    let (_dir, source, mut rule) = setup();
    rule.min_bytes = Some(100_000_000);
    let job = Job::new(source, rule.clone(), None);
    rule.min_bytes = None;
    job.run_scan();
    let plan = job.prepare().unwrap();
    assert!(plan.plan_id.is_none());
    assert_eq!(plan.skipped_count, 1);
    assert_eq!(job.snapshot().rule_snapshot.min_bytes, Some(100_000_000));
}
