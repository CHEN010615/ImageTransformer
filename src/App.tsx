import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { api, desktop } from "./lib/api";
import type {
  JobEvent,
  JobSnapshot,
  ProcessingPlan,
  ResultPage,
  ResultQuery,
  RuleStore,
  SourceIssue,
  SourceKind,
  SourceRef,
} from "./lib/contracts";
import { draftOf, errorMessage, initialRule, newer, ruleOf } from "./lib/ui";
import { Workspace } from "./features/Workspace";
const baseQuery: ResultQuery = {
  offset: 0,
  limit: 200,
  inspection: "all",
  processing: "all",
  search: "",
  expectedRevision: null,
};
export default function App() {
  const [step, setStep] = useState(0),
    [source, setSource] = useState<SourceRef | null>(null),
    [draft, setDraft] = useState(() => draftOf(initialRule));
  const [store, setStore] = useState<RuleStore | null>(null),
    [selected, setSelected] = useState(""),
    [name, setName] = useState("");
  const [job, setJob] = useState<JobSnapshot | null>(null),
    [plan, setPlan] = useState<ProcessingPlan | null>(null),
    [confirmed, setConfirmed] = useState(false);
  const [page, setPage] = useState<ResultPage | null>(null),
    [query, setQuery] = useState<ResultQuery>(baseQuery),
    [issues, setIssues] = useState<SourceIssue[]>([]);
  const [recovering, setRecovering] = useState(false);
  const [busy, setBusy] = useState(false),
    [loading, setLoading] = useState(false),
    [error, setError] = useState(""),
    [notice, setNotice] = useState(""),
    [dragging, setDragging] = useState(false);
  const [theme, setTheme] = useState<"light" | "dark">(() =>
    matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light",
  );
  const retired = useRef(new Set<string>());
  const current = useRef<JobSnapshot | null>(null),
    mounted = useRef(true),
    guard = useRef(false),
    pageTicket = useRef(0),
    stepRef = useRef(step),
    busyRef = useRef(busy);
  stepRef.current = step;
  busyRef.current = busy;
  const accept = useCallback((next: JobSnapshot) => {
    if (!mounted.current || retired.current.has(next.jobId)) return;
    const old = current.current;
    if (!newer(old, next)) return;
    current.current = next;
    setJob(next);
    if (next.terminalError) setError(next.terminalError.message);
  }, []);
  const onEvent = useCallback(
    (event: JobEvent) => {
      accept(event.snapshot);
    },
    [accept],
  );
  const run = useCallback(async (action: () => Promise<void>) => {
    if (guard.current) return;
    guard.current = true;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await action();
    } catch (e) {
      if (mounted.current) setError(errorMessage(e));
    } finally {
      guard.current = false;
      if (mounted.current) setBusy(false);
    }
  }, []);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  useEffect(() => {
    mounted.current = true;
    if (desktop) {
      void Promise.allSettled([api.listRules(), api.current()]).then(
        ([rules, result]) => {
          if (!mounted.current) return;
          if (rules.status === "fulfilled") setStore(rules.value);
          else setError(errorMessage(rules.reason));
          if (result.status === "fulfilled" && result.value.job) {
            accept(result.value.job);
            setRecovering(!result.value.job.canRelease);
            setSource(result.value.job.source);
            setDraft(draftOf(result.value.job.ruleSnapshot));
            setStep(result.value.job.processing ? 3 : 1);
          } else if (result.status === "rejected")
            setError(errorMessage(result.reason));
        },
      );
    }
    return () => {
      mounted.current = false;
    };
  }, [accept]);
  useEffect(() => {
    if (!desktop) return;
    let dispose: (() => void) | undefined;
    let stopped = false;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "over") setDragging(true);
        else setDragging(false);
        if (
          event.payload.type === "drop" &&
          stepRef.current === 0 &&
          !current.current &&
          !busyRef.current
        ) {
          void run(async () => {
            const result = await api.drop(
              event.payload.type === "drop" ? event.payload.paths : [],
            );
            setSource(result.source);
          });
        }
      })
      .then((f) => {
        if (stopped) f();
        else dispose = f;
      })
      .catch((e) => setError(errorMessage(e)));
    return () => {
      stopped = true;
      dispose?.();
    };
  }, [run]);
  useEffect(() => {
    if (!job || step === 0) return;
    const id = job.jobId,
      ticket = ++pageTicket.current;
    const timer = setTimeout(() => {
      setLoading(true);
      void api
        .page(id, query)
        .then((result) => {
          if (
            mounted.current &&
            ticket === pageTicket.current &&
            current.current?.jobId === id
          )
            setPage(result);
        })
        .catch((e) => {
          if (ticket === pageTicket.current) setError(errorMessage(e));
        })
        .finally(() => {
          if (mounted.current && ticket === pageTicket.current)
            setLoading(false);
        });
    }, 40);
    return () => clearTimeout(timer);
  }, [job?.jobId, job?.resultsRevision, query, step]);
  useEffect(() => {
    if (!job || !job.scan.sourceIssues) {
      setIssues([]);
      return;
    }
    const id = job.jobId;
    void api
      .issues(id)
      .then((result) => {
        if (mounted.current && current.current?.jobId === id)
          setIssues(result.items);
      })
      .catch((e) => setError(errorMessage(e)));
  }, [job?.jobId, job?.issuesRevision, job?.scan.sourceIssues]);
  useEffect(() => {
    if (!recovering || !job) return;
    if (job.canRelease) {
      setRecovering(false);
      return;
    }
    const timer = setTimeout(() => {
      void api
        .snapshot(job.jobId)
        .then(accept)
        .catch((e) => {
          setError(errorMessage(e));
          setRecovering(false);
        });
    }, 500);
    return () => clearTimeout(timer);
  }, [recovering, job, accept]);
  const choose = (kind: SourceKind | null) =>
    void run(async () => {
      const result = await api.choose(kind);
      if (result.source) setSource(result.source);
    });
  const selectRule = (id: string) => {
    setSelected(id);
    const saved = store?.rules.find((r) => r.id === id);
    if (saved) {
      setDraft(draftOf(saved.rule));
      setName(saved.name);
    }
  };
  const saveRule = (update: boolean) =>
    void run(async () => {
      if (!store) return;
      const rule = ruleOf(draft),
        old = store.rules.find((r) => r.id === selected);
      const result = await api.saveRule(
        update && old
          ? {
              mode: "update",
              ruleId: old.id,
              expectedRevision: old.revision,
              expectedStoreRevision: store.storeRevision,
              name,
              rule,
            }
          : {
              mode: "create",
              expectedStoreRevision: store.storeRevision,
              name,
              rule,
            },
      );
      setStore(await api.listRules());
      setSelected(result.savedRule.id);
      setName(result.savedRule.name);
      setNotice("检测规则已保存。");
    });
  const deleteRule = () =>
    void run(async () => {
      const saved = store?.rules.find((r) => r.id === selected);
      if (!store || !saved) return;
      await api.deleteRule(saved.id, saved.revision, store.storeRevision);
      setStore(await api.listRules());
      setSelected("");
      setName("");
      setNotice("规则已删除。");
    });
  const scan = () =>
    void run(async () => {
      if (!source) return;
      const rule = ruleOf(draft);
      setPage(null);
      setPlan(null);
      setQuery(baseQuery);
      setStep(1);
      try {
        const result = await api.scan(source.sourceId, rule, onEvent);
        accept(await api.snapshot(result.jobId));
      } catch (e) {
        if (!current.current) setStep(0);
        throw e;
      }
    });
  const prepare = () =>
    void run(async () => {
      if (!job) return;
      const result = await api.prepare(job.jobId);
      setPlan(result);
      setConfirmed(false);
      accept(await api.snapshot(job.jobId));
      setStep(2);
    });
  const process = () =>
    void run(async () => {
      if (!job || !plan?.planId || !confirmed) return;
      await api.process(job.jobId, plan.planId, onEvent);
      accept(await api.snapshot(job.jobId));
      setStep(3);
      setQuery(baseQuery);
    });
  const cancel = () => {
    if (!job) return;
    void api
      .cancel(job.jobId)
      .then(() => api.snapshot(job.jobId))
      .then(accept)
      .catch((e) => setError(errorMessage(e)));
  };
  const reset = () =>
    void run(async () => {
      if (job) {
        await api.release(job.jobId);
        retired.current.add(job.jobId);
      }
      setSource(null);
      ++pageTicket.current;
      current.current = null;
      setJob(null);
      setPlan(null);
      setPage(null);
      setIssues([]);
      setConfirmed(false);
      setQuery(baseQuery);
      setStep(0);
      setLoading(false);
    });
  const windowAction = (action: "close" | "minimize" | "maximize") => {
    if (!desktop) return;
    const window = getCurrentWindow();
    void (
      action === "close"
        ? window.close()
        : action === "minimize"
          ? window.minimize()
          : window.toggleMaximize()
    ).catch((e) => setError(errorMessage(e)));
  };
  return (
    <Workspace
      {...{
        step,
        source,
        draft,
        store,
        selected,
        name,
        job,
        plan,
        confirmed,
        page,
        query,
        issues,
        busy,
        loading,
        error,
        notice,
        dragging,
        theme,
      }}
      native={desktop}
      {...{
        setStep,
        setDraft,
        setName,
        setConfirmed,
        setQuery,
        setTheme,
        choose,
        selectRule,
        saveRule,
        deleteRule,
        scan,
        prepare,
        process,
        cancel,
        reset,
        windowAction,
      }}
      clearError={() => setError("")}
      resetRule={() => {
        setDraft(draftOf(initialRule));
        setSelected("");
        setName("");
      }}
    />
  );
}
