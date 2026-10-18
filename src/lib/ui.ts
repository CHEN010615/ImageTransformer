import type {
  ImageFormat,
  Location,
  ProcessingStatus,
  RuleSet,
} from "./contracts";
export const formatName: Record<ImageFormat, string> = {
  jpeg: "JPG / JPEG",
  png: "PNG",
  bmp: "BMP",
};
export const processingName: Record<ProcessingStatus, string> = {
  not_started: "待处理",
  not_needed: "无需处理",
  not_applicable: "无法处理",
  queued: "等待处理",
  running: "处理中",
  awaiting_commit: "待写入",
  succeeded: "已达标并覆盖",
  unachievable: "无法自动达标",
  failed: "处理失败",
  skipped: "已跳过",
  cancelled: "已取消",
  partial: "新旧文件并存",
};
export const phaseName: Record<string, string> = {
  scan: "检测中",
  prepare: "正在准备处理计划",
  transform: "正在调整图片",
  verify_archive: "正在验证 ZIP",
  commit: "正在写入",
  idle: "",
};
export function locationName(p: Location): string {
  return p.kind === "file"
    ? p.displayPath
    : p.archivePath + " / " + p.entryPath;
}
export function bytesLabel(n: number | null): string {
  if (n === null) return "—";
  return n >= 1048576
    ? (n / 1048576).toFixed(2) + " MiB"
    : n >= 1024
      ? (n / 1024).toFixed(2) + " KiB"
      : n + " B";
}
export function parseBytes(text: string, lower: boolean): number | null {
  if (text.trim() === "") return null;
  if (!/^\d+(\.\d{1,10})?$/.test(text))
    throw new Error("大小须为非负数，最多 10 位小数；留空表示不限");
  const [whole, fraction = ""] = text.split(".");
  const divisor = 10n ** BigInt(fraction.length);
  const numerator = (BigInt(whole) * divisor + BigInt(fraction || "0")) * 1024n;
  const value = lower
    ? (numerator + divisor - 1n) / divisor
    : numerator / divisor;
  if (value > BigInt(Number.MAX_SAFE_INTEGER)) throw new Error("大小超出范围");
  return Number(value);
}
export interface DraftRule {
  min: string;
  max: string;
  mode: "ratio" | "exact";
  width: string;
  height: string;
  formats: ImageFormat[];
}
export function draftOf(r: RuleSet): DraftRule {
  return {
    min: r.minBytes === null ? "" : String(r.minBytes / 1024),
    max: r.maxBytes === null ? "" : String(r.maxBytes / 1024),
    mode: r.geometry.mode,
    width: String(r.geometry.width),
    height: String(r.geometry.height),
    formats: [...r.allowedFormats],
  };
}
export function ruleOf(d: DraftRule): RuleSet {
  const width = Number(d.width),
    height = Number(d.height);
  if (
    !Number.isInteger(width) ||
    !Number.isInteger(height) ||
    width < 1 ||
    height < 1 ||
    width > 1e6 ||
    height > 1e6
  )
    throw new Error("宽高必须是 1～1,000,000 的整数");
  if (!d.formats.length) throw new Error("至少选择一种格式");
  const minBytes = parseBytes(d.min, true),
    maxBytes = parseBytes(d.max, false);
  if (minBytes !== null && maxBytes !== null && minBytes > maxBytes)
    throw new Error("大小下限不能高于上限");
  return {
    minBytes,
    maxBytes,
    geometry: { mode: d.mode, width, height },
    allowedFormats: [...d.formats],
  };
}
export const initialRule: RuleSet = {
  minBytes: null,
  maxBytes: null,
  geometry: { mode: "ratio", width: 1, height: 1 },
  allowedFormats: ["jpeg", "png", "bmp"],
};
export function errorMessage(e: unknown): string {
  return typeof e === "object" && e !== null && "message" in e
    ? String(e.message)
    : String(e);
}
export function newer(
  current: { jobId: string; revision: number } | null,
  next: { jobId: string; revision: number },
): boolean {
  return (
    !current ||
    (current.jobId === next.jobId && next.revision >= current.revision)
  );
}

export function shortFormat(format: ImageFormat | null): string {
  return format === "jpeg" ? "JPG" : (format?.toUpperCase() ?? "未知");
}
export function geometryLabel(rule: RuleSet): string {
  return (
    rule.geometry.width +
    (rule.geometry.mode === "exact" ? " × " : " : ") +
    rule.geometry.height +
    (rule.geometry.mode === "exact" ? " px" : " 比例")
  );
}
export function sizeRangeLabel(rule: RuleSet): string {
  if (rule.minBytes === null && rule.maxBytes === null) return "体积不限";
  if (rule.minBytes === null) return "≤ " + bytesLabel(rule.maxBytes);
  if (rule.maxBytes === null) return "≥ " + bytesLabel(rule.minBytes);
  const lower = bytesLabel(rule.minBytes),
    upper = bytesLabel(rule.maxBytes);
  const [low, lowUnit] = lower.split(" "),
    [high, highUnit] = upper.split(" ");
  return lowUnit === highUnit
    ? low.replace(/\.00$/, "") +
        " – " +
        high.replace(/\.00$/, "") +
        " " +
        lowUnit
    : lower + " – " + upper;
}
