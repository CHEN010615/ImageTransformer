import type { DraftRule } from "../lib/ui";
import type {
  JobSnapshot,
  ProcessingPlan,
  ResultPage,
  ResultQuery,
  RuleStore,
  SourceIssue,
  SourceKind,
  SourceRef,
} from "../lib/contracts";
import {
  geometryLabel,
  phaseName,
  shortFormat,
  sizeRangeLabel,
} from "../lib/ui";
import { RuleEditor } from "./RuleEditor";
import { ResultTable } from "./ResultTable";
import { Icon } from "./Icon";
import { Metric, ProgressRail } from "./ProgressRail";

export interface WorkspaceProps {
  step: number;
  source: SourceRef | null;
  draft: DraftRule;
  store: RuleStore | null;
  selected: string;
  name: string;
  job: JobSnapshot | null;
  plan: ProcessingPlan | null;
  confirmed: boolean;
  page: ResultPage | null;
  query: ResultQuery;
  issues: SourceIssue[];
  busy: boolean;
  loading: boolean;
  error: string;
  notice: string;
  dragging: boolean;
  theme: "light" | "dark";
  native: boolean;
  setStep: (step: number) => void;
  setDraft: (d: DraftRule) => void;
  setName: (n: string) => void;
  setConfirmed: (value: boolean) => void;
  setQuery: (q: ResultQuery) => void;
  setTheme: (t: "light" | "dark") => void;
  clearError: () => void;
  choose: (kind: SourceKind | null) => void;
  selectRule: (id: string) => void;
  saveRule: (update: boolean) => void;
  deleteRule: () => void;
  scan: () => void;
  prepare: () => void;
  process: () => void;
  cancel: () => void;
  reset: () => void;
  resetRule: () => void;
  windowAction: (action: "close" | "minimize" | "maximize") => void;
}
const navLabels = ["导入与规则", "检查结果", "确认与处理", "完成"];
export function Workspace(p: WorkspaceProps) {
  const { step, job, plan } = p;
  const macos =
    typeof navigator !== "undefined" && /Mac/.test(navigator.platform);
  const active = !!job && !job.canRelease;
  const counts = job?.processing;
  const settled = counts
    ? counts.succeeded +
      counts.failed +
      counts.unachievable +
      counts.skipped +
      counts.cancelled +
      counts.partial
    : 0;
  return (
    <div
      className={"app screen-" + step}
      data-platform={macos ? "macos" : "windows"}
    >
      <header className="window-header" data-tauri-drag-region>
        <div className="window-brand" data-tauri-drag-region>
          {macos && (
            <div className="native-window-controls" aria-hidden="true" />
          )}
          <div className="brand" data-tauri-drag-region>
            <Icon name="tune" />
            <strong data-tauri-drag-region>ImageTransformer</strong>
            <span className="engine-version mono">v0.1.2 Engine</span>
          </div>
        </div>
        <nav className="header-steps" aria-label="操作步骤">
          {navLabels.map((label, i) => (
            <span key={label}>
              {i > 0 && <Icon name="chevron_right" />}
              <button
                aria-current={step === i ? "step" : undefined}
                className={step === i ? "selected" : ""}
                disabled={i !== step && !(i === 1 && step === 2 && !p.busy)}
                onClick={() => p.setStep(i)}
              >
                {i + 1}. {label}
              </button>
            </span>
          ))}
        </nav>
        <div className="theme-toggle" role="radiogroup" aria-label="主题切换">
          {(["light", "dark"] as const).map((t) => (
            <button
              key={t}
              role="radio"
              aria-checked={p.theme === t}
              className={p.theme === t ? "selected" : ""}
              onClick={() => p.setTheme(t)}
            >
              <Icon name={t === "light" ? "light_mode" : "dark_mode"} />
              {t === "light" ? "浅色" : "深色"}
            </button>
          ))}
        </div>
        {!macos && (
          <div className="window-controls" aria-label="窗口控制">
            <button
              aria-label="最小化窗口"
              disabled={!p.native}
              onClick={() => p.windowAction("minimize")}
            >
              <svg
                width="10"
                height="10"
                viewBox="0 0 10 10"
                aria-hidden="true"
              >
                <path d="M0 5h10" />
              </svg>
            </button>
            <button
              aria-label="最大化或还原窗口"
              disabled={!p.native}
              onClick={() => p.windowAction("maximize")}
            >
              <svg
                width="10"
                height="10"
                viewBox="0 0 10 10"
                aria-hidden="true"
              >
                <rect x=".5" y=".5" width="9" height="9" />
              </svg>
            </button>
            <button
              className="window-close"
              aria-label="关闭窗口"
              disabled={!p.native}
              onClick={() => p.windowAction("close")}
            >
              <svg
                width="10"
                height="10"
                viewBox="0 0 10 10"
                aria-hidden="true"
              >
                <path d="m.5.5 9 9m0-9-9 9" />
              </svg>
            </button>
          </div>
        )}
      </header>
      <main>
        <div className="page-content">
          {!p.native && (
            <div className="banner preview-note">
              界面预览 · 文件检测与处理请在桌面软件中执行
            </div>
          )}
          {p.error && (
            <div className="banner error-banner" role="alert">
              <span>{p.error}</span>
              <button
                className="text-button"
                aria-label="关闭错误提示"
                onClick={p.clearError}
              >
                <Icon name="close" />
              </button>
            </div>
          )}
          {p.notice && (
            <div className="banner success-banner" role="status">
              {p.notice}
            </div>
          )}
          {step === 0 && (
            <>
              <header className="import-heading">
                <h1>选择待处理图片与规格要求</h1>
                <p>
                  支持图片、文件夹或 ZIP
                  压缩包，自动识别格式与尺寸并在本地完成检测
                </p>
              </header>
              <section className="import-source">
                <div className={"dropzone " + (p.dragging ? "dragging" : "")}>
                  <div className="drop-glow" />
                  <div className="upload-icon">
                    <Icon name="cloud_upload" />
                  </div>
                  <div>
                    <h2>拖拽文件夹、ZIP 压缩包或图片至此</h2>
                    <p>支持批量递归遍历子目录中的 JPG、JPEG、PNG、BMP 图片</p>
                  </div>
                  <div className="source-actions">
                    <button
                      disabled={!p.native || p.busy}
                      onClick={() => p.choose("directory")}
                    >
                      <Icon name="folder_open" />
                      浏览文件夹
                    </button>
                    <span>或</span>
                    <button
                      disabled={!p.native || p.busy}
                      onClick={() => p.choose(null)}
                    >
                      <Icon name="attach_file" />
                      选择单文件 / ZIP
                    </button>
                  </div>
                </div>
                <div className="source-chip">
                  <span className="source-icon">
                    <Icon
                      name={
                        p.source?.kind === "directory"
                          ? "folder_open"
                          : p.source?.kind === "file"
                            ? "image"
                            : "folder_zip"
                      }
                    />
                  </span>
                  <div className="source-info">
                    <div>
                      <strong>
                        {p.source
                          ? "已选: " + p.source.displayName
                          : "尚未选择图片来源"}
                      </strong>
                      {p.source && (
                        <span className="status-tag success">已选择</span>
                      )}
                    </div>
                    <p className="mono" title={p.source?.displayPath}>
                      {p.source?.displayPath ??
                        "选择一个目录、ZIP 压缩包或单张图片"}
                    </p>
                  </div>
                  <button
                    className="text-button"
                    disabled={!p.native || p.busy}
                    onClick={() =>
                      p.choose(
                        p.source?.kind === "directory" ? "directory" : null,
                      )
                    }
                  >
                    <Icon name="swap_horiz" />
                    更换源
                  </button>
                </div>
              </section>
              <RuleEditor
                draft={p.draft}
                onChange={p.setDraft}
                disabled={p.busy || !p.native}
                store={p.store}
                selected={p.selected}
                onSelect={p.selectRule}
                name={p.name}
                onName={p.setName}
                onSave={p.saveRule}
                onDelete={p.deleteRule}
                error={p.error}
                notice={p.notice}
              />
              <div className="import-actions">
                <p>
                  <Icon name="verified_user" />
                  提示: 检测仅做规则比对，不会修改任何源文件
                </p>
                <div>
                  <button
                    className="text-button"
                    disabled={p.busy}
                    onClick={p.resetRule}
                  >
                    重置参数
                  </button>
                  <button
                    className="primary"
                    disabled={!p.native || !p.source || p.busy}
                    onClick={p.scan}
                  >
                    开始检查
                    <Icon name="arrow_forward" />
                  </button>
                </div>
              </div>
            </>
          )}
          {job && step === 1 && (
            <>
              <ProgressRail step={1} />
              <header className="results-heading">
                <div>
                  <p className="eyebrow mono">
                    <i />
                    {active ? "SCAN IN PROGRESS" : "SCAN COMPLETED"} ·{" "}
                    {p.selected ? "SAVED RULE PROFILE" : "CUSTOM RULE PROFILE"}
                  </p>
                  <h1>
                    {active ? (
                      "正在检测图片…"
                    ) : (
                      <>
                        检测完成：发现 <em>{job.scan.noncompliant}</em>{" "}
                        张图片需适配调整
                      </>
                    )}
                  </h1>
                </div>
                <span
                  className="rule-summary mono"
                  title={job.source.displayPath}
                >
                  <Icon name="verified" />
                  规格标准：{geometryLabel(job.ruleSnapshot)} ·{" "}
                  {sizeRangeLabel(job.ruleSnapshot)} ·{" "}
                  {job.ruleSnapshot.allowedFormats.map(shortFormat).join("/")}
                </span>
              </header>
              <div className="metrics">
                <Metric
                  label="扫描总量"
                  value={job.scan.inspected}
                  total={job.scan.inspected}
                />
                <Metric
                  label="完全合规（直通）"
                  value={job.scan.passed}
                  total={job.scan.inspected}
                  tone="success"
                  icon="check_circle"
                  percent
                />
                <Metric
                  label="待调整处理"
                  value={job.scan.noncompliant}
                  total={job.scan.inspected}
                  tone="accent"
                  icon="auto_fix_high"
                  percent
                />
                <Metric
                  label="异常 / 无法处理"
                  value={job.scan.unreadable}
                  total={job.scan.inspected}
                  tone="error"
                  icon="block"
                  percent
                />
              </div>
              {active && (
                <div className="activity" role="status">
                  <span className="spinner" />
                  {phaseName[job.phase] ?? "正在执行"} · 已发现{" "}
                  {job.scan.discovered} 张图片
                </div>
              )}
              {job.scanCoverage !== "complete" && job.state !== "scanning" && (
                <div className="banner">
                  部分路径未完成检测。取消或失败的任务需重新检测，详情见来源提示。
                </div>
              )}
              <ResultTable
                page={p.page}
                query={p.query}
                onQuery={p.setQuery}
                processing={false}
                loading={p.loading}
                job={job}
              />
              <div className="scan-actions">
                <div className="scan-actions-inner">
                  <button
                    disabled={p.busy || !job.canRelease}
                    onClick={p.reset}
                  >
                    <Icon name="arrow_back" />
                    重新配置规则
                  </button>
                  <div className="scan-action-end">
                    <div>
                      <p>
                        <i />
                        检测到 <strong>{job.scan.noncompliant}</strong>{" "}
                        张不合格图片
                      </p>
                      <small>
                        {job.scan.unreadable} 张文件无法处理 · 已忽略{" "}
                        {job.scan.ignoredEntries} 个非图片项
                      </small>
                    </div>
                    {job.canCancel && (
                      <button onClick={p.cancel}>取消检测</button>
                    )}
                    <button
                      className="primary"
                      disabled={
                        p.busy || !job.canPrepare || !job.scan.noncompliant
                      }
                      onClick={p.prepare}
                    >
                      {job.state === "preparing"
                        ? "正在准备…"
                        : "下一步：确认处理"}
                      <Icon name="arrow_forward" />
                    </button>
                  </div>
                </div>
              </div>
            </>
          )}
          {job && step === 2 && plan && (
            <>
              <ProgressRail step={2} />
              <section className="confirmation-panel">
                <header className="confirmation-heading">
                  <div className="shield-icon">
                    <Icon name="shield" />
                  </div>
                  <div>
                    <div>
                      <h1>批量处理确认</h1>
                      <span className="status-tag warning">不可撤销操作</span>
                    </div>
                    <p>
                      请仔细确认以下处理规则与覆盖范围。确认后将立即对本地图片执行批量处理，复检达标后写回原文件。
                    </p>
                  </div>
                </header>
                <div className="confirmation-cards">
                  <article>
                    <div className="confirmation-card-heading">
                      <h2>
                        <Icon name="warning" className="error-text" />
                        覆盖写入
                      </h2>
                      <span className="status-tag error">无历史回退</span>
                    </div>
                    <div className="visual-example">
                      <div>
                        <Icon name="folder_zip" />
                        <small>源文件</small>
                      </div>
                      <Icon name="arrow_forward" />
                      <div className="error-text">
                        <Icon name="save" />
                        <small>直接覆盖</small>
                      </div>
                    </div>
                    <p>
                      直接更新原图片
                      {job.source.kind === "zip" ? "所在的 ZIP 压缩包" : ""}
                      ，软件不提供撤销备份，请确保已备份重要底稿。
                    </p>
                  </article>
                  <article>
                    <div className="confirmation-card-heading">
                      <h2>
                        <Icon name="aspect_ratio" className="blue-text" />
                        画面调整
                      </h2>
                      <span className="status-tag blue">
                        {job.ruleSnapshot.geometry.mode === "ratio"
                          ? "比例调整"
                          : "固定规格"}
                      </span>
                    </div>
                    <div className="visual-example">
                      <div>
                        <span className="aspect-before">原图</span>
                        <small>原始</small>
                      </div>
                      <Icon name="transform" className="blue-text" />
                      <div className="accent-text">
                        <span className="aspect-after">
                          {job.ruleSnapshot.geometry.width}×
                          {job.ruleSnapshot.geometry.height}
                        </span>
                        <small>目标规格</small>
                      </div>
                    </div>
                    <p>
                      拉伸调整至 {geometryLabel(job.ruleSnapshot)}
                      ，不裁剪、不留白，画面可能变形。
                      {job.ruleSnapshot.geometry.mode === "ratio"
                        ? "仅缩小，宽≥295、高≥413。"
                        : "精确像素模式允许放大。"}
                    </p>
                  </article>
                  <article>
                    <div className="confirmation-card-heading">
                      <h2>
                        <Icon name="auto_fix_high" className="success-text" />
                        格式统一
                      </h2>
                      <span className="status-tag success">
                        {shortFormat(plan.defaultTargetFormat)} 首选
                      </span>
                    </div>
                    <div className="visual-example">
                      <div>
                        <span className="format-example mono">原格式</span>
                        <small>透明背景</small>
                      </div>
                      <Icon name="arrow_right_alt" />
                      <div>
                        <span className="format-example target mono">
                          {shortFormat(plan.defaultTargetFormat)}
                          {plan.defaultTargetFormat === "png" ? "" : " 白底"}
                        </span>
                        <small className="success-text">
                          {plan.defaultTargetFormat === "png"
                            ? "保留透明"
                            : "标准底色"}
                        </small>
                      </div>
                    </div>
                    <p>
                      需转换时默认使用第一种允许格式{" "}
                      {shortFormat(plan.defaultTargetFormat)}
                      ，已允许的格式保持。转 JPG / BMP 时透明处填充白色。
                    </p>
                  </article>
                </div>
                <div className="scope-summary">
                  <details className="policy-details">
                    <summary>
                      <Icon name="checklist" />
                      任务作业范围统计
                      <Icon name="expand_more" />
                    </summary>
                    <div className="policy-popover">
                      <p className="processing-policy">
                        JPEG 最低质量 50，每张最多尝试 5
                        次；尺寸与体积同时达标才覆盖。
                        {job.source.kind === "zip"
                          ? " ZIP 整包验证后统一写回。"
                          : ""}
                      </p>
                      {plan.skipReasons.map((r) => (
                        <p key={r.code}>
                          {r.count} 张：
                          {r.code === "BELOW_MIN_NOT_FIXABLE"
                            ? "低于文件大小下限"
                            : r.code === "MIN_DIMENSIONS_NOT_FIXABLE"
                              ? "无法在原尺寸内满足比例与最小尺寸"
                              : r.code === "OUTPUT_NAME_CONFLICT"
                                ? "目标文件名称冲突"
                                : "源文件发生变化或不满足处理条件"}
                        </p>
                      ))}
                    </div>
                  </details>
                  <div>
                    <span>
                      <i className="accent-dot" />
                      预计调整: <b>{plan.eligibleCount} 张</b>
                    </span>
                    <span>
                      <i className="warning-dot" />
                      自动跳过: <b>{plan.skippedCount} 张</b>
                    </span>
                    <span>
                      <i className="error-dot" />
                      无法读取: <b>{job.scan.unreadable} 张</b>
                    </span>
                  </div>
                </div>
                {plan.blockingProblems.map((problem, i) => (
                  <div className="banner error-banner" key={i}>
                    {problem.message}
                  </div>
                ))}
                <label className="confirm-check">
                  <input
                    type="checkbox"
                    checked={p.confirmed}
                    disabled={!plan.planId || p.busy}
                    onChange={(e) => p.setConfirmed(e.target.checked)}
                  />
                  <span>
                    我已知晓覆盖写入、拉伸及默认格式规则，确认执行本次批量处理
                  </span>
                </label>
                <div className="confirmation-actions">
                  <button disabled={p.busy} onClick={() => p.setStep(1)}>
                    <Icon name="arrow_back" />
                    取消并返回清单
                  </button>
                  <button
                    className="primary"
                    disabled={p.busy || !p.confirmed || !plan.planId}
                    onClick={p.process}
                  >
                    <Icon name="bolt" />
                    开始批量处理 ({plan.eligibleCount} 张)
                  </button>
                </div>
              </section>
              <p className="local-notice">
                <Icon name="lock" />
                全部操作均在本地完成，无外部网络传输
              </p>
            </>
          )}
          {job && step === 3 && counts && (
            <>
              <ProgressRail step={3} />
              <section
                className={
                  "completion-hero " +
                  (job.state === "failed" ? "has-error" : "")
                }
              >
                <div className="completion-symbol">
                  {active ? (
                    <span className="spinner" />
                  ) : (
                    <Icon
                      name={
                        job.state === "failed"
                          ? "report_problem"
                          : job.state === "cancelled"
                            ? "cancel"
                            : "check_circle"
                      }
                    />
                  )}
                </div>
                <h1>
                  {active
                    ? "正在批量处理图片…"
                    : job.state === "cancelled"
                      ? "批量处理已取消"
                      : job.state === "failed"
                        ? "处理已结束，请检查异常"
                        : "批量处理已完成！"}
                </h1>
                <p>
                  {active
                    ? "正在逐张调整并联合复检，仅达标图片会写回原文件。"
                    : "达标图片已通过联合复检并写回，未达标和跳过的项目保留原文件。"}
                </p>
                <div className="completion-meta mono">
                  <span title={job.source.displayPath}>
                    <Icon name="archive" />
                    目标: {job.source.displayName}
                  </span>
                  <i />
                  <span>
                    {active
                      ? (phaseName[job.phase] ?? "处理中")
                      : job.sourceCommit === "committed"
                        ? "ZIP 已验证并写回"
                        : "本地处理"}
                  </span>
                  <i />
                  <span className="success-text">
                    {settled} / {counts.scope} 项
                  </span>
                </div>
                {active && (
                  <progress
                    aria-label="图片处理进度"
                    value={settled}
                    max={Math.max(1, counts.scope)}
                  />
                )}
              </section>
              <div className="metrics completion-metrics">
                <Metric
                  label="成功达标覆盖"
                  value={counts.succeeded}
                  total={counts.scope}
                  tone="success"
                  icon="verified"
                />
                <Metric
                  label="受规则限制无法达标"
                  value={counts.unachievable}
                  total={counts.scope}
                  tone="accent"
                  icon="warning"
                />
                <Metric
                  label="已跳过保持原样"
                  value={counts.skipped}
                  total={counts.scope}
                  icon="lock_reset"
                />
                <Metric
                  label="异常 / 无法处理"
                  value={counts.failed + counts.partial + job.scan.unreadable}
                  total={Math.max(counts.scope, job.scan.inspected)}
                  tone="error"
                  icon="rule_folder"
                />
              </div>
              <ResultTable
                page={p.page}
                query={p.query}
                onQuery={p.setQuery}
                processing
                loading={p.loading}
                job={job}
              />
              <div className="completion-actions">
                <span className="muted">
                  {counts.cancelled > 0
                    ? "另有 " + counts.cancelled + " 张已取消。"
                    : ""}
                  {counts.partial > 0
                    ? "有 " + counts.partial + " 张新旧文件并存，请查看明细。"
                    : "本次检测与处理记录仅保留至开始新任务。"}
                </span>
                {job.canCancel ? (
                  <button onClick={p.cancel}>
                    <Icon name="cancel" />
                    取消后续处理
                  </button>
                ) : (
                  <button
                    className="primary"
                    disabled={p.busy || !job.canRelease}
                    onClick={p.reset}
                  >
                    <Icon name="restart_alt" />
                    完成并开始新任务
                  </button>
                )}
              </div>
            </>
          )}
          {p.issues.length > 0 && step !== 0 && (
            <details className="source-issues">
              <summary>来源提示 · {job?.scan.sourceIssues} 项</summary>
              {p.issues.map((issue) => (
                <p key={issue.issueId}>
                  <strong>{issue.displayPath}</strong>
                  <br />
                  {issue.problem.message}
                </p>
              ))}
              {(job?.scan.sourceIssues ?? 0) > p.issues.length && (
                <p>仅展示前 {p.issues.length} 项。</p>
              )}
            </details>
          )}
        </div>
      </main>
      <footer className="statusbar mono">
        <span>
          <i />
          本地处理 · JPG / JPEG、PNG、BMP
        </span>
        <span>单机离线工作环境　ImageTransformer Desktop</span>
      </footer>
    </div>
  );
}
