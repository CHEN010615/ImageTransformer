import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import type {
  ApiError,
  IssuePage,
  JobEvent,
  JobSnapshot,
  ProcessingPlan,
  ResultPage,
  ResultQuery,
  RuleSet,
  RuleStore,
  SavedRule,
  SaveRequest,
  SourceKind,
  SourceRef,
} from "./contracts";
export const desktop = isTauri();
async function call<T>(command: string, request: object = {}): Promise<T> {
  try {
    return await invoke<T>(command, { request });
  } catch (e) {
    if (typeof e === "object" && e !== null && "message" in e) throw e;
    throw {
      code: "IPC_UNAVAILABLE",
      message: typeof e === "string" ? e : "无法连接桌面处理引擎",
      recovery: "retry",
      fieldErrors: [],
    } satisfies ApiError;
  }
}
function channel(onEvent: (event: JobEvent) => void) {
  const c = new Channel<JobEvent>();
  c.onmessage = onEvent;
  return c;
}
export const api = {
  choose: (kind: SourceKind | null) =>
    call<{ source: SourceRef | null }>("choose_source", { kind }),
  drop: (paths: string[]) =>
    call<{ source: SourceRef }>("register_dropped_sources", { paths }),
  listRules: () => call<RuleStore>("list_rules"),
  saveRule: (request: SaveRequest) =>
    call<{ storeRevision: number; savedRule: SavedRule }>("save_rule", request),
  deleteRule: (
    ruleId: string,
    expectedRevision: number,
    expectedStoreRevision: number,
  ) =>
    call<{ storeRevision: number; deletedId: string }>("delete_rule", {
      ruleId,
      expectedRevision,
      expectedStoreRevision,
    }),
  current: () => call<{ job: JobSnapshot | null }>("get_current_job"),
  snapshot: (jobId: string) => call<JobSnapshot>("get_job_snapshot", { jobId }),
  scan: (sourceId: string, rule: RuleSet, onEvent: (e: JobEvent) => void) =>
    invoke<{ jobId: string }>("start_scan", {
      request: { sourceId, rule },
      onEvent: channel(onEvent),
    }),
  page: (jobId: string, query: ResultQuery) =>
    call<ResultPage>("get_result_page", { jobId, query }),
  issues: (jobId: string, offset = 0) =>
    call<IssuePage>("get_source_issue_page", {
      jobId,
      offset,
      limit: 100,
      expectedRevision: null,
    }),
  prepare: (jobId: string) =>
    call<ProcessingPlan>("prepare_processing", { jobId }),
  process: (jobId: string, planId: string, onEvent: (e: JobEvent) => void) =>
    invoke<{ jobId: string; acceptedPlanId: string }>("start_processing", {
      request: { jobId, planId },
      onEvent: channel(onEvent),
    }),
  cancel: (jobId: string) =>
    call<{ jobId: string; disposition: string }>("cancel_job", { jobId }),
  release: (jobId: string) =>
    call<{ released: true }>("release_job", { jobId }),
};
