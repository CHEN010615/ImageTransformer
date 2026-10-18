use crate::{model::*, rules};
use serde::Deserialize;
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveRequest {
    pub mode: String,
    pub expected_store_revision: u64,
    pub rule_id: Option<String>,
    pub expected_revision: Option<u64>,
    pub name: String,
    pub rule: RuleSet,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeleteRequest {
    pub rule_id: String,
    pub expected_revision: u64,
    pub expected_store_revision: u64,
}
pub struct Presets {
    pub path: PathBuf,
    observed: Option<Option<[u8; 32]>>,
}
impl Presets {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            observed: None,
        }
    }
    fn disk(&self) -> Result<(RuleStore, Option<[u8; 32]>), ApiError> {
        if !self.path.exists() {
            return Ok((RuleStore::default(), None));
        }
        let mut bytes = Vec::new();
        fs::File::open(&self.path)
            .and_then(|f| f.take(2 * 1024 * 1024 + 1).read_to_end(&mut bytes))
            .map_err(|_| error("RULE_STORE_CORRUPT", "无法读取规则文件"))?;
        if bytes.len() > 2 * 1024 * 1024 {
            return Err(error("RULE_STORE_CORRUPT", "规则文件过大"));
        }
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| error("RULE_STORE_CORRUPT", "规则文件损坏，已保留原文件"))?;
        if value.get("schemaVersion").and_then(|x| x.as_u64()) != Some(1) {
            return Err(error("RULE_SCHEMA_UNSUPPORTED", "不支持此规则文件版本"));
        }
        let store: RuleStore = serde_json::from_value(value)
            .map_err(|_| error("RULE_STORE_CORRUPT", "规则字段无效，已保留原文件"))?;
        let mut ids = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        if store.store_revision > SAFE_INT || store.rules.len() > 1000 {
            return Err(error("RULE_STORE_CORRUPT", "规则文件超过范围"));
        }
        for r in &store.rules {
            if !ids.insert(&r.id)
                || !names.insert(normal_name(&r.name)?)
                || r.revision == 0
                || r.revision > SAFE_INT
            {
                return Err(error("RULE_STORE_CORRUPT", "规则编号、名称或修订重复/无效"));
            }
            rules::validate(r.rule.clone())
                .map_err(|_| error("RULE_STORE_CORRUPT", "保存的规则无效"))?;
        }
        Ok((store, Some(crate::decode::digest(&bytes))))
    }
    pub fn list(&mut self) -> Result<RuleStore, ApiError> {
        let (store, hash) = self.disk()?;
        self.observed = Some(hash);
        Ok(store)
    }
    fn current(&self, revision: u64) -> Result<RuleStore, ApiError> {
        let (store, hash) = self.disk()?;
        if store.store_revision != revision || self.observed.is_some_and(|old| old != hash) {
            return Err(error("RULE_CONFLICT", "规则已变化，请重新载入后编辑"));
        }
        Ok(store)
    }
    fn write(&mut self, store: &RuleStore) -> Result<(), ApiError> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| error("RULE_STORE_WRITE_FAILED", "配置目录无效"))?;
        fs::create_dir_all(parent)
            .map_err(|_| error("RULE_STORE_WRITE_FAILED", "无法创建配置目录"))?;
        let data = serde_json::to_vec_pretty(store)
            .map_err(|_| error("RULE_STORE_WRITE_FAILED", "规则序列化失败"))?;
        let mut tmp = tempfile::NamedTempFile::new_in(parent)
            .map_err(|_| error("RULE_STORE_WRITE_FAILED", "无法写入规则临时文件"))?;
        tmp.write_all(&data)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| error("RULE_STORE_WRITE_FAILED", "规则写入失败，原文件保留"))?;
        tmp.persist(&self.path)
            .map_err(|_| error("RULE_STORE_WRITE_FAILED", "规则替换失败，原文件保留"))?;
        self.observed = Some(Some(crate::decode::digest(&data)));
        Ok(())
    }
    pub fn save(&mut self, request: SaveRequest) -> Result<serde_json::Value, ApiError> {
        let mut store = self.current(request.expected_store_revision)?;
        let name = normal_name(&request.name)?;
        let rule = rules::validate(request.rule)?;
        if store
            .rules
            .iter()
            .any(|r| r.name == name && Some(&r.id) != request.rule_id.as_ref())
        {
            return Err(error("RULE_NAME_EXISTS", "同名规则已存在，请编辑已有规则"));
        }
        let saved = match request.mode.as_str() {
            "create" if request.rule_id.is_none() && request.expected_revision.is_none() => {
                if store.rules.len() >= 1000 {
                    return Err(error("RESOURCE_LIMIT", "最多保存 1000 套规则"));
                }
                let saved = SavedRule {
                    id: id("rule"),
                    name,
                    revision: 1,
                    created_at: now(),
                    updated_at: now(),
                    rule,
                };
                store.rules.push(saved.clone());
                saved
            }
            "update" => {
                let r = store
                    .rules
                    .iter_mut()
                    .find(|r| Some(&r.id) == request.rule_id.as_ref())
                    .ok_or_else(|| error("RULE_NOT_FOUND", "规则不存在"))?;
                if Some(r.revision) != request.expected_revision || r.revision >= SAFE_INT {
                    return Err(error("RULE_CONFLICT", "规则修订已变化"));
                }
                r.name = name;
                r.rule = rule;
                r.revision += 1;
                r.updated_at = now();
                r.clone()
            }
            _ => return Err(error("INVALID_ARGUMENT", "保存规则参数无效")),
        };
        if store.store_revision >= SAFE_INT {
            return Err(error("RULE_CONFLICT", "规则修订超出范围"));
        }
        store.store_revision += 1;
        self.write(&store)?;
        Ok(serde_json::json!({"storeRevision":store.store_revision,"savedRule":saved}))
    }
    pub fn delete(&mut self, r: DeleteRequest) -> Result<serde_json::Value, ApiError> {
        let mut store = self.current(r.expected_store_revision)?;
        let item = store
            .rules
            .iter()
            .find(|x| x.id == r.rule_id)
            .ok_or_else(|| error("RULE_NOT_FOUND", "规则不存在"))?;
        if item.revision != r.expected_revision || store.store_revision >= SAFE_INT {
            return Err(error("RULE_CONFLICT", "规则修订已变化"));
        }
        store.rules.retain(|x| x.id != r.rule_id);
        store.store_revision += 1;
        self.write(&store)?;
        Ok(serde_json::json!({"storeRevision":store.store_revision,"deletedId":r.rule_id}))
    }
}
fn normal_name(s: &str) -> Result<String, ApiError> {
    let name: String = s.trim().nfc().collect();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(error(
            "INVALID_ARGUMENT",
            "规则名称需为 1～64 字且不含控制字符",
        ));
    }
    Ok(name)
}
