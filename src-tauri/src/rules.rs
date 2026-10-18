use crate::model::*;
use serde_json::json;

pub fn validate(mut rule: RuleSet) -> Result<RuleSet, ApiError> {
    let mut fields = vec![];
    let g = &rule.geometry;
    if g.width == 0 || g.height == 0 || g.width > 1_000_000 || g.height > 1_000_000 {
        fields.push(("rule.geometry", "宽高必须是 1～1,000,000 的整数"));
    }
    if rule.min_bytes.is_some_and(|n| n > SAFE_INT) || rule.max_bytes.is_some_and(|n| n > SAFE_INT)
    {
        fields.push(("rule.minBytes", "文件大小超过可表示范围"));
    }
    if matches!((rule.min_bytes, rule.max_bytes), (Some(a), Some(b)) if a>b) {
        fields.push(("rule.maxBytes", "上限不得低于下限"));
    }
    if rule.allowed_formats.is_empty()
        || rule.allowed_formats.len() > 3
        || rule
            .allowed_formats
            .iter()
            .enumerate()
            .any(|(i, f)| rule.allowed_formats[..i].contains(f))
    {
        fields.push(("rule.allowedFormats", "选择至少一种格式，不能重复"));
    }
    if !fields.is_empty() {
        let mut e = error("INVALID_ARGUMENT", "请修正规则");
        e.field_errors=fields.into_iter().map(|(field,message)| json!({"field":field,"code":"INVALID_ARGUMENT","message":message})).collect();
        return Err(e);
    }
    if rule.geometry.mode == GeometryMode::Ratio {
        let mut a = g.width;
        let mut b = g.height;
        while b != 0 {
            (a, b) = (b, a % b);
        }
        rule.geometry.width /= a;
        rule.geometry.height /= a;
    }
    Ok(rule)
}
pub fn rounded(a: u64, b: u64) -> u32 {
    ((2 * a + b) / (2 * b)) as u32
}
pub fn ratio_matches(w: u32, h: u32, p: u32, q: u32) -> bool {
    h == rounded(w as u64 * q as u64, p as u64) || w == rounded(h as u64 * p as u64, q as u64)
}
pub fn fit(w: u32, h: u32, g: &Geometry) -> (u32, u32) {
    if g.mode == GeometryMode::Exact {
        return (g.width, g.height);
    }
    if w as u64 * g.height as u64 > h as u64 * g.width as u64 {
        (rounded(h as u64 * g.width as u64, g.height as u64), h)
    } else {
        (w, rounded(w as u64 * g.height as u64, g.width as u64))
    }
}
pub fn target_format(info: &ImageInfo, rule: &RuleSet) -> Format {
    info.actual_format
        .filter(|f| rule.allowed_formats.contains(f))
        .unwrap_or(rule.allowed_formats[0])
}
pub fn inspect(info: &ImageInfo, rule: &RuleSet) -> Inspection {
    let mut failures = vec![];
    let bytes = info.bytes.unwrap_or(0);
    if let Some(min) = rule.min_bytes {
        if bytes < min {
            failures.push(problem(
                "SIZE_BELOW_MIN",
                format!("实际 {bytes} B，低于下限 {min} B"),
                json!({"actualBytes":bytes,"minBytes":min}),
            ));
        }
    }
    if let Some(max) = rule.max_bytes {
        if bytes > max {
            failures.push(problem(
                "SIZE_ABOVE_MAX",
                format!("实际 {bytes} B，超过上限 {max} B"),
                json!({"actualBytes":bytes,"maxBytes":max}),
            ));
        }
    }
    let (w, h) = (info.width.unwrap_or(0), info.height.unwrap_or(0));
    let g = &rule.geometry;
    if g.mode == GeometryMode::Exact {
        if (w, h) != (g.width, g.height) {
            failures.push(problem("DIMENSION_MISMATCH",format!("实际 {w}×{h}，要求 {}×{}",g.width,g.height),json!({"actualWidth":w,"actualHeight":h,"expectedWidth":g.width,"expectedHeight":g.height})));
        }
    } else {
        if w < 295 || h < 413 {
            failures.push(problem(
                "DIMENSIONS_BELOW_MIN",
                "比例模式要求宽至少 295、高至少 413，不允许横竖交换",
                json!({"actualWidth":w,"actualHeight":h,"minWidth":295,"minHeight":413}),
            ));
        }
        if !ratio_matches(w, h, g.width, g.height) {
            failures.push(problem("RATIO_MISMATCH",format!("实际 {w}×{h}，要求 {}:{}",g.width,g.height),json!({"actualWidth":w,"actualHeight":h,"ratioWidth":g.width,"ratioHeight":g.height})));
        }
    }
    if !info
        .actual_format
        .is_some_and(|f| rule.allowed_formats.contains(&f))
    {
        failures.push(problem(
            "FORMAT_NOT_ALLOWED",
            format!(
                "实际 {}，允许 {}",
                info.actual_format.map(|f| f.label()).unwrap_or("未知"),
                rule.allowed_formats
                    .iter()
                    .map(|f| f.label())
                    .collect::<Vec<_>>()
                    .join("、")
            ),
            json!({"actualFormat":info.actual_format,"allowedFormats":rule.allowed_formats}),
        ));
    }
    let mut warnings = vec![];
    if let Some(f) = info.actual_format {
        let ext = info.extension.as_deref().unwrap_or("");
        if ext != f.ext() && !(f == Format::Jpeg && ext == "jpeg") {
            warnings.push(problem(
                "EXTENSION_MISMATCH",
                "文件后缀与实际编码不一致；按实际编码检测",
                json!({"extension":info.extension,"actualFormat":f}),
            ));
        }
    }
    Inspection {
        status: if failures.is_empty() {
            "passed"
        } else {
            "noncompliant"
        }
        .into(),
        failures,
        warnings,
    }
}
pub fn skip_reason(info: &ImageInfo, rule: &RuleSet) -> Option<Problem> {
    if let (Some(bytes), Some(min)) = (info.bytes, rule.min_bytes) {
        if bytes < min {
            return Some(problem(
                "BELOW_MIN_NOT_FIXABLE",
                "原文件小于下限，整张跳过",
                json!({"actualBytes":bytes,"minBytes":min}),
            ));
        }
    }
    if rule.geometry.mode == GeometryMode::Ratio {
        let (w, h) = fit(
            info.width.unwrap_or(0),
            info.height.unwrap_or(0),
            &rule.geometry,
        );
        if w < 295 || h < 413 {
            return Some(problem(
                "MIN_DIMENSIONS_NOT_FIXABLE",
                "只缩小无法同时满足比例及 295×413 下限，已跳过",
                json!({"width":w,"height":h}),
            ));
        }
    }
    None
}
