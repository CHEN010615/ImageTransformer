use crate::{commit, decode, imaging, model::*, rules, scan};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Write},
    sync::atomic::AtomicBool,
};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};
// Events are passed directly on the stack; boxing adds an allocation to every image update.
#[allow(clippy::large_enum_variant)]
pub enum Progress {
    Item(String, ProcessingResult),
    Phase(&'static str),
}
fn zip_problem(code: &str) -> Problem {
    problem(code, "ZIP 构建、校验或写回失败，未提交候选结果", json!({}))
}
fn hash_entry(mut reader: impl Read, cancel: &AtomicBool) -> Result<[u8; 32], Problem> {
    let mut hash = Sha256::new();
    let mut total = 0u64;
    let mut buffer = [0; 65536];
    loop {
        commit::cancelled(cancel)?;
        let n = reader
            .read(&mut buffer)
            .map_err(|_| zip_problem("ZIP_VERIFY_FAILED"))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > MAX_BYTES {
            return Err(problem(
                "RESOURCE_LIMIT",
                "ZIP 条目展开量超出限制",
                json!({}),
            ));
        }
        hash.update(&buffer[..n]);
    }
    Ok(hash.finalize().into())
}
pub fn process(
    source: &SourceData,
    original_digest: [u8; 32],
    items: &[StoredImage],
    rule: &RuleSet,
    cancel: &AtomicBool,
    mut progress: impl FnMut(Progress),
) -> Result<bool, Problem> {
    commit::cancelled(cancel)?;
    commit::ensure_source(&source.path, Some(original_digest))?;
    let mut archive = ZipArchive::new(File::open(&source.path).map_err(commit::io_problem)?)
        .map_err(|_| zip_problem("ZIP_INVALID"))?;
    let names = scan::zip_names(&archive).map_err(Problem::from)?;
    let mut targets = HashMap::new();
    for item in items {
        if let Some(index) = item.entry_index {
            targets.insert(index, item);
        }
    }
    let parent = source
        .path
        .parent()
        .ok_or_else(|| zip_problem("ZIP_BUILD_FAILED"))?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".imagetransformer-")
        .suffix(".zip")
        .tempfile_in(parent)
        .map_err(commit::io_problem)?;
    let mut expected = vec![];
    let mut staged: Vec<(String, VerifiedOutput)> = vec![];
    progress(Progress::Phase("building"));
    {
        let mut writer = ZipWriter::new(tmp.as_file_mut());
        writer
            .set_raw_comment(archive.comment().into())
            .map_err(|_| zip_problem("ZIP_BUILD_FAILED"))?;
        for (i, name) in names.iter().enumerate() {
            commit::cancelled(cancel)?;
            let mut entry = archive
                .by_index(i)
                .map_err(|_| zip_problem("ZIP_INVALID"))?;
            let mut updated = None;
            if let Some(item) = targets.get(&i) {
                let mut running = ProcessingResult::new("running");
                running.stage = Some("transform".into());
                running.target_format = Some(rules::target_format(&item.record.original, rule));
                progress(Progress::Item(item.record.item_id.clone(), running));
                let input = decode::read_limited(&mut entry).map_err(Problem::from)?;
                if Some(decode::digest(&input)) != item.digest {
                    return Err(problem(
                        "SOURCE_CHANGED",
                        "ZIP 图片内容已变化，请重新检测",
                        json!({}),
                    ));
                }
                match imaging::candidate(&input, name, rule, cancel) {
                    Ok(candidate) => {
                        let format = candidate.info.actual_format.unwrap();
                        let location = if item.record.original.actual_format != Some(format) {
                            item.record.location.with_extension(format)
                        } else {
                            item.record.location.clone()
                        };
                        let target = match &location {
                            Location::ZipEntry { entry_path, .. } => entry_path.clone(),
                            _ => return Err(zip_problem("ZIP_BUILD_FAILED")),
                        };
                        updated = Some((candidate, location, target));
                    }
                    Err(p) => {
                        if p.code == "CANCELLED" {
                            return Err(p);
                        }
                        progress(Progress::Item(
                            item.record.item_id.clone(),
                            commit::result_for_problem(p),
                        ));
                    }
                }
            } else {
                let hash = hash_entry(&mut entry, cancel)?;
                expected.push((name.clone(), hash, false));
            }
            if let Some((candidate, location, target)) = updated {
                if names
                    .iter()
                    .enumerate()
                    .any(|(j, n)| j != i && n.eq_ignore_ascii_case(&target))
                    || staged
                        .iter()
                        .any(|(_, o)| o.location.name().eq_ignore_ascii_case(&target))
                {
                    if let Some(item) = targets.get(&i) {
                        progress(Progress::Item(
                            item.record.item_id.clone(),
                            commit::result_for_problem(problem(
                                "OUTPUT_NAME_CONFLICT",
                                "ZIP 内目标名称冲突，已跳过",
                                json!({"targetDisplayPath":target}),
                            )),
                        ));
                    }
                    drop(entry);
                    let mut original = archive
                        .by_index(i)
                        .map_err(|_| zip_problem("ZIP_INVALID"))?;
                    let hash = hash_entry(&mut original, cancel)?;
                    drop(original);
                    writer
                        .raw_copy_file(
                            archive
                                .by_index(i)
                                .map_err(|_| zip_problem("ZIP_INVALID"))?,
                        )
                        .map_err(|_| zip_problem("ZIP_BUILD_FAILED"))?;
                    expected.push((name.clone(), hash, false));
                    continue;
                }
                let mut opts = SimpleFileOptions::default().compression_method(entry.compression());
                if let Some(date) = entry.last_modified() {
                    opts = opts.last_modified_time(date);
                }
                if let Some(mode) = entry.unix_mode() {
                    opts = opts.unix_permissions(mode);
                }
                drop(entry);
                writer
                    .start_file(&target, opts)
                    .map_err(|_| zip_problem("ZIP_BUILD_FAILED"))?;
                writer
                    .write_all(&candidate.bytes)
                    .map_err(commit::io_problem)?;
                expected.push((target, decode::digest(&candidate.bytes), true));
                let item = targets[&i];
                let output = VerifiedOutput {
                    location,
                    info: candidate.info,
                };
                staged.push((item.record.item_id.clone(), output));
                let mut waiting = ProcessingResult::new("awaiting_commit");
                waiting.stage = Some("commit".into());
                waiting.target_format = Some(rules::target_format(&item.record.original, rule));
                progress(Progress::Item(item.record.item_id.clone(), waiting));
            } else {
                drop(entry);
                if targets.contains_key(&i) {
                    let mut original = archive
                        .by_index(i)
                        .map_err(|_| zip_problem("ZIP_INVALID"))?;
                    let hash = hash_entry(&mut original, cancel)?;
                    expected.push((name.clone(), hash, false));
                }
                writer
                    .raw_copy_file(
                        archive
                            .by_index(i)
                            .map_err(|_| zip_problem("ZIP_INVALID"))?,
                    )
                    .map_err(|_| zip_problem("ZIP_BUILD_FAILED"))?;
            }
        }
        writer
            .finish()
            .map_err(|_| zip_problem("ZIP_BUILD_FAILED"))?;
    }
    if staged.is_empty() {
        return Ok(false);
    }
    tmp.as_file().sync_all().map_err(commit::io_problem)?;
    progress(Progress::Phase("verifying"));
    {
        let mut verify = ZipArchive::new(File::open(tmp.path()).map_err(commit::io_problem)?)
            .map_err(|_| zip_problem("ZIP_VERIFY_FAILED"))?;
        let actual_names = scan::zip_names(&verify).map_err(Problem::from)?;
        if actual_names.len() != expected.len() {
            return Err(zip_problem("ZIP_VERIFY_FAILED"));
        }
        for (i, (name, hash, changed)) in expected.iter().enumerate() {
            commit::cancelled(cancel)?;
            if actual_names[i] != *name {
                return Err(zip_problem("ZIP_VERIFY_FAILED"));
            }
            let mut entry = verify
                .by_index(i)
                .map_err(|_| zip_problem("ZIP_VERIFY_FAILED"))?;
            if *changed {
                let bytes = decode::read_limited(&mut entry).map_err(Problem::from)?;
                let (_, info) = decode::decode(&bytes, name).map_err(Problem::from)?;
                if decode::digest(&bytes) != *hash || rules::inspect(&info, rule).status != "passed"
                {
                    return Err(zip_problem("ZIP_VERIFY_FAILED"));
                }
            } else if hash_entry(&mut entry, cancel)? != *hash {
                return Err(zip_problem("ZIP_VERIFY_FAILED"));
            }
        }
    }
    drop(archive);
    commit::ensure_source(&source.path, Some(original_digest))?;
    commit::cancelled(cancel)?;
    progress(Progress::Phase("committing"));
    tmp.persist(&source.path)
        .map_err(|_| zip_problem("ZIP_COMMIT_FAILED"))?;
    progress(Progress::Phase("committed"));
    for (item, output) in staged {
        let mut result = ProcessingResult::new("succeeded");
        result.target_format = output.info.actual_format;
        result.output = Some(output);
        result.original_disposition = "replaced".into();
        progress(Progress::Item(item, result));
    }
    Ok(true)
}
