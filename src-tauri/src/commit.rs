use crate::{decode, imaging::Candidate, model::*};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
pub fn file_digest(path: &Path) -> Result<[u8; 32], Problem> {
    let mut file = File::open(path).map_err(|_| {
        problem(
            "SOURCE_CHANGED",
            "源文件不存在或无法读取，请重新检测",
            json!({}),
        )
    })?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = file
            .read(&mut buffer)
            .map_err(|_| problem("IMAGE_READ_FAILED", "无法读取源文件", json!({})))?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(hash.finalize().into())
}
pub fn ensure_source(path: &Path, expected: Option<[u8; 32]>) -> Result<(), Problem> {
    if crate::scan::linked(path) || expected.is_none() || Some(file_digest(path)?) != expected {
        return Err(problem(
            "SOURCE_CHANGED",
            "源文件已变化，请重新检测",
            json!({}),
        ));
    }
    Ok(())
}
pub fn cancelled(cancel: &AtomicBool) -> Result<(), Problem> {
    if cancel.load(Ordering::Relaxed) {
        Err(problem("CANCELLED", "操作已取消，未提交结果", json!({})))
    } else {
        Ok(())
    }
}
pub fn io_problem(e: std::io::Error) -> Problem {
    let code = match e.kind() {
        std::io::ErrorKind::PermissionDenied => "PERMISSION_DENIED",
        std::io::ErrorKind::AlreadyExists => "OUTPUT_NAME_CONFLICT",
        _ => "WRITE_FAILED",
    };
    problem(code, format!("文件写入失败：{e}"), json!({}))
}
pub fn image(
    item: &StoredImage,
    candidate: Candidate,
    cancel: &AtomicBool,
) -> Result<ProcessingResult, Problem> {
    cancelled(cancel)?;
    ensure_source(&item.path, item.digest)?;
    let format = candidate
        .info
        .actual_format
        .ok_or_else(|| problem("CANDIDATE_INVALID", "候选格式缺失", json!({})))?;
    let changed = item.record.original.actual_format != Some(format);
    let target = if changed {
        item.path.with_extension(format.ext())
    } else {
        item.path.clone()
    };
    if changed && target.exists() {
        return Err(problem(
            "OUTPUT_NAME_CONFLICT",
            "转换后的目标文件已存在，已跳过",
            json!({"targetDisplayPath":target.to_string_lossy()}),
        ));
    }
    let parent = item
        .path
        .parent()
        .ok_or_else(|| problem("WRITE_FAILED", "目标目录无效", json!({})))?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".imagetransformer-")
        .tempfile_in(parent)
        .map_err(io_problem)?;
    tmp.write_all(&candidate.bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(io_problem)?;
    // Verify bytes on disk before publishing, rather than trusting only the encoder buffer.
    let disk = decode::read_file(tmp.path()).map_err(Problem::from)?;
    if decode::digest(&disk) != decode::digest(&candidate.bytes) {
        return Err(problem("CANDIDATE_INVALID", "临时文件校验失败", json!({})));
    }
    drop(disk);
    ensure_source(&item.path, item.digest)?;
    cancelled(cancel)?;
    let location = if changed {
        item.record.location.with_extension(format)
    } else {
        item.record.location.clone()
    };
    let mut result = ProcessingResult::new("succeeded");
    result.target_format = Some(format);
    result.output = Some(VerifiedOutput {
        location,
        info: candidate.info,
    });
    if changed {
        tmp.persist_noclobber(&target)
            .map_err(|e| io_problem(e.error))?;
        if ensure_source(&item.path, item.digest).is_err() || fs::remove_file(&item.path).is_err() {
            result.status = "partial".into();
            result.original_disposition = "retained".into();
            result.problem = Some(problem(
                "ORIGINAL_REMOVE_FAILED",
                "新文件已生成，但原文件未移除；请检查两份文件",
                json!({"originalDisplayPath":item.path.to_string_lossy(),"outputDisplayPath":target.to_string_lossy()}),
            ));
        } else {
            result.original_disposition = "removed".into();
        }
    } else {
        tmp.persist(&target).map_err(|e| io_problem(e.error))?;
        result.original_disposition = "replaced".into();
    }
    Ok(result)
}
pub fn result_for_problem(p: Problem) -> ProcessingResult {
    let status = match p.code.as_str() {
        "CANCELLED" => "cancelled",
        "RULES_UNSATISFIABLE" => "unachievable",
        "BELOW_MIN_NOT_FIXABLE"
        | "MIN_DIMENSIONS_NOT_FIXABLE"
        | "OUTPUT_NAME_CONFLICT"
        | "SOURCE_CHANGED"
        | "UNSAFE_COMMIT_UNSUPPORTED" => "skipped",
        _ => "failed",
    };
    let mut r = ProcessingResult::new(status);
    r.problem = Some(p);
    r
}
