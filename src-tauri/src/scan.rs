use crate::{decode, model::*, rules};
use serde_json::json;
use std::{
    fs::{self, File},
    io::{Read, Seek},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use zip::{CompressionMethod, ZipArchive};

pub enum Update {
    Image(Box<StoredImage>),
    Issue(SourceIssue),
    Ignored,
}
pub fn linked(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return true;
                }
            }
            meta.file_type().is_symlink()
        }
        Err(_) => false,
    }
}
pub fn source(path: PathBuf, expected: Option<SourceKind>) -> Result<SourceData, ApiError> {
    if linked(&path) {
        return Err(error(
            "UNSUPPORTED_SOURCE",
            "文件无法处理：不支持链接或重解析点",
        ));
    }
    let path =
        fs::canonicalize(path).map_err(|_| error("SOURCE_UNREADABLE", "来源不存在或无法读取"))?;
    let meta = fs::metadata(&path).map_err(|_| error("SOURCE_UNREADABLE", "来源不可读"))?;
    let kind = if meta.is_dir() {
        SourceKind::Directory
    } else if meta.is_file() {
        let mut head = [0; 8];
        let mut f = File::open(&path).map_err(|_| error("SOURCE_UNREADABLE", "文件不可读"))?;
        let n = f
            .read(&mut head)
            .map_err(|_| error("SOURCE_UNREADABLE", "文件不可读"))?;
        if image::guess_format(&head[..n]).is_ok_and(|f| Format::from_image(f).is_none()) {
            return Err(error(
                "UNSUPPORTED_SOURCE",
                "文件无法处理：只支持 JPG/JPEG、PNG、BMP",
            ));
        }
        if head[..n].starts_with(b"PK")
            && path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("zip"))
        {
            SourceKind::Zip
        } else if image::guess_format(&head[..n])
            .ok()
            .and_then(Format::from_image)
            .is_some()
            || decode::known_extension(&path)
        {
            SourceKind::File
        } else {
            return Err(error(
                "UNSUPPORTED_SOURCE",
                "文件无法处理：仅支持 JPG/JPEG、PNG、BMP 和普通 ZIP",
            ));
        }
    } else {
        return Err(error("UNSUPPORTED_SOURCE", "来源不是普通文件或目录"));
    };
    if expected.is_some_and(|k| k != kind) {
        return Err(error("UNSUPPORTED_SOURCE", "所选来源类型不匹配"));
    }
    // Canonical paths remain private; display ordinary Windows paths without the extended prefix.
    let display = path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();
    Ok(SourceData {
        view: SourceRef {
            source_id: id("source"),
            kind,
            display_name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            display_path: display,
        },
        path,
    })
}
pub fn zip_names<R: Read + Seek>(archive: &ZipArchive<R>) -> Result<Vec<String>, ApiError> {
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(error("RESOURCE_LIMIT", "ZIP 超过 10000 个条目"));
    }
    let mut total = 0u64;
    let mut seen = std::collections::HashSet::new();
    let mut names = vec![];
    for i in 0..archive.len() {
        let f = archive
            .by_index_data(i)
            .map_err(|_| error("ZIP_INVALID", "ZIP 条目无效"))?;
        let name = f
            .name()
            .map_err(|_| error("ZIP_UNSUPPORTED", "文件无法处理：ZIP 文件名编码不支持"))?;
        if f.encrypted()
            || !matches!(
                f.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            )
        {
            return Err(error(
                "ZIP_UNSUPPORTED",
                "文件无法处理：加密或特殊压缩方式的 ZIP",
            ));
        }
        if f.is_symlink()
            || f.enclosed_name().is_none()
            || name.contains(['\\', ':', '\0', '\u{fffd}'])
            || name
                .split('/')
                .any(|p| p == ".." || p.ends_with('.') || p.ends_with(' '))
            || !seen.insert(name.to_lowercase())
        {
            return Err(error(
                "ZIP_UNSAFE_ENTRY",
                "文件无法处理：ZIP 含不安全路径或重名条目",
            ));
        }
        if f.size() > MAX_BYTES {
            return Err(error("RESOURCE_LIMIT", "ZIP 单条目超过 128 MiB"));
        }
        total = total
            .checked_add(f.size())
            .ok_or_else(|| error("RESOURCE_LIMIT", "ZIP 展开量过大"))?;
        if total > MAX_ZIP_BYTES {
            return Err(error("RESOURCE_LIMIT", "ZIP 展开后超过 2 GiB"));
        }
        names.push(name.to_string());
    }
    Ok(names)
}
pub fn issue(path: String, code: &str, message: &str, blocking: bool) -> Update {
    Update::Issue(SourceIssue {
        issue_id: id("issue"),
        display_path: path,
        severity: if blocking { "error" } else { "warning" }.into(),
        blocks_processing: blocking,
        problem: problem(code, message, json!({})),
    })
}
fn inspect_bytes(
    bytes: Result<Vec<u8>, ApiError>,
    path: &Path,
    location: Location,
    index: Option<usize>,
    ordinal: usize,
    rule: &RuleSet,
) -> Option<StoredImage> {
    let extension = Path::new(location.name())
        .extension()
        .and_then(|x| x.to_str())
        .map(str::to_ascii_lowercase);
    let mut info = ImageInfo {
        extension,
        bytes: if index.is_none() {
            fs::metadata(path).ok().map(|m| m.len())
        } else {
            None
        },
        ..Default::default()
    };
    let mut digest = None;
    let inspection = match bytes {
        Ok(bytes) => {
            info.bytes = Some(bytes.len() as u64);
            let guessed = image::guess_format(&bytes).ok();
            if guessed.is_some()
                && guessed.and_then(Format::from_image).is_none()
                && !decode::known_extension(Path::new(location.name()))
            {
                return None;
            }
            info.actual_format = guessed.and_then(Format::from_image);
            if info.actual_format.is_none() && !decode::known_extension(Path::new(location.name()))
            {
                return None;
            }
            digest = Some(decode::digest(&bytes));
            match decode::decode(&bytes, location.name()) {
                Ok((_image, decoded)) => {
                    info = decoded;
                    rules::inspect(&info, rule)
                }
                Err(e) => Inspection {
                    status: "unreadable".into(),
                    failures: vec![e.into()],
                    warnings: vec![],
                },
            }
        }
        Err(e) => Inspection {
            status: "unreadable".into(),
            failures: vec![e.into()],
            warnings: vec![],
        },
    };
    let status = match inspection.status.as_str() {
        "passed" => "not_needed",
        "unreadable" => "not_applicable",
        _ => "not_started",
    };
    Some(StoredImage {
        record: ImageRecord {
            item_id: id("item"),
            ordinal,
            location,
            original: info,
            inspection,
            processing: ProcessingResult::new(status),
        },
        path: path.into(),
        entry_index: index,
        digest,
    })
}
pub fn run(
    source: &SourceData,
    rule: &RuleSet,
    cancel: &AtomicBool,
    mut emit: impl FnMut(Update),
) -> Result<(), ApiError> {
    let mut ordinal = 0usize;
    if source.view.kind == SourceKind::Zip {
        let mut zip = ZipArchive::new(
            File::open(&source.path).map_err(|_| error("ZIP_INVALID", "ZIP 无法读取"))?,
        )
        .map_err(|_| error("ZIP_INVALID", "文件无法处理：ZIP 损坏或不支持"))?;
        let names = zip_names(&zip)?;
        for (i, name) in names.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(error("CANCELLED", "检测已取消"));
            }
            let mut entry = zip
                .by_index(i)
                .map_err(|_| error("ZIP_INVALID", "ZIP 无法解码条目"))?;
            if entry.is_dir() {
                continue;
            }
            let bytes = decode::read_limited(&mut entry)
                .map_err(|_| error("ZIP_INVALID", "ZIP 条目损坏或 CRC 校验失败"))?;
            if bytes.len() as u64 != entry.size() {
                return Err(error("ZIP_INVALID", "ZIP 条目大小不匹配"));
            }
            let location = Location::ZipEntry {
                archive_path: source.view.display_path.clone(),
                entry_path: name,
                entry_index: i,
            };
            if let Some(item) =
                inspect_bytes(Ok(bytes), &source.path, location, Some(i), ordinal, rule)
            {
                ordinal += 1;
                emit(Update::Image(Box::new(item)));
            } else {
                emit(Update::Ignored);
            }
        }
    } else {
        let mut visit = |path: &Path, emit: &mut dyn FnMut(Update)| -> Result<(), ApiError> {
            if cancel.load(Ordering::Relaxed) {
                return Err(error("CANCELLED", "检测已取消"));
            }
            if linked(path) {
                emit(issue(
                    path.display().to_string(),
                    "LINK_SKIPPED",
                    "链接文件不参与处理",
                    false,
                ));
                return Ok(());
            }
            let mut file = match File::open(path) {
                Ok(f) => f,
                Err(_) => {
                    if decode::known_extension(path) {
                        if ordinal >= MAX_ITEMS {
                            return Err(error("RESOURCE_LIMIT", "单批次最多检测 20000 张图片"));
                        }
                        let location = Location::File {
                            display_path: path.display().to_string(),
                            relative_path: path
                                .strip_prefix(&source.path)
                                .ok()
                                .map(|p| p.to_string_lossy().into()),
                        };
                        if let Some(item) = inspect_bytes(
                            Err(error("IMAGE_READ_FAILED", "文件无法处理：无法读取图片")),
                            path,
                            location,
                            None,
                            ordinal,
                            rule,
                        ) {
                            ordinal += 1;
                            emit(Update::Image(Box::new(item)));
                        }
                    } else {
                        emit(issue(
                            path.display().to_string(),
                            "PATH_UNREADABLE",
                            "路径无法读取",
                            false,
                        ));
                    }
                    return Ok(());
                }
            };
            let mut head = [0; 16];
            let count = file.read(&mut head).unwrap_or(0);
            if image::guess_format(&head[..count])
                .ok()
                .and_then(Format::from_image)
                .is_none()
                && !decode::known_extension(path)
            {
                emit(Update::Ignored);
                return Ok(());
            }
            if ordinal >= MAX_ITEMS {
                return Err(error("RESOURCE_LIMIT", "单批次最多检测 20000 张图片"));
            }
            let display = path
                .to_string_lossy()
                .trim_start_matches(r"\\?\")
                .to_string();
            let relative = if source.view.kind == SourceKind::Directory {
                path.strip_prefix(&source.path)
                    .ok()
                    .map(|p| p.to_string_lossy().into())
            } else {
                None
            };
            if let Some(item) = inspect_bytes(
                decode::read_file(path),
                path,
                Location::File {
                    display_path: display,
                    relative_path: relative,
                },
                None,
                ordinal,
                rule,
            ) {
                ordinal += 1;
                emit(Update::Image(Box::new(item)));
            } else {
                emit(Update::Ignored);
            }
            Ok(())
        };
        if source.view.kind == SourceKind::File {
            visit(&source.path, &mut emit)?;
        } else {
            let mut walker = walkdir::WalkDir::new(&source.path)
                .follow_links(false)
                .into_iter();
            while let Some(entry) = walker.next() {
                if cancel.load(Ordering::Relaxed) {
                    return Err(error("CANCELLED", "检测已取消"));
                }
                match entry {
                    Ok(e) if linked(e.path()) => {
                        let path = e.path().display().to_string();
                        walker.skip_current_dir();
                        visit(Path::new(&path), &mut emit)?;
                    }
                    Ok(e) if e.file_type().is_file() => visit(e.path(), &mut emit)?,
                    Ok(_) => {}
                    Err(e) => {
                        emit(issue(
                            e.path().unwrap_or(&source.path).display().to_string(),
                            "PATH_UNREADABLE",
                            "目录中的路径无法读取",
                            false,
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}
