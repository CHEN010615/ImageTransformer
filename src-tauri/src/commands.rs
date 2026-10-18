use crate::{
    jobs::Job,
    model::*,
    presets::{DeleteRequest, Presets, SaveRequest},
    rules, scan,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc, Mutex},
};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

pub struct Registry {
    pub source: Option<SourceData>,
    pub job: Option<Arc<Job>>,
}
pub struct AppState {
    pub registry: Mutex<Registry>,
    pub presets: Mutex<Presets>,
    pub closing: AtomicBool,
}
pub type SharedState = Arc<AppState>;
impl AppState {
    pub fn new(path: PathBuf) -> Self {
        Self {
            registry: Mutex::new(Registry {
                source: None,
                job: None,
            }),
            presets: Mutex::new(Presets::new(path)),
            closing: AtomicBool::new(false),
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JobRequest {
    pub job_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChooseRequest {
    pub kind: Option<SourceKind>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropRequest {
    pub paths: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScanRequest {
    pub source_id: String,
    pub rule: RuleSet,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessRequest {
    pub job_id: String,
    pub plan_id: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResultQuery {
    pub offset: usize,
    pub limit: usize,
    pub inspection: String,
    pub processing: String,
    pub search: String,
    pub expected_revision: Option<u64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResultRequest {
    pub job_id: String,
    pub query: ResultQuery,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueRequest {
    pub job_id: String,
    pub offset: usize,
    pub limit: usize,
    pub expected_revision: Option<u64>,
}

fn lookup(state: &SharedState, id: &str) -> Result<Arc<Job>, ApiError> {
    state
        .registry
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .job
        .as_ref()
        .filter(|j| j.snapshot().job_id == id)
        .cloned()
        .ok_or_else(|| error("JOB_NOT_FOUND", "任务不存在，请重新检测"))
}
fn register(
    state: &SharedState,
    path: PathBuf,
    kind: Option<SourceKind>,
) -> Result<SourceRef, ApiError> {
    let source = scan::source(path, kind)?;
    let mut registry = state.registry.lock().unwrap_or_else(|e| e.into_inner());
    if registry.job.is_some() {
        return Err(error("JOB_BUSY", "请先结束并释放当前任务"));
    }
    let view = source.view.clone();
    registry.source = Some(source);
    Ok(view)
}
#[tauri::command]
pub async fn choose_source(
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
    request: ChooseRequest,
) -> Result<Value, ApiError> {
    let shared = state.inner().clone();
    if shared
        .registry
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .job
        .is_some()
    {
        return Err(error("JOB_BUSY", "已有任务，请先开始新一轮"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let dialog = app.dialog().file();
        let selected = match request.kind {
            None => dialog
                .add_filter("图片或 ZIP", &["jpg", "jpeg", "png", "bmp", "zip"])
                .add_filter("所有文件", &["*"])
                .blocking_pick_file(),
            Some(SourceKind::Directory) => dialog.blocking_pick_folder(),
            Some(SourceKind::Zip) => dialog
                .add_filter("ZIP 压缩包", &["zip"])
                .blocking_pick_file(),
            Some(SourceKind::File) => dialog
                .add_filter("图片", &["jpg", "jpeg", "png", "bmp"])
                .add_filter("所有文件", &["*"])
                .blocking_pick_file(),
        };
        let source = match selected {
            None => None,
            Some(file) => Some(register(
                &shared,
                file.into_path()
                    .map_err(|_| error("UNSUPPORTED_SOURCE", "只支持本地文件路径"))?,
                request.kind,
            )?),
        };
        Ok(json!({"source":source}))
    })
    .await
    .map_err(|_| error("INTERNAL_ERROR", "文件选择器异常"))?
}
#[tauri::command]
pub async fn register_dropped_sources(
    state: State<'_, SharedState>,
    request: DropRequest,
) -> Result<Value, ApiError> {
    if request.paths.len() != 1 {
        return Err(error(
            "MULTIPLE_SOURCES_UNSUPPORTED",
            "每次请拖入一个图片、目录或 ZIP",
        ));
    }
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        register(&shared, PathBuf::from(&request.paths[0]), None)
            .map(|source| json!({"source":source}))
    })
    .await
    .map_err(|_| error("INTERNAL_ERROR", "来源注册失败"))?
}
#[tauri::command]
pub fn list_rules(state: State<'_, SharedState>, request: Empty) -> Result<RuleStore, ApiError> {
    let _ = request;
    state
        .presets
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .list()
}
#[tauri::command]
pub fn save_rule(state: State<'_, SharedState>, request: SaveRequest) -> Result<Value, ApiError> {
    state
        .presets
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .save(request)
}
#[tauri::command]
pub fn delete_rule(
    state: State<'_, SharedState>,
    request: DeleteRequest,
) -> Result<Value, ApiError> {
    state
        .presets
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .delete(request)
}
#[tauri::command]
pub fn get_current_job(state: State<'_, SharedState>, request: Empty) -> Value {
    let _ = request;
    json!({"job":state.registry.lock().unwrap_or_else(|e|e.into_inner()).job.as_ref().map(|j|j.snapshot())})
}
#[tauri::command]
pub fn get_job_snapshot(
    state: State<'_, SharedState>,
    request: JobRequest,
) -> Result<JobSnapshot, ApiError> {
    Ok(lookup(&state, &request.job_id)?.snapshot())
}
#[tauri::command]
pub fn start_scan(
    state: State<'_, SharedState>,
    request: ScanRequest,
    on_event: tauri::ipc::Channel<JobEvent>,
) -> Result<Value, ApiError> {
    let rule = rules::validate(request.rule)?;
    let mut registry = state.registry.lock().unwrap_or_else(|e| e.into_inner());
    if registry.job.is_some() {
        return Err(error("JOB_BUSY", "一次只能有一个任务"));
    }
    let source = registry
        .source
        .as_ref()
        .filter(|s| s.view.source_id == request.source_id)
        .cloned()
        .ok_or_else(|| error("SOURCE_NOT_FOUND", "来源已失效，请重新导入"))?;
    let job = Job::new(source, rule, Some(on_event));
    let id = job.snapshot().job_id.clone();
    registry.job = Some(job.clone());
    drop(registry);
    tauri::async_runtime::spawn_blocking(move || job.run_scan());
    Ok(json!({"jobId":id}))
}
#[tauri::command]
pub async fn prepare_processing(
    state: State<'_, SharedState>,
    request: JobRequest,
) -> Result<ProcessingPlan, ApiError> {
    let job = lookup(&state, &request.job_id)?;
    tauri::async_runtime::spawn_blocking(move || job.prepare())
        .await
        .map_err(|_| error("INTERNAL_ERROR", "准备处理计划失败"))?
}
#[tauri::command]
pub fn start_processing(
    state: State<'_, SharedState>,
    request: ProcessRequest,
    on_event: tauri::ipc::Channel<JobEvent>,
) -> Result<Value, ApiError> {
    let job = lookup(&state, &request.job_id)?;
    job.start_processing(&request.plan_id, Some(on_event))?;
    tauri::async_runtime::spawn_blocking(move || job.run_processing());
    Ok(json!({"jobId":request.job_id,"acceptedPlanId":request.plan_id}))
}
fn page_args(offset: usize, limit: usize) -> Result<(), ApiError> {
    if !(1..=500).contains(&limit) || offset as u64 > SAFE_INT {
        Err(error("INVALID_ARGUMENT", "分页范围无效"))
    } else {
        Ok(())
    }
}
#[tauri::command]
pub fn get_result_page(
    state: State<'_, SharedState>,
    request: ResultRequest,
) -> Result<Value, ApiError> {
    let q = request.query;
    page_args(q.offset, q.limit)?;
    if !["all", "passed", "noncompliant", "unreadable"].contains(&q.inspection.as_str())
        || ![
            "all",
            "not_started",
            "not_needed",
            "not_applicable",
            "queued",
            "running",
            "awaiting_commit",
            "succeeded",
            "unachievable",
            "failed",
            "skipped",
            "cancelled",
            "partial",
        ]
        .contains(&q.processing.as_str())
        || q.search.chars().count() > 256
    {
        return Err(error("INVALID_ARGUMENT", "筛选参数无效"));
    }
    let job = lookup(&state, &request.job_id)?;
    let d = job.data.lock().unwrap_or_else(|e| e.into_inner());
    if q.expected_revision
        .is_some_and(|r| r != d.snapshot.results_revision)
    {
        return Err(error("RESULT_REVISION_CHANGED", "结果已更新，请重新读取"));
    }
    let query = q.search.to_ascii_lowercase();
    let filtered = d.items.iter().filter(|i| {
        (q.inspection == "all" || i.record.inspection.status == q.inspection)
            && (q.processing == "all" || i.record.processing.status == q.processing)
            && (query.is_empty()
                || i.record
                    .location
                    .display()
                    .to_ascii_lowercase()
                    .contains(&query))
    });
    let total = filtered.clone().count();
    let items: Vec<_> = filtered
        .skip(q.offset)
        .take(q.limit)
        .map(|i| &i.record)
        .collect();
    Ok(
        json!({"jobId":request.job_id,"revision":d.snapshot.results_revision,"offset":q.offset,"limit":q.limit,"total":total,"items":items}),
    )
}
#[tauri::command]
pub fn get_source_issue_page(
    state: State<'_, SharedState>,
    request: IssueRequest,
) -> Result<Value, ApiError> {
    page_args(request.offset, request.limit)?;
    let job = lookup(&state, &request.job_id)?;
    let d = job.data.lock().unwrap_or_else(|e| e.into_inner());
    if request
        .expected_revision
        .is_some_and(|r| r != d.snapshot.issues_revision)
    {
        return Err(error("RESULT_REVISION_CHANGED", "来源异常已更新"));
    }
    let items: Vec<_> = d
        .issues
        .iter()
        .skip(request.offset)
        .take(request.limit)
        .collect();
    Ok(
        json!({"jobId":request.job_id,"revision":d.snapshot.issues_revision,"offset":request.offset,"limit":request.limit,"total":d.issues.len(),"items":items}),
    )
}
#[tauri::command]
pub fn cancel_job(state: State<'_, SharedState>, request: JobRequest) -> Result<Value, ApiError> {
    let job = lookup(&state, &request.job_id)?;
    Ok(json!({"jobId":request.job_id,"disposition":job.request_cancel()}))
}
#[tauri::command]
pub fn release_job(state: State<'_, SharedState>, request: JobRequest) -> Result<Value, ApiError> {
    let mut registry = state.registry.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(job) = &registry.job {
        if job.snapshot().job_id == request.job_id {
            if !job.snapshot().can_release {
                return Err(error("JOB_BUSY", "请等待任务停止后再开始新一轮"));
            }
            registry.job = None;
            registry.source = None;
        }
    }
    Ok(json!({"released":true}))
}
pub fn configure(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let config = app.path().app_config_dir()?.join("rules.json");
    app.manage(Arc::new(AppState::new(config)));
    Ok(())
}
