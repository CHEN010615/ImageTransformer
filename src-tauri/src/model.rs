use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
pub const POLICY: &str = "v1";
pub const MAX_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_PIXELS: u64 = 24_000_000;
pub const MAX_ITEMS: usize = 20_000;
pub const MAX_ZIP_ENTRIES: usize = 10_000;
pub const MAX_ZIP_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const SAFE_INT: u64 = 9_007_199_254_740_991;

pub fn now() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}
pub fn id(prefix: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!(
        "{prefix}-{}-{}",
        time::OffsetDateTime::now_utc().unix_timestamp_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub recovery: String,
    pub field_errors: Vec<Value>,
}
pub fn error(code: &str, message: impl Into<String>) -> ApiError {
    ApiError {
        code: code.into(),
        message: message.into(),
        recovery: match code {
            "INVALID_ARGUMENT" | "UNSUPPORTED_SOURCE" | "RESOURCE_LIMIT" => "edit_input",
            "SOURCE_CHANGED" | "PLAN_STALE" | "JOB_NOT_FOUND" => "rescan",
            "RULE_CONFLICT" | "RESULT_REVISION_CHANGED" => "retry",
            _ => "none",
        }
        .into(),
        field_errors: vec![],
    }
}
impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for ApiError {}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Problem {
    pub code: String,
    pub message: String,
    pub details: Value,
}
pub fn problem(code: &str, message: impl Into<String>, details: Value) -> Problem {
    Problem {
        code: code.into(),
        message: message.into(),
        details,
    }
}
impl From<ApiError> for Problem {
    fn from(e: ApiError) -> Self {
        problem(&e.code, e.message, json!({}))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Jpeg,
    Png,
    Bmp,
}
impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Bmp => "bmp",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Jpeg => "JPG",
            Self::Png => "PNG",
            Self::Bmp => "BMP",
        }
    }
    pub fn image(self) -> image::ImageFormat {
        match self {
            Self::Jpeg => image::ImageFormat::Jpeg,
            Self::Png => image::ImageFormat::Png,
            Self::Bmp => image::ImageFormat::Bmp,
        }
    }
    pub fn from_image(f: image::ImageFormat) -> Option<Self> {
        match f {
            image::ImageFormat::Jpeg => Some(Self::Jpeg),
            image::ImageFormat::Png => Some(Self::Png),
            image::ImageFormat::Bmp => Some(Self::Bmp),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GeometryMode {
    Ratio,
    Exact,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geometry {
    pub mode: GeometryMode,
    pub width: u32,
    pub height: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleSet {
    pub min_bytes: Option<u64>,
    pub max_bytes: Option<u64>,
    pub geometry: Geometry,
    pub allowed_formats: Vec<Format>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedRule {
    pub id: String,
    pub name: String,
    pub revision: u64,
    pub created_at: String,
    pub updated_at: String,
    pub rule: RuleSet,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleStore {
    pub schema_version: u32,
    pub store_revision: u64,
    pub rules: Vec<SavedRule>,
}
impl Default for RuleStore {
    fn default() -> Self {
        Self {
            schema_version: 1,
            store_revision: 0,
            rules: vec![],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    File,
    Directory,
    Zip,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRef {
    pub source_id: String,
    pub kind: SourceKind,
    pub display_path: String,
    pub display_name: String,
}
#[derive(Debug, Clone)]
pub struct SourceData {
    pub view: SourceRef,
    pub path: PathBuf,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Location {
    File {
        #[serde(rename = "displayPath")]
        display_path: String,
        #[serde(rename = "relativePath")]
        relative_path: Option<String>,
    },
    ZipEntry {
        #[serde(rename = "archivePath")]
        archive_path: String,
        #[serde(rename = "entryPath")]
        entry_path: String,
        #[serde(rename = "entryIndex")]
        entry_index: usize,
    },
}
impl Location {
    pub fn display(&self) -> String {
        match self {
            Self::File { display_path, .. } => display_path.clone(),
            Self::ZipEntry {
                archive_path,
                entry_path,
                ..
            } => format!("{archive_path} / {entry_path}"),
        }
    }
    pub fn name(&self) -> &str {
        match self {
            Self::File { display_path, .. } => display_path,
            Self::ZipEntry { entry_path, .. } => entry_path,
        }
    }
    pub fn with_extension(&self, f: Format) -> Self {
        match self {
            Self::File {
                display_path,
                relative_path,
            } => Self::File {
                display_path: PathBuf::from(display_path)
                    .with_extension(f.ext())
                    .to_string_lossy()
                    .into(),
                relative_path: relative_path.as_ref().map(|p| {
                    PathBuf::from(p)
                        .with_extension(f.ext())
                        .to_string_lossy()
                        .into()
                }),
            },
            Self::ZipEntry {
                archive_path,
                entry_path,
                entry_index,
            } => Self::ZipEntry {
                archive_path: archive_path.clone(),
                entry_path: PathBuf::from(entry_path)
                    .with_extension(f.ext())
                    .to_string_lossy()
                    .replace('\\', "/"),
                entry_index: *entry_index,
            },
        }
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInfo {
    pub bytes: Option<u64>,
    pub actual_format: Option<Format>,
    pub extension: Option<String>,
    pub raw_width: Option<u32>,
    pub raw_height: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub orientation: Option<u8>,
    pub has_alpha: Option<bool>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Inspection {
    pub status: String,
    pub failures: Vec<Problem>,
    pub warnings: Vec<Problem>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifiedOutput {
    pub location: Location,
    pub info: ImageInfo,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessingResult {
    pub status: String,
    pub stage: Option<String>,
    pub target_format: Option<Format>,
    pub output: Option<VerifiedOutput>,
    pub original_disposition: String,
    pub problem: Option<Problem>,
}
impl ProcessingResult {
    pub fn new(status: &str) -> Self {
        Self {
            status: status.into(),
            stage: None,
            target_format: None,
            output: None,
            original_disposition: "untouched".into(),
            problem: None,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageRecord {
    pub item_id: String,
    pub ordinal: usize,
    pub location: Location,
    pub original: ImageInfo,
    pub inspection: Inspection,
    pub processing: ProcessingResult,
}
#[derive(Debug, Clone)]
pub struct StoredImage {
    pub record: ImageRecord,
    pub path: PathBuf,
    pub entry_index: Option<usize>,
    pub digest: Option<[u8; 32]>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceIssue {
    pub issue_id: String,
    pub display_path: String,
    pub severity: String,
    pub blocks_processing: bool,
    pub problem: Problem,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanCounts {
    pub discovered: usize,
    pub inspected: usize,
    pub passed: usize,
    pub noncompliant: usize,
    pub unreadable: usize,
    pub ignored_entries: usize,
    pub source_issues: usize,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessingCounts {
    pub scope: usize,
    pub queued: usize,
    pub running: usize,
    pub awaiting_commit: usize,
    pub succeeded: usize,
    pub unachievable: usize,
    pub failed: usize,
    pub skipped: usize,
    pub cancelled: usize,
    pub partial: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSnapshot {
    pub job_id: String,
    pub source: SourceRef,
    pub rule_snapshot: RuleSet,
    pub processing_policy_version: String,
    pub state: String,
    pub phase: String,
    pub revision: u64,
    pub results_revision: u64,
    pub issues_revision: u64,
    pub last_event_seq: u64,
    pub scan_complete: bool,
    pub scan_coverage: String,
    pub scan: ScanCounts,
    pub processing: Option<ProcessingCounts>,
    pub current_plan_id: Option<String>,
    pub cancel_requested: bool,
    pub can_cancel: bool,
    pub can_prepare: bool,
    pub can_release: bool,
    pub source_commit: String,
    pub terminal_error: Option<ApiError>,
    pub created_at: String,
    pub updated_at: String,
    pub finished_at: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessingPlan {
    pub plan_id: Option<String>,
    pub job_id: String,
    pub based_on_results_revision: u64,
    pub processing_policy_version: String,
    pub created_at: String,
    pub scope_count: usize,
    pub eligible_count: usize,
    pub skipped_count: usize,
    pub skip_reasons: Vec<Value>,
    pub conversion_count: usize,
    pub geometry_change_count: usize,
    pub white_composite_count: usize,
    pub default_target_format: Format,
    pub output_format_counts: Vec<Value>,
    pub warnings: Vec<String>,
    pub blocking_problems: Vec<Problem>,
}
#[derive(Debug, Clone, Serialize)]
pub struct JobEvent {
    pub kind: String,
    #[serde(rename = "jobId")]
    pub job_id: String,
    pub seq: u64,
    pub snapshot: JobSnapshot,
}
