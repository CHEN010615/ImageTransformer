import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { ImageRecord, JobSnapshot } from "../lib/contracts";
import { initialRule, draftOf } from "../lib/ui";
import { RuleEditor } from "./RuleEditor";
import { ResultTable } from "./ResultTable";
describe("UI 审查回归", () => {
  it("规则库模态内部可读取失败及成功反馈", () => {
    const noop = () => {};
    const html = renderToStaticMarkup(
      <RuleEditor
        draft={draftOf(initialRule)}
        onChange={noop}
        disabled={false}
        store={null}
        selected=""
        onSelect={noop}
        name=""
        onName={noop}
        onSave={noop}
        onDelete={noop}
        error="规则名称不能为空"
        notice="规则已保存"
      />,
    );
    const dialog = html.slice(
      html.indexOf("<dialog"),
      html.indexOf("</dialog>"),
    );
    expect(dialog).toContain('role="alert"');
    expect(dialog).toContain("规则名称不能为空");
    expect(dialog).toContain('role="status"');
    expect(dialog).toContain("规则已保存");
  });
  it("部分成功同时保留输出数据、失败原因和新旧路径", () => {
    const original = {
      bytes: 10000,
      actualFormat: "png" as const,
      extension: "png",
      width: 600,
      height: 600,
      rawWidth: 600,
      rawHeight: 600,
      orientation: 1,
      hasAlpha: true,
    };
    const item: ImageRecord = {
      itemId: "partial",
      ordinal: 0,
      location: {
        kind: "file",
        displayPath: "C:/sample/old.png",
        relativePath: null,
      },
      original,
      inspection: { status: "noncompliant", failures: [], warnings: [] },
      processing: {
        status: "partial",
        stage: null,
        targetFormat: "jpeg",
        output: {
          location: {
            kind: "file",
            displayPath: "C:/sample/new.jpg",
            relativePath: null,
          },
          info: {
            ...original,
            actualFormat: "jpeg",
            extension: "jpg",
            bytes: 8000,
          },
        },
        originalDisposition: "retained",
        problem: {
          code: "ORIGINAL_REMOVE_FAILED",
          message: "新文件已生成，但原文件未移除；请检查两份文件",
          details: {},
        },
      },
    };
    const job = {
      scan: { noncompliant: 1, inspected: 1, passed: 0, unreadable: 0 },
      ruleSnapshot: initialRule,
    } as JobSnapshot;
    const html = renderToStaticMarkup(
      <ResultTable
        page={{
          jobId: "job",
          revision: 1,
          offset: 0,
          limit: 200,
          total: 1,
          items: [item],
        }}
        query={{
          offset: 0,
          limit: 200,
          inspection: "all",
          processing: "all",
          search: "",
          expectedRevision: null,
        }}
        onQuery={() => {}}
        processing
        loading={false}
        job={job}
      />,
    );
    expect(html).toContain("7.81 KiB");
    expect(html).toContain("新文件已生成，但原文件未移除");
    expect(html).toContain("C:/sample/old.png");
    expect(html).toContain("C:/sample/new.jpg");
  });
});
