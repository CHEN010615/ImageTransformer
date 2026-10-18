import { useRef, useState } from "react";
import type { DraftRule } from "../lib/ui";
import type { ImageFormat, RuleStore } from "../lib/contracts";
import { Icon } from "./Icon";

interface Props {
  draft: DraftRule;
  onChange: (v: DraftRule) => void;
  disabled: boolean;
  store: RuleStore | null;
  selected: string;
  onSelect: (id: string) => void;
  name: string;
  onName: (s: string) => void;
  onSave: (update: boolean) => void;
  onDelete: () => void;
  error?: string;
  notice?: string;
}
export function RuleEditor(p: Props) {
  const d = p.draft;
  const dialog = useRef<HTMLDialogElement>(null);
  const [custom, setCustom] = useState(false);
  const change = (v: Partial<DraftRule>) => p.onChange({ ...d, ...v });
  const preset =
    d.mode === "exact"
      ? d.width === "295" && d.height === "413"
        ? "inch"
        : d.width === "413" && d.height === "579"
          ? "two"
          : d.width === "800" && d.height === "800"
            ? "square"
            : "custom"
      : Number(d.width) === Number(d.height)
        ? "square"
        : d.width === "35" && d.height === "49"
          ? "two"
          : Number(d.width) * 7 === Number(d.height) * 5
            ? "inch"
            : "custom";
  const pick = (key: string) => {
    setCustom(key === "custom");
    if (key === "custom") return;
    const dimensions =
      d.mode === "exact"
        ? key === "inch"
          ? ["295", "413"]
          : key === "two"
            ? ["413", "579"]
            : ["800", "800"]
        : key === "inch"
          ? ["25", "35"]
          : key === "two"
            ? ["35", "49"]
            : ["1", "1"];
    change({ width: dimensions[0], height: dimensions[1] });
  };
  const mode = (value: DraftRule["mode"]) => {
    const dimensions =
      value === "exact"
        ? preset === "inch"
          ? ["295", "413"]
          : preset === "two"
            ? ["413", "579"]
            : preset === "square"
              ? ["800", "800"]
              : null
        : preset === "inch"
          ? ["25", "35"]
          : preset === "two"
            ? ["35", "49"]
            : preset === "square"
              ? ["1", "1"]
              : null;
    change({
      mode: value,
      ...(dimensions ? { width: dimensions[0], height: dimensions[1] } : {}),
    });
  };
  return (
    <fieldset className="specification-panel" disabled={p.disabled}>
      <div className="spec-heading">
        <span>常用规格预设</span>
        <span className="muted">
          {d.mode === "ratio" ? "宽高比例检测" : "精确像素检测"}
        </span>
      </div>
      <div className="preset-grid">
        {[
          ["inch", "一寸照", d.mode === "exact" ? "295 × 413 px" : "25 : 35"],
          ["two", "二寸照", d.mode === "exact" ? "413 × 579 px" : "35 : 49"],
          [
            "square",
            "正方形 1:1",
            d.mode === "exact" ? "800 × 800 px" : "1 : 1",
          ],
          ["custom", "自定义尺寸", "输入任意宽高"],
        ].map(([key, title, detail]) => (
          <button
            type="button"
            className={
              "preset " +
              ((custom ? "custom" : preset) === key ? "selected" : "")
            }
            key={key}
            aria-pressed={(custom ? "custom" : preset) === key}
            onClick={() => pick(key)}
          >
            <strong>{title}</strong>
            <span className="mono">{detail}</span>
            {(custom ? "custom" : preset) === key && (
              <i className="selection-dot" />
            )}
          </button>
        ))}
      </div>
      {(custom || preset === "custom") && (
        <div className="custom-dimensions">
          <label>
            {d.mode === "ratio" ? "宽比例" : "宽度 / px"}
            <input
              aria-label="自定义宽度"
              inputMode="numeric"
              value={d.width}
              onChange={(e) => change({ width: e.target.value })}
            />
          </label>
          <span>×</span>
          <label>
            {d.mode === "ratio" ? "高比例" : "高度 / px"}
            <input
              aria-label="自定义高度"
              inputMode="numeric"
              value={d.height}
              onChange={(e) => change({ height: e.target.value })}
            />
          </label>
          <small>
            {d.mode === "ratio"
              ? "只缩小，宽≥295、高≥413；无法满足则跳过。"
              : "精确匹配像素，可放大。"}
          </small>
        </div>
      )}
      <div className="spec-controls">
        <div>
          <div className="spec-heading">
            <label htmlFor="min-size">文件目标体积</label>
            <span className="muted">留空表示不限</span>
          </div>
          <div className="size-range">
            <label>
              <span>最小</span>
              <input
                id="min-size"
                inputMode="decimal"
                placeholder="不限"
                value={d.min}
                onChange={(e) => change({ min: e.target.value })}
              />
              <span>KiB</span>
            </label>
            <span>~</span>
            <label>
              <span>最大</span>
              <input
                aria-label="文件大小上限"
                inputMode="decimal"
                placeholder="不限"
                value={d.max}
                onChange={(e) => change({ max: e.target.value })}
              />
              <span>KiB</span>
            </label>
          </div>
        </div>
        <div>
          <div className="spec-heading">
            <span>允许格式 / 首选转换格式</span>
            <span className="muted">可多选</span>
          </div>
          <div className="format-toggle">
            {(["jpeg", "png", "bmp"] as ImageFormat[]).map((f) => (
              <button
                key={f}
                type="button"
                aria-pressed={d.formats.includes(f)}
                className={d.formats.includes(f) ? "selected" : ""}
                onClick={() =>
                  change({
                    formats: d.formats.includes(f)
                      ? d.formats.filter((x) => x !== f)
                      : [...d.formats, f],
                  })
                }
              >
                {f === "jpeg" ? "JPG" : f.toUpperCase()}
                {d.formats[0] === f ? (
                  <span className="format-first">首选</span>
                ) : (
                  d.formats.includes(f) && <Icon name="check" />
                )}
              </button>
            ))}
          </div>
        </div>
      </div>
      <div className="rule-options">
        <label>
          <input
            type="radio"
            name="geometry-mode"
            checked={d.mode === "ratio"}
            onChange={() => mode("ratio")}
          />
          按宽高比例检测
        </label>
        <label>
          <input
            type="radio"
            name="geometry-mode"
            checked={d.mode === "exact"}
            onChange={() => mode("exact")}
          />
          按精确像素检测
        </label>
        <span className="muted">需转换时使用首选格式</span>
        <button
          className="text-button rule-library"
          type="button"
          onClick={() => dialog.current?.showModal()}
        >
          <Icon name="save" />
          保存 / 管理规则
        </button>
      </div>
      <dialog
        ref={dialog}
        className="rule-dialog"
        onClick={(e) => {
          if (e.target === e.currentTarget) e.currentTarget.close();
        }}
      >
        <div className="dialog-title">
          <div>
            <h2>检测规则库</h2>
            <p className="muted">仅保存规则，不保存图片与任务历史。</p>
          </div>
          <button
            type="button"
            aria-label="关闭规则库"
            onClick={() => dialog.current?.close()}
          >
            <Icon name="close" />
          </button>
        </div>
        {p.error && (
          <p className="banner error-banner" role="alert">
            {p.error}
          </p>
        )}
        {p.notice && (
          <p className="banner success-banner" role="status">
            {p.notice}
          </p>
        )}
        <label>
          选择规则
          <select
            value={p.selected}
            onChange={(e) => {
              setCustom(false);
              p.onSelect(e.target.value);
            }}
          >
            <option value="">当前自定义规则</option>
            {p.store?.rules.map((r) => (
              <option key={r.id} value={r.id}>
                {r.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          规则名称
          <input
            maxLength={64}
            value={p.name}
            placeholder="例如：报名照片"
            onChange={(e) => p.onName(e.target.value)}
          />
        </label>
        <div className="dialog-actions">
          <button
            type="button"
            className="text-danger"
            onClick={p.onDelete}
            disabled={!p.selected || !p.store}
          >
            删除
          </button>
          <span />
          <button
            type="button"
            onClick={() => p.onSave(true)}
            disabled={!p.selected || !p.store}
          >
            更新规则
          </button>
          <button
            type="button"
            className="primary"
            onClick={() => p.onSave(false)}
            disabled={!p.store}
          >
            另存新规则
          </button>
        </div>
      </dialog>
    </fieldset>
  );
}
