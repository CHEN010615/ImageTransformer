import { useState } from "react";
import type {
  ImageRecord,
  JobSnapshot,
  ProcessingStatus,
  ResultPage,
  ResultQuery,
} from "../lib/contracts";
import {
  bytesLabel,
  geometryLabel,
  locationName,
  processingName,
  sizeRangeLabel,
  shortFormat,
} from "../lib/ui";
import { Icon } from "./Icon";
interface Props {
  page: ResultPage | null;
  query: ResultQuery;
  onQuery: (v: ResultQuery) => void;
  processing: boolean;
  loading: boolean;
  job: JobSnapshot;
}
function filename(item: ImageRecord) {
  return locationName(item.location).split(/[\\/]/).pop() ?? "图片";
}
function dimensions(info: ImageRecord["original"]) {
  return info.width !== null && info.height !== null
    ? info.width + " × " + info.height + " px"
    : "尺寸不可用";
}
function Diagnostics({ item }: { item: ImageRecord }) {
  if (item.inspection.status === "passed")
    return (
      <span className="status-tag success">
        <Icon name="check" />
        规格完全一致（已通过）
      </span>
    );
  const labels: Record<string, string> = {
    RATIO_MISMATCH: "比例不符",
    DIMENSION_MISMATCH: "拉伸调整",
    DIMENSIONS_BELOW_MIN: "尺寸低于下限",
    SIZE_ABOVE_MAX: "体积超限",
    SIZE_BELOW_MIN: "低于下限，跳过",
    FORMAT_NOT_ALLOWED: "格式不符",
  };
  return (
    <details className="diagnostics">
      <summary className="diagnostic-tags" aria-label="展开检测原因">
        {item.inspection.failures.map((failure, index) => (
          <span
            key={index}
            className={
              "status-tag " +
              (item.inspection.status === "unreadable"
                ? "error"
                : failure.code.includes("MIN")
                  ? "warning"
                  : "accent")
            }
            title={failure.message}
          >
            {item.inspection.status === "unreadable" && <Icon name="cancel" />}
            {labels[failure.code] ?? "文件无法处理"}
          </span>
        ))}
        <Icon name="expand_more" />
      </summary>
      <div className="diagnostic-reasons">
        {item.inspection.failures.map((problem, index) => (
          <p key={index}>{problem.message}</p>
        ))}
      </div>
    </details>
  );
}
export function ResultTable({
  page,
  query,
  onQuery,
  processing,
  loading,
  job,
}: Props) {
  const [expanded, setExpanded] = useState(false);
  const update = (v: Partial<ResultQuery>) =>
    onQuery({ ...query, ...v, offset: 0 });
  const items = page?.items ?? [];
  const pages = Math.max(1, Math.ceil((page?.total ?? 0) / query.limit));
  const index = Math.floor(query.offset / query.limit) + 1;
  const filters = (
    <div className="result-filters">
      <div className="result-tabs" role="group" aria-label="检测结果筛选">
        {(
          [
            ["noncompliant", "待调整", job.scan.noncompliant],
            ["all", "全部清单", job.scan.inspected],
            ["passed", "已合规", job.scan.passed],
            ["unreadable", "无法处理", job.scan.unreadable],
          ] as const
        ).map(([value, label, count]) => (
          <button
            key={value}
            aria-pressed={query.inspection === value}
            className={query.inspection === value ? "selected" : ""}
            onClick={() => update({ inspection: value })}
          >
            {label}
            <span>{count}</span>
          </button>
        ))}
      </div>
      <label className="search-input">
        <Icon name="search" />
        <input
          aria-label="搜索图片路径"
          placeholder="快速检索文件名、路径…"
          value={query.search}
          onChange={(e) => update({ search: e.target.value })}
        />
      </label>
      {processing && (
        <select
          aria-label="处理结果筛选"
          value={query.processing}
          onChange={(e) =>
            update({ processing: e.target.value as ProcessingStatus | "all" })
          }
        >
          <option value="all">全部处理结果</option>
          {Object.entries(processingName).map(([key, label]) => (
            <option key={key} value={key}>
              {label}
            </option>
          ))}
        </select>
      )}
    </div>
  );
  const pagination = (
    <div className="pagination">
      <span>
        显示 {page?.total ? query.offset + 1 : 0} –{" "}
        {Math.min(query.offset + items.length, page?.total ?? 0)} / 共{" "}
        {page?.total ?? 0} 项
        <span className="pagination-note"> · 执行模式：批量规则检测与处理</span>
      </span>
      <div>
        <button
          disabled={query.offset === 0 || loading}
          onClick={() =>
            onQuery({
              ...query,
              offset: Math.max(0, query.offset - query.limit),
            })
          }
        >
          上一页
        </button>
        {Array.from(
          { length: Math.min(3, pages) },
          (_, i) => Math.max(1, Math.min(index - 1, pages - 2)) + i,
        ).map((n) => (
          <button
            className={index === n ? "current" : ""}
            aria-label={"第 " + n + " 页"}
            key={n}
            onClick={() => onQuery({ ...query, offset: (n - 1) * query.limit })}
          >
            {n}
          </button>
        ))}
        <button
          disabled={
            !page || query.offset + query.limit >= page.total || loading
          }
          onClick={() =>
            onQuery({ ...query, offset: query.offset + query.limit })
          }
        >
          下一页
        </button>
      </div>
    </div>
  );
  if (processing)
    return (
      <section className="audit-panel" aria-busy={loading}>
        <div className="audit-heading">
          <h2>
            <Icon name="description" />
            处理清单审计摘要 <small>共 {page?.total ?? 0} 项</small>
          </h2>
          <button
            className="text-button"
            onClick={() => {
              setExpanded(!expanded);
              if (expanded)
                onQuery({
                  ...query,
                  ...{
                    offset: 0,
                    inspection: "all",
                    processing: "all",
                    search: "",
                  },
                });
            }}
          >
            {expanded ? "收起完整清单" : "查看全部记录"}
          </button>
        </div>
        {expanded && filters}
        <div className={"audit-list " + (expanded ? "expanded" : "")}>
          {(expanded ? items : items.slice(0, 3)).map((item) => {
            const result = item.processing,
              output = result.output;
            const tone =
              result.status === "succeeded"
                ? "success"
                : ["failed", "partial", "not_applicable"].includes(
                      result.status,
                    )
                  ? "error"
                  : ["skipped", "unachievable", "cancelled"].includes(
                        result.status,
                      )
                    ? "warning"
                    : "neutral";
            return (
              <article className="audit-row" key={item.itemId}>
                <span className="file-icon">
                  <Icon
                    name={
                      result.status === "succeeded"
                        ? "image"
                        : tone === "warning"
                          ? "report_problem"
                          : tone === "error"
                            ? "cancel"
                            : "hourglass_top"
                    }
                  />
                </span>
                <div className="audit-info">
                  <strong title={locationName(item.location)}>
                    {filename(item)}
                  </strong>
                  <p className="mono">
                    原 {bytesLabel(item.original.bytes)}{" "}
                    <span className="muted">({dimensions(item.original)})</span>
                    <span className="audit-arrow">→</span>
                    {output ? (
                      <>
                        <span>
                          现{" "}
                          <b className="success-text">
                            {bytesLabel(output.info.bytes)}
                          </b>{" "}
                          ({dimensions(output.info)}{" "}
                          {shortFormat(output.info.actualFormat)})
                        </span>
                      </>
                    ) : (
                      <span>
                        {result.problem?.message ??
                          item.inspection.failures[0]?.message ??
                          processingName[result.status]}
                      </span>
                    )}
                  </p>
                  {output && result.problem && (
                    <p className="error-text">{result.problem.message}</p>
                  )}
                  {(expanded || result.status === "partial") && (
                    <p className="audit-path">
                      原路径：{locationName(item.location)}
                      {output &&
                        locationName(output.location) !==
                          locationName(item.location) && (
                          <>
                            <br />
                            现路径：{locationName(output.location)}
                          </>
                        )}
                    </p>
                  )}{" "}
                </div>
                <span className={"status-tag " + tone}>
                  <Icon
                    name={
                      tone === "success"
                        ? "check"
                        : tone === "error"
                          ? "cancel"
                          : "shield"
                    }
                  />
                  {processingName[result.status]}
                </span>
              </article>
            );
          })}
          {items.length === 0 && (
            <div className="empty">
              {loading ? "正在加载…" : "暂无符合条件的记录"}
            </div>
          )}
        </div>
        {expanded && pagination}
      </section>
    );
  return (
    <div className="result-section">
      {filters}
      <section className="results" aria-busy={loading}>
        <div className="table-scroll">
          <table>
            <thead>
              <tr>
                <th>文件名称 / 路径</th>
                <th>当前参数</th>
                <th>目标规格</th>
                <th>检测诊断 / 操作方案</th>
              </tr>
            </thead>
            <tbody>
              {items.map((item) => (
                <tr key={item.itemId}>
                  <td>
                    <div className="file-cell">
                      <span
                        className={
                          "file-icon " +
                          (item.inspection.status === "passed"
                            ? "success"
                            : item.inspection.status === "unreadable"
                              ? "error"
                              : "")
                        }
                      >
                        <Icon
                          name={
                            item.inspection.status === "passed"
                              ? "check"
                              : item.inspection.status === "unreadable"
                                ? "report_problem"
                                : "image"
                          }
                        />
                        <small>
                          {item.original.extension?.toUpperCase() ?? "IMG"}
                        </small>
                      </span>
                      <div className="file-name">
                        <strong title={locationName(item.location)}>
                          {filename(item)}
                        </strong>
                        <span title={locationName(item.location)}>
                          {locationName(item.location)}
                        </span>
                      </div>
                    </div>
                  </td>
                  <td className="mono">
                    <div
                      className={
                        item.inspection.status === "passed"
                          ? "success-text"
                          : ""
                      }
                    >
                      {dimensions(item.original)}
                    </div>
                    <div className="muted">
                      {bytesLabel(item.original.bytes)} ·{" "}
                      {shortFormat(item.original.actualFormat)}
                      {item.original.extension
                        ? " / ." + item.original.extension
                        : ""}
                    </div>
                  </td>
                  <td className="mono">
                    <div>{geometryLabel(job.ruleSnapshot)}</div>
                    <div className="muted">
                      {sizeRangeLabel(job.ruleSnapshot)} ·{" "}
                      {job.ruleSnapshot.allowedFormats
                        .map(shortFormat)
                        .join(" / ")}
                    </div>
                  </td>
                  <td>
                    <Diagnostics item={item} />
                    {item.inspection.warnings.map((w, i) => (
                      <small className="warning-text" title={w.message} key={i}>
                        {w.message}
                      </small>
                    ))}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {!items.length && (
            <div className="empty">
              {loading ? "正在检测并加载结果…" : "暂无符合条件的图片"}
            </div>
          )}
        </div>
        {pagination}
      </section>
    </div>
  );
}
