import { Icon } from "./Icon";
const labels = ["导入与规则", "检查结果", "确认与处理", "完成"];
export function ProgressRail({ step }: { step: number }) {
  return (
    <ol className={"progress-rail rail-" + step} aria-label="当前步骤">
      {labels.map((label, i) => (
        <li
          key={label}
          className={i < step ? "done" : i === step ? "current" : ""}
          aria-current={i === step ? "step" : undefined}
        >
          <span className="rail-node">
            {i < step ? (
              <Icon name="check" />
            ) : i === 3 && step === 3 ? (
              <Icon name="task_alt" />
            ) : (
              i + 1
            )}
          </span>
          <span>
            {i + 1}. {step === 2 && i === 2 ? "处理确认" : label}
          </span>
        </li>
      ))}
    </ol>
  );
}
export function Metric({
  label,
  value,
  total,
  tone = "",
  icon,
  percent = false,
}: {
  label: string;
  value: number;
  total: number;
  tone?: string;
  icon?: string;
  percent?: boolean;
}) {
  const ratio = total > 0 ? Math.min(100, (value / total) * 100) : 0;
  return (
    <section className={"metric " + tone}>
      <div className="metric-label">
        <span>{label}</span>
        {icon && <Icon name={icon} />}
      </div>
      <div className="metric-value">
        <strong>{value}</strong>
        {percent ? (
          <span className="metric-percentage">{ratio.toFixed(1)}%</span>
        ) : (
          <small>张图片</small>
        )}
      </div>
      <div className="metric-track">
        <span style={{ width: ratio + "%" }} />
      </div>
    </section>
  );
}
