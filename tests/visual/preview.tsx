// Visual fixtures only: production uses App and real Tauri state.
import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { Workspace, type WorkspaceProps } from "../../src/features/Workspace";
import { draftOf } from "../../src/lib/ui";
import type {
  ImageRecord,
  JobSnapshot,
  ProcessingPlan,
  RuleSet,
} from "../../src/lib/contracts";
import "../../src/styles.css";
const params = new URLSearchParams(location.search);
const rule: RuleSet = {
  minBytes: 20480,
  maxBytes: 204800,
  geometry: { mode: "exact", width: 295, height: 413 },
  allowedFormats: ["jpeg"],
};
const source = {
  sourceId: "visual",
  kind: "zip" as const,
  displayName: "2026届考生照片.zip",
  displayPath: "D:\\报名材料\\2026届考生照片.zip",
};
const baseJob: JobSnapshot = {
  jobId: "visual",
  source,
  ruleSnapshot: rule,
  processingPolicyVersion: "v1",
  state: "ready",
  phase: "idle",
  revision: 1,
  resultsRevision: 1,
  issuesRevision: 0,
  lastEventSeq: 1,
  scanComplete: true,
  scanCoverage: "complete",
  scan: {
    discovered: 128,
    inspected: 128,
    passed: 92,
    noncompliant: 32,
    unreadable: 4,
    ignoredEntries: 0,
    sourceIssues: 0,
  },
  processing: null,
  currentPlanId: null,
  cancelRequested: false,
  canCancel: false,
  canPrepare: true,
  canRelease: true,
  sourceCommit: "not_started",
  terminalError: null,
  createdAt: "",
  updatedAt: "",
  finishedAt: null,
};
const plan: ProcessingPlan = {
  planId: "visual-plan",
  jobId: "visual",
  basedOnResultsRevision: 1,
  processingPolicyVersion: "v1",
  createdAt: "",
  scopeCount: 32,
  eligibleCount: 30,
  skippedCount: 2,
  skipReasons: [{ code: "BELOW_MIN_NOT_FIXABLE", count: 2 }],
  conversionCount: 12,
  geometryChangeCount: 30,
  whiteCompositeCount: 8,
  defaultTargetFormat: "jpeg",
  outputFormatCounts: [{ format: "jpeg", count: 30 }],
  warnings: [],
  blockingProblems: [],
};
const records: ImageRecord[] = [
  [
    "student_001.jpg",
    600,
    800,
    153600,
    "jpeg",
    "noncompliant",
    "DIMENSION_MISMATCH",
    "宽高与目标规格不一致",
  ],
  [
    "portrait_2026.png",
    1200,
    1200,
    1572864,
    "png",
    "noncompliant",
    "SIZE_ABOVE_MAX",
    "文件体积超过上限",
  ],
  [
    "exam_pic.bmp",
    413,
    579,
    524288,
    "bmp",
    "noncompliant",
    "FORMAT_NOT_ALLOWED",
    "实际格式不在允许列表",
  ],
  ["student_004.jpg", 295, 413, 51200, "jpeg", "passed", "", ""],
  [
    "corrupted_image.jpg",
    null,
    null,
    12288,
    "jpeg",
    "unreadable",
    "DECODE_FAILED",
    "文件无法处理：图片数据损坏",
  ],
].map((row, i) => {
  const [name, width, height, bytes, format, status, code, message] = row;
  const item: ImageRecord = {
    itemId: String(i),
    ordinal: i,
    location: {
      kind: "zip_entry",
      archivePath: source.displayName,
      entryPath: "报考资料/" + name,
      entryIndex: i,
    },
    original: {
      bytes: bytes as number,
      width: width as number | null,
      height: height as number | null,
      rawWidth: width as number | null,
      rawHeight: height as number | null,
      actualFormat: format as "jpeg",
      extension: String(name).split(".").pop()!,
      orientation: 1,
      hasAlpha: format === "png",
    },
    inspection: {
      status: status as "passed",
      failures: code
        ? [{ code: String(code), message: String(message), details: {} }]
        : [],
      warnings: [],
    },
    processing: {
      status: "not_started",
      stage: null,
      targetFormat: null,
      output: null,
      originalDisposition: "unchanged",
      problem: null,
    },
  };
  return item;
});
function Preview() {
  const [step, setStep] = useState(Number(params.get("step") ?? 0)),
    [theme, setTheme] = useState<"light" | "dark">(
      params.get("theme") === "dark" ? "dark" : "light",
    ),
    [draft, setDraft] = useState(draftOf(rule)),
    [confirmed, setConfirmed] = useState(true),
    [query, setQuery] = useState({
      offset: 0,
      limit: 5,
      inspection: "all" as const,
      processing: "all" as const,
      search: "",
      expectedRevision: null,
    }),
    [name, setName] = useState("");
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  const job = {
    ...baseJob,
    ...(step === 3
      ? {
          state: "completed" as const,
          sourceCommit: "committed",
          processing: {
            scope: 32,
            queued: 0,
            running: 0,
            awaitingCommit: 0,
            succeeded: 28,
            unachievable: 2,
            failed: 0,
            skipped: 2,
            cancelled: 0,
            partial: 0,
          },
        }
      : {}),
  };
  const items = records.map((r, i) =>
    step === 3
      ? {
          ...r,
          processing: {
            ...r.processing,
            status:
              i === 0
                ? ("succeeded" as const)
                : i === 1
                  ? ("unachievable" as const)
                  : ("skipped" as const),
            output:
              i === 0
                ? {
                    location: r.location,
                    info: {
                      ...r.original,
                      bytes: 61440,
                      width: 295,
                      height: 413,
                    },
                  }
                : null,
            problem:
              i === 1
                ? {
                    code: "UNACHIEVABLE",
                    message: "压缩至质量 50 后仍超过体积上限",
                    details: {},
                  }
                : i === 2
                  ? {
                      code: "BELOW_MIN_NOT_FIXABLE",
                      message: "低于文件大小下限，保留原文件",
                      details: {},
                    }
                  : null,
          },
        }
      : r,
  );
  const noop = () => {};
  return (
    <Workspace
      {...{
        step,
        theme,
        draft,
        confirmed,
        query,
        name,
        source,
        job,
        plan,
        setStep,
        setTheme,
        setDraft,
        setConfirmed,
        setName,
      }}
      setQuery={setQuery as WorkspaceProps["setQuery"]}
      page={{
        jobId: "visual",
        revision: 1,
        offset: 0,
        limit: 5,
        total: 128,
        items,
      }}
      store={{ schemaVersion: 1, storeRevision: 0, rules: [] }}
      selected=""
      issues={[]}
      busy={false}
      loading={false}
      error=""
      notice=""
      dragging={false}
      native={true}
      clearError={noop}
      choose={noop}
      selectRule={noop}
      saveRule={noop}
      deleteRule={noop}
      scan={() => setStep(1)}
      prepare={() => setStep(2)}
      process={() => setStep(3)}
      cancel={noop}
      reset={() => setStep(0)}
      resetRule={noop}
      windowAction={(action) => {
        document.documentElement.dataset.windowAction = action;
      }}
    />
  );
}
createRoot(document.getElementById("root")!).render(<Preview />);
