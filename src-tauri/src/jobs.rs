use crate::{archive, commit, decode, imaging, model::*, rules, scan};
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::ipc::Channel;

pub struct JobData {
    pub snapshot: JobSnapshot,
    pub source: SourceData,
    pub items: Vec<StoredImage>,
    pub issues: Vec<SourceIssue>,
    pub plan: Option<ProcessingPlan>,
    pub skips: HashMap<String, Problem>,
    pub source_digest: Option<[u8; 32]>,
    channel: Option<Channel<JobEvent>>,
    connected: bool,
    last_emit: Instant,
}
pub struct Job {
    pub data: Mutex<JobData>,
    pub cancel: AtomicBool,
}
fn count(c: &mut ProcessingCounts, status: &str, add: bool) {
    let target = match status {
        "queued" => &mut c.queued,
        "running" => &mut c.running,
        "awaiting_commit" => &mut c.awaiting_commit,
        "succeeded" => &mut c.succeeded,
        "unachievable" => &mut c.unachievable,
        "failed" => &mut c.failed,
        "skipped" => &mut c.skipped,
        "cancelled" => &mut c.cancelled,
        "partial" => &mut c.partial,
        _ => return,
    };
    if add {
        *target += 1
    } else {
        *target = target.saturating_sub(1);
    }
}
impl Job {
    pub fn new(source: SourceData, rule: RuleSet, channel: Option<Channel<JobEvent>>) -> Arc<Self> {
        let now = now();
        let zip = source.view.kind == SourceKind::Zip;
        Arc::new(Self {
            cancel: AtomicBool::new(false),
            data: Mutex::new(JobData {
                snapshot: JobSnapshot {
                    job_id: id("job"),
                    source: source.view.clone(),
                    rule_snapshot: rule,
                    processing_policy_version: POLICY.into(),
                    state: "scanning".into(),
                    phase: "scan".into(),
                    revision: 0,
                    results_revision: 0,
                    issues_revision: 0,
                    last_event_seq: 0,
                    scan_complete: false,
                    scan_coverage: "unknown".into(),
                    scan: ScanCounts::default(),
                    processing: None,
                    current_plan_id: None,
                    cancel_requested: false,
                    can_cancel: true,
                    can_prepare: false,
                    can_release: false,
                    source_commit: if zip { "not_started" } else { "not_applicable" }.into(),
                    terminal_error: None,
                    created_at: now.clone(),
                    updated_at: now,
                    finished_at: None,
                },
                source,
                items: vec![],
                issues: vec![],
                plan: None,
                skips: HashMap::new(),
                source_digest: None,
                channel,
                connected: true,
                last_emit: Instant::now() - Duration::from_secs(1),
            }),
        })
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, JobData> {
        self.data.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn changed(&self, d: &mut JobData, force: bool) {
        let s = &mut d.snapshot;
        s.revision += 1;
        s.updated_at = now();
        s.cancel_requested = self.cancel.load(Ordering::Relaxed);
        s.can_cancel = matches!(s.state.as_str(), "scanning" | "preparing" | "processing")
            && !s.cancel_requested;
        s.can_prepare = s.state == "ready"
            && s.scan_complete
            && s.scan.noncompliant > 0
            && !d.issues.iter().any(|i| i.blocks_processing);
        s.can_release = matches!(
            s.state.as_str(),
            "ready" | "completed" | "cancelled" | "failed"
        );
        if force || d.last_emit.elapsed() >= Duration::from_millis(100) {
            s.last_event_seq += 1;
            let event = JobEvent {
                job_id: s.job_id.clone(),
                seq: s.last_event_seq,
                kind: if matches!(s.state.as_str(), "completed" | "cancelled" | "failed") {
                    "terminal"
                } else if force {
                    "state_changed"
                } else {
                    "progress"
                }
                .into(),
                snapshot: s.clone(),
            };
            if let Some(channel) = &d.channel {
                if channel.send(event).is_err() {
                    d.connected = false;
                    if !s.can_release {
                        self.cancel.store(true, Ordering::Relaxed);
                    }
                }
            }
            d.last_emit = Instant::now();
        }
    }
    pub fn snapshot(&self) -> JobSnapshot {
        self.lock().snapshot.clone()
    }
    pub fn request_cancel(&self) -> &'static str {
        let mut d = self.lock();
        if d.snapshot.state == "cancelling" {
            return "already_requested";
        }
        if !matches!(
            d.snapshot.state.as_str(),
            "scanning" | "preparing" | "processing"
        ) {
            return "no_op";
        }
        self.cancel.store(true, Ordering::Relaxed);
        d.snapshot.state = "cancelling".into();
        d.plan = None;
        d.snapshot.current_plan_id = None;
        self.changed(&mut d, true);
        "requested"
    }
    pub fn run_scan(&self) {
        let (source, rule) = {
            let mut d = self.lock();
            self.changed(&mut d, true);
            (d.source.clone(), d.snapshot.rule_snapshot.clone())
        };
        let scanned =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), ApiError> {
                if source.view.kind == SourceKind::Zip {
                    self.lock().source_digest = Some(
                        commit::file_digest(&source.path).map_err(|p| error(&p.code, p.message))?,
                    );
                }
                scan::run(&source, &rule, &self.cancel, |update| {
                    let mut d = self.lock();
                    match update {
                        scan::Update::Image(item) => {
                            let s = &mut d.snapshot.scan;
                            s.discovered += 1;
                            s.inspected += 1;
                            match item.record.inspection.status.as_str() {
                                "passed" => s.passed += 1,
                                "noncompliant" => s.noncompliant += 1,
                                _ => s.unreadable += 1,
                            };
                            d.items.push(*item);
                            d.snapshot.results_revision += 1;
                        }
                        scan::Update::Issue(issue) => {
                            if d.issues.len() < 1000 {
                                d.issues.push(issue);
                                d.snapshot.issues_revision += 1;
                                d.snapshot.scan.source_issues = d.issues.len();
                            }
                        }
                        scan::Update::Ignored => d.snapshot.scan.ignored_entries += 1,
                    }
                    self.changed(&mut d, false);
                })?;
                if source.view.kind == SourceKind::Zip {
                    let hash = self.lock().source_digest;
                    commit::ensure_source(&source.path, hash)
                        .map_err(|p| error(&p.code, p.message))?;
                }
                Ok(())
            }))
            .unwrap_or_else(|_| Err(error("INTERNAL_ERROR", "检测异常终止，原件未修改")));
        let mut d = self.lock();
        d.snapshot.phase = "idle".into();
        d.snapshot.scan_coverage = if d.issues.is_empty() {
            "complete"
        } else {
            "partial"
        }
        .into();
        match scanned {
            Ok(()) if !self.cancel.load(Ordering::Relaxed) => {
                d.snapshot.state = "ready".into();
                d.snapshot.scan_complete = true;
            }
            Ok(()) => {
                d.snapshot.state = "cancelled".into();
                d.snapshot.finished_at = Some(now());
                d.snapshot.scan_coverage = "partial".into();
            }
            Err(e) => {
                d.snapshot.state = if e.code == "CANCELLED" {
                    "cancelled"
                } else {
                    "failed"
                }
                .into();
                d.snapshot.finished_at = Some(now());
                d.snapshot.scan_coverage = "partial".into();
                if e.code != "CANCELLED" {
                    d.snapshot.terminal_error = Some(e);
                }
            }
        }
        self.changed(&mut d, true);
    }
    pub fn prepare(&self) -> Result<ProcessingPlan, ApiError> {
        let (items, source, rule, source_digest, revision, job_id) = {
            let mut d = self.lock();
            if d.snapshot.state != "ready" || !d.snapshot.scan_complete {
                return Err(error("JOB_STATE_CONFLICT", "请等待完整检测结束"));
            }
            d.plan = None;
            d.skips.clear();
            d.snapshot.current_plan_id = None;
            d.snapshot.state = "preparing".into();
            d.snapshot.phase = "prepare".into();
            self.changed(&mut d, true);
            (
                d.items.clone(),
                d.source.clone(),
                d.snapshot.rule_snapshot.clone(),
                d.source_digest,
                d.snapshot.results_revision,
                d.snapshot.job_id.clone(),
            )
        };
        let prepared = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut blocking = vec![];
            let mut names = vec![];
            if source.view.kind == SourceKind::Zip {
                if let Err(p) = commit::ensure_source(&source.path, source_digest) {
                    blocking.push(p);
                } else {
                    let z = zip::ZipArchive::new(
                        std::fs::File::open(&source.path)
                            .map_err(|_| error("ZIP_INVALID", "ZIP 不可读"))?,
                    )
                    .map_err(|_| error("ZIP_INVALID", "ZIP 无效"))?;
                    names = scan::zip_names(&z)?;
                }
            }
            let candidates: Vec<_> = items
                .iter()
                .filter(|i| i.record.inspection.status == "noncompliant")
                .collect();
            let target_for = |i: &StoredImage| {
                let f = rules::target_format(&i.record.original, &rule);
                if i.record.original.actual_format == Some(f) {
                    i.record.location.clone()
                } else {
                    i.record.location.with_extension(f)
                }
            };
            let mut target_counts = HashMap::<String, usize>::new();
            for item in &candidates {
                if rules::skip_reason(&item.record.original, &rule).is_none() {
                    *target_counts
                        .entry(target_for(item).name().to_lowercase())
                        .or_default() += 1;
                }
            }
            let mut skips = HashMap::new();
            let mut formats = [0usize; 3];
            let (mut conversions, mut geometry, mut white) = (0, 0, 0);
            for item in &candidates {
                commit::cancelled(&self.cancel).map_err(|p| error(&p.code, p.message))?;
                let target = target_for(item);
                let f = rules::target_format(&item.record.original, &rule);
                let mut reason = rules::skip_reason(&item.record.original, &rule);
                if reason.is_none() && source.view.kind != SourceKind::Zip {
                    reason = commit::ensure_source(&item.path, item.digest).err();
                }
                let converted = item.record.original.actual_format != Some(f);
                let occupied = if source.view.kind == SourceKind::Zip {
                    names.iter().enumerate().any(|(index, n)| {
                        Some(index) != item.entry_index && n.eq_ignore_ascii_case(target.name())
                    })
                } else {
                    converted && item.path.with_extension(f.ext()).exists()
                };
                if reason.is_none()
                    && (occupied
                        || target_counts
                            .get(&target.name().to_lowercase())
                            .copied()
                            .unwrap_or(0)
                            > 1)
                {
                    reason = Some(problem(
                        "OUTPUT_NAME_CONFLICT",
                        "目标名称已存在或多个图片使用同一目标，已跳过",
                        json!({"targetDisplayPath":target.display()}),
                    ));
                }
                if let Some(p) = reason {
                    skips.insert(item.record.item_id.clone(), p);
                } else {
                    formats[match f {
                        Format::Jpeg => 0,
                        Format::Png => 1,
                        Format::Bmp => 2,
                    }] += 1;
                    if converted {
                        conversions += 1;
                    }
                    if item
                        .record
                        .inspection
                        .failures
                        .iter()
                        .any(|p| p.code == "DIMENSION_MISMATCH" || p.code == "RATIO_MISMATCH")
                    {
                        geometry += 1;
                    }
                    if item.record.original.has_alpha == Some(true) && f != Format::Png {
                        white += 1;
                    }
                }
            }
            let eligible = candidates.len() - skips.len();
            let mut reasons = std::collections::BTreeMap::<String, usize>::new();
            for p in skips.values() {
                *reasons.entry(p.code.clone()).or_default() += 1;
            }
            let mut warnings = vec![
                "OVERWRITE_ORIGINALS".into(),
                "STRETCH_DISTORTION".into(),
                "FIRST_ALLOWED_FORMAT".into(),
            ];
            if source.view.kind == SourceKind::Zip {
                warnings.push("ZIP_REPLACEMENT".into());
            }
            if white > 0 {
                warnings.push("WHITE_BACKGROUND".into());
            }
            let plan = ProcessingPlan {
                plan_id: if eligible > 0 && blocking.is_empty() {
                    Some(id("plan"))
                } else {
                    None
                },
                job_id,
                based_on_results_revision: revision,
                processing_policy_version: POLICY.into(),
                created_at: now(),
                scope_count: candidates.len(),
                eligible_count: eligible,
                skipped_count: skips.len(),
                skip_reasons: reasons
                    .into_iter()
                    .map(|(code, count)| json!({"code":code,"count":count}))
                    .collect(),
                conversion_count: conversions,
                geometry_change_count: geometry,
                white_composite_count: white,
                default_target_format: rule.allowed_formats[0],
                output_format_counts: [Format::Jpeg, Format::Png, Format::Bmp]
                    .into_iter()
                    .zip(formats)
                    .filter(|(_, n)| *n > 0)
                    .map(|(format, count)| json!({"format":format,"count":count}))
                    .collect(),
                warnings,
                blocking_problems: blocking,
            };
            Ok::<_, ApiError>((plan, skips))
        }))
        .unwrap_or_else(|_| Err(error("INTERNAL_ERROR", "处理准备异常终止，原件未修改")));
        let mut d = self.lock();
        d.snapshot.phase = "idle".into();
        if self.cancel.load(Ordering::Relaxed) {
            d.snapshot.state = "cancelled".into();
            d.snapshot.finished_at = Some(now());
            self.changed(&mut d, true);
            return Err(error("CANCELLED", "处理准备已取消"));
        }
        d.snapshot.state = "ready".into();
        match prepared {
            Ok((plan, skips)) => {
                d.snapshot.current_plan_id = plan.plan_id.clone();
                d.plan = Some(plan.clone());
                d.skips = skips;
                self.changed(&mut d, true);
                Ok(plan)
            }
            Err(e) => {
                self.changed(&mut d, true);
                Err(e)
            }
        }
    }
    pub fn start_processing(
        &self,
        plan_id: &str,
        channel: Option<Channel<JobEvent>>,
    ) -> Result<(), ApiError> {
        let mut d = self.lock();
        if d.snapshot.state != "ready" {
            return Err(error(
                "JOB_STATE_CONFLICT",
                "此任务已开始或已结束，不能重复处理",
            ));
        }
        let p = d
            .plan
            .as_ref()
            .filter(|p| p.plan_id.as_deref() == Some(plan_id))
            .ok_or_else(|| error("PLAN_STALE", "处理计划已失效，请重新准备"))?;
        if p.based_on_results_revision != d.snapshot.results_revision {
            return Err(error("PLAN_STALE", "检测结果已变化"));
        }
        self.changed(&mut d, true);
        if !d.connected {
            return Err(error("CHANNEL_UNAVAILABLE", "界面连接已失效，请重新检测"));
        }
        d.channel = channel;
        let skips = d.skips.clone();
        let rule = d.snapshot.rule_snapshot.clone();
        let mut counts = ProcessingCounts::default();
        for item in &mut d.items {
            if item.record.inspection.status == "noncompliant" {
                counts.scope += 1;
                item.record.processing = if let Some(p) = skips.get(&item.record.item_id) {
                    commit::result_for_problem(p.clone())
                } else {
                    ProcessingResult::new("queued")
                };
                item.record.processing.target_format =
                    Some(rules::target_format(&item.record.original, &rule));
                count(&mut counts, &item.record.processing.status, true);
            }
        }
        d.snapshot.processing = Some(counts);
        d.snapshot.state = "processing".into();
        d.snapshot.phase = "transform".into();
        d.snapshot.current_plan_id = None;
        d.snapshot.results_revision += 1;
        d.plan = None;
        d.skips.clear();
        self.changed(&mut d, true);
        Ok(())
    }
    fn item_result(&self, item_id: &str, result: ProcessingResult) {
        let mut d = self.lock();
        if let Some(index) = d.items.iter().position(|i| i.record.item_id == item_id) {
            let old = d.items[index].record.processing.status.clone();
            if let Some(c) = &mut d.snapshot.processing {
                count(c, &old, false);
                count(c, &result.status, true);
            }
            d.items[index].record.processing = result;
            d.snapshot.results_revision += 1;
            self.changed(&mut d, false);
        }
    }
    fn process_inner(&self) -> Result<(), Problem> {
        let (items, source, rule, digest) = {
            let d = self.lock();
            (
                d.items
                    .iter()
                    .filter(|i| i.record.processing.status == "queued")
                    .cloned()
                    .collect::<Vec<_>>(),
                d.source.clone(),
                d.snapshot.rule_snapshot.clone(),
                d.source_digest,
            )
        };
        if source.view.kind == SourceKind::Zip {
            archive::process(
                &source,
                digest.ok_or_else(|| {
                    problem("SOURCE_CHANGED", "ZIP 指纹丢失，请重新检测", json!({}))
                })?,
                &items,
                &rule,
                &self.cancel,
                |update| match update {
                    archive::Progress::Item(id, result) => self.item_result(&id, result),
                    archive::Progress::Phase(phase) => {
                        let mut d = self.lock();
                        d.snapshot.source_commit = phase.into();
                        d.snapshot.phase = match phase {
                            "verifying" => "verify_archive",
                            "committing" | "committed" => "commit",
                            _ => "transform",
                        }
                        .into();
                        self.changed(&mut d, true);
                    }
                },
            )?;
        } else {
            for item in items {
                commit::cancelled(&self.cancel)?;
                let mut running = ProcessingResult::new("running");
                running.stage = Some("transform".into());
                running.target_format = Some(rules::target_format(&item.record.original, &rule));
                self.item_result(&item.record.item_id, running);
                let outcome = (|| {
                    commit::ensure_source(&item.path, item.digest)?;
                    let bytes = decode::read_file(&item.path).map_err(Problem::from)?;
                    if Some(decode::digest(&bytes)) != item.digest {
                        return Err(problem("SOURCE_CHANGED", "源文件已变化", json!({})));
                    }
                    let candidate = imaging::candidate(
                        &bytes,
                        item.record.location.name(),
                        &rule,
                        &self.cancel,
                    )?;
                    drop(bytes);
                    let mut waiting = ProcessingResult::new("awaiting_commit");
                    waiting.stage = Some("commit".into());
                    waiting.target_format = candidate.info.actual_format;
                    self.item_result(&item.record.item_id, waiting);
                    commit::image(&item, candidate, &self.cancel)
                })();
                self.item_result(
                    &item.record.item_id,
                    outcome.unwrap_or_else(commit::result_for_problem),
                );
            }
        }
        Ok(())
    }
    pub fn run_processing(&self) {
        let outcome =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.process_inner()))
                .unwrap_or_else(|_| {
                    Err(problem(
                        "JOB_ABORTED",
                        "处理异常终止，未完成对象已停止",
                        json!({}),
                    ))
                });
        let mut d = self.lock();
        let fatal = outcome.err();
        let pending: Vec<_> = d
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                matches!(
                    i.record.processing.status.as_str(),
                    "queued" | "running" | "awaiting_commit"
                )
            })
            .map(|(n, _)| n)
            .collect();
        for index in pending {
            let result = commit::result_for_problem(
                fatal
                    .clone()
                    .unwrap_or_else(|| problem("CANCELLED", "未提交结果已取消", json!({}))),
            );
            let old = d.items[index].record.processing.status.clone();
            if let Some(c) = &mut d.snapshot.processing {
                count(c, &old, false);
                count(c, &result.status, true);
            }
            d.items[index].record.processing = result;
            d.snapshot.results_revision += 1;
        }
        if let Some(p) = fatal {
            if d.source.view.kind == SourceKind::Zip && d.snapshot.source_commit != "committed" {
                d.snapshot.source_commit = if p.code == "CANCELLED" {
                    "cancelled"
                } else {
                    "failed"
                }
                .into();
            }
            d.snapshot.state = match p.code.as_str() {
                "CANCELLED" => "cancelled",
                "SOURCE_CHANGED" => "completed",
                _ => "failed",
            }
            .into();
            if !matches!(p.code.as_str(), "CANCELLED" | "SOURCE_CHANGED") {
                d.snapshot.terminal_error = Some(error(&p.code, p.message));
            }
        } else {
            d.snapshot.state = if d
                .snapshot
                .processing
                .as_ref()
                .is_some_and(|c| c.cancelled > 0)
            {
                "cancelled"
            } else {
                "completed"
            }
            .into();
            if d.source.view.kind == SourceKind::Zip && d.snapshot.source_commit != "committed" {
                d.snapshot.source_commit = "not_started".into();
            }
        }
        d.snapshot.phase = "idle".into();
        d.snapshot.finished_at = Some(now());
        self.changed(&mut d, true);
        d.channel = None;
    }
}
