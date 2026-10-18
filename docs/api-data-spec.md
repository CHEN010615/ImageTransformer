# ImageTransformer 接口与数据规格

版本：V1.0 评审稿  
日期：2026年10月18日  
依据：[技术架构](Z:/project/ImageTransformer/docs/architecture.md)、[PRD](Z:/project/ImageTransformer/docs/PRD.md)  
范围：Tauri 命令、进度消息、业务数据、规则文件、状态及异常契约。V1 已按此契约实现，最终支持边界和验证结果见 docs/development-log.md。

开发前定稿：JPEG 最低质量 50、每张图片最多 5 次候选编码；特殊文件不处理。比例模式只缩小、不放大，固定宽≥295、高≥413，不允许横竖交换；不可能满足时跳过。固定尺寸模式不受该下限约束。最新决定见[需求文档第 12 节](Z:/project/ImageTransformer/docs/requirements.md)。

## 1 约定与边界

前端使用 React + TypeScript，Rust 是规则、任务、结果和文件写入状态的唯一权威。组件通过 `src/lib/api.ts` 调用命令；Rust 的 `commands.rs` 校验参数，再调用业务模块。无需 HTTP、REST 路由或本地端口。

下文将架构中的概念落实为建议的 V1 契约。此前未确定的产品细节集中在第 11 节，标明本次建议，不将建议视为用户已经确认。实现时使用同一份契约，不能让前后端各自决定比例误差、格式顺序或成功含义。

### 1.1 通用序列化

| 项目 | 规格 |
| --- | --- |
| 命令名称 | snake_case，例如 `start_scan` |
| JSON 字段 | camelCase；Rust 使用 serde 重命名 |
| 枚举 | 小写 snake_case；图片格式仅 `jpeg`、`png`、`bmp` |
| ID | 后端生成的不透明字符串；同一进程内唯一，不从路径计算，不允许前端自行构造 |
| 时间 | UTC RFC 3339 字符串，毫秒精度，如 `2026-10-18T02:30:00.000Z`；耗时用单调时钟计算 |
| 数字 | JSON number；整数必须非负且不超过 9,007,199,254,740,991，宽高及比例分量另有限制 |
| 空值 | 已定义但不适用或未知的字段用 `null`；数组无内容用 `[]`；不使用 0 代替未知值 |
| 路径 | JSON 字符串，只用于展示；真实路径与文件身份由 Rust 保存，不能把展示路径回传作为写入目标 |
| 请求校验 | 拒绝未知字段、无效枚举、数值溢出及非法组合；不静默修正用户的错误输入 |
| 响应演进 | 前端可忽略新增字段；未知状态或错误码显示通用异常并拉取快照，不推断为成功 |
| IPC 版本 | 本文契约版本为 1；前后端随同一安装包发行，不在每次请求重复传版本；持久文件独立带 schemaVersion |

普通命令统一采用 `invoke<T>(command, { request })`；无参数命令传 `{ request: {} }`。需要进度的命令另外传 `onEvent`，它是 Tauri Channel 参数，不是普通 JSON 字段。Rust 返回 `Result<T, ApiError>`：成功 Promise resolve 为 T，业务错误 reject 为 ApiError；不再增加 `{ success, data }` 包装。

```ts
type ImageFormat = "jpeg" | "png" | "bmp";
type Recovery = "edit_input" | "rescan" | "retry" | "none";

interface ApiError {
  code: string;                 // 第 9 节规定的稳定错误码
  message: string;              // 可直接展示，不作为程序分支依据
  recovery: Recovery;           // 建议操作，不表示可以自动重试写入
  fieldErrors: Array<{ field: string; code: string; message: string }>;
}

interface Problem {
  code: string;                 // 第 9 节规定的对象级原因码
  message: string;
  details: Record<string, string | number | boolean | null | string[]>;
}
```

Tauri 传输失败不一定符合 ApiError 结构，`api.ts` 归一为 `IPC_UNAVAILABLE`，随后查询已有任务，不重发扫描或处理命令。窗口权限限制和后端路径校验同时生效；sourceId、jobId、planId 不是额外的安全授权令牌。

### 1.2 本版数量限制

分页默认 200 条，允许 1～500 条；过滤词最多 256 个 Unicode 标量；规则名称最多 64 个 Unicode 标量。单次只注册一个来源、持有一个任务。目录和 ZIP 已承载批量输入，第一版不新增多来源合并。

图片像素、解压总量、ZIP 条目数、临时空间及内存预算由内部 `ResourceLimits` 限制；不能仅使用 JSON 安全整数上限作为资源许可。实际阈值在样本验证后冻结，超限一律返回具体限制名、上限和实际值，不尝试无限分配。

## 2 规则数据

将架构中的 RuleSet 拆成“检测参数”与“已保存规则”。检测不要求先保存，也不把规则名称、更新时间混入图片判定。

```ts
type GeometryRule =
  | { mode: "ratio"; width: number; height: number }
  | { mode: "exact"; width: number; height: number };

interface RuleSet {
  minBytes: number | null;
  maxBytes: number | null;
  geometry: GeometryRule;
  allowedFormats: ImageFormat[];
}

interface SavedRule {
  id: string;
  name: string;
  revision: number;             // 创建时 1，每次成功修改 +1
  createdAt: string;
  updatedAt: string;
  rule: RuleSet;
}
```

### 2.1 字段规则

| 字段 | 输入和存储要求 |
| --- | --- |
| minBytes / maxBytes | 非负安全整数或 null；闭区间；二者有限时 min ≤ max；0 是有效边界，不能解释为不限 |
| geometry.mode | 必须选择一种；不存在“不检测尺寸”的隐含第三模式 |
| exact.width / height | 1～1,000,000 的整数；是协议输入边界，不保证如此大的图片可处理，执行仍受资源限制 |
| ratio.width / height | 1～1,000,000 的整数；后端用最大公约数归一，例如 6:4 存为 3:2；等价比例判定一致 |
| allowedFormats | 长度 1～3，有序且不重复；`jpg` 不是 wire enum，UI 的 JPG/JPEG 映射到 `jpeg` |
| name | 去除首尾空白后 1～64 个 Unicode 标量，不允许控制字符；保存同名行为见第 11 节 |

比例表单建议输入正整数比值。若后续允许小数，必须先以十进制精确转成最简整数比，再检查协议范围；不能直接传浮点比值。尺寸模式中的一寸、二寸仅是填充数值的快捷项，不存储可变的 presetId 作为判定依据：

| 预设 | 保存的 geometry |
| --- | --- |
| 一寸 | `{ "mode": "exact", "width": 295, "height": 413 }` |
| 二寸 | `{ "mode": "exact", "width": 413, "height": 579 }` |
| 自定义 | 用户填写的实际像素宽高 |

规则持久化只保存整数 bytes。UI 建议显式使用 KiB/MiB：1 KiB = 1,024 bytes，1 MiB = 1,048,576 bytes；小数下限换算向上取整，小数上限换算向下取整，保证不扩大用户要求的区间。换算后若下限大于上限，拒绝提交。重载时不得把展示用四舍五入值写回，未编辑字段保留原始 bytes。

### 2.2 规则快照

`start_scan` 接收完整 RuleSet，由后端校验和归一后复制到任务。处理、候选复检、最终报告全部使用该副本。保存、编辑或删除 SavedRule 不影响已有任务。

用户修改检测参数后，必须释放当前空闲任务并重新扫描；不提供“在原检测结果上换规则直接处理”的命令。输出格式由 `actualFormat ∈ allowedFormats ? actualFormat : allowedFormats[0]` 决定，前端不得在处理命令里覆盖这一选择。

## 3 来源与图片定位

```ts
type SourceKind = "file" | "directory" | "zip";

interface SourceRef {
  sourceId: string;
  kind: SourceKind;
  displayPath: string;
  displayName: string;
}

type ImageLocation =
  | { kind: "file"; displayPath: string; relativePath: string | null }
  | {
      kind: "zip_entry";
      archivePath: string;
      entryPath: string;
      entryIndex: number;       // 原包中央目录的 0 基索引，仅用于展示/关联
    };
```

后端内部用 PathBuf、已注册根目录、文件身份和 ZIP 原始条目名定位。ZIP 条目不能仅靠文件名定位，重名条目也不能静默合并。ImageLocation 是只读展示结构，调用方操作图片时仅使用 itemId。

- 一次选择或拖入一个图片、目录或 ZIP；多路径拖入返回 `MULTIPLE_SOURCES_UNSUPPORTED`，不悄悄只取第一个。
- 注册检查路径存在、类别匹配、基本可读性和支持范围。用户关闭文件选择器返回 `source: null`，不报错、不清空原选择。
- 无任务时新注册成功替代上一个来源；失败不替换。存在任务时要求先 release_job，防止旧界面仍操作另一个来源。
- 任务释放后来源注册也释放；sourceId、jobId、itemId、planId 均不能跨进程或重启复用。
- 目录递归不跟随目录链接、重解析跳转或文件链接修改外部对象；对被跳过路径记录来源异常。文件身份重复、硬链接风险须拒绝相关对象写入，不能按不同路径重复覆盖同一内容。
- 目录中的嵌套 ZIP 不自动作为第二类来源扫描；只有明确选择 ZIP 才扫描其内部。ZIP 内嵌套包作为普通文件保留。

## 4 检测结果与处理结果

### 4.1 图片属性与检测

```ts
interface ImageInfo {
  bytes: number | null;         // ZIP 为条目解压后的文件 bytes
  actualFormat: ImageFormat | null;
  extension: string | null;     // 不含点、转小写；原文件名由 location 保留
  rawWidth: number | null;
  rawHeight: number | null;
  width: number | null;         // 用于规则判定的逻辑像素宽高
  height: number | null;
  orientation: number | null;   // EXIF 1～8；正常读出且无方向标签时为 1
  hasAlpha: boolean | null;
}

interface Inspection {
  status: "passed" | "noncompliant" | "unreadable";
  failures: Problem[];          // 全部不通过项；不是仅第一条
  warnings: Problem[];          // 不影响合格判定的提示
}

type ProcessingStatus =
  | "not_started" | "not_needed" | "not_applicable"
  | "queued" | "running" | "awaiting_commit"
  | "succeeded" | "unachievable" | "failed"
  | "skipped" | "cancelled" | "partial";

interface VerifiedOutput {
  location: ImageLocation;
  info: ImageInfo;
}

interface ProcessingResult {
  status: ProcessingStatus;
  stage: "transform" | "encode" | "verify" | "commit" | null;
  targetFormat: ImageFormat | null;
  output: VerifiedOutput | null;
  originalDisposition: "untouched" | "replaced" | "removed" | "retained" | "unknown";
  problem: Problem | null;
}

interface ImageRecord {
  itemId: string;
  ordinal: number;              // 发现顺序，0 基；任务内固定
  location: ImageLocation;
  original: ImageInfo;
  inspection: Inspection;       // 保留原检测结论，不被处理后的状态覆盖
  processing: ProcessingResult;
}
```

普通支持图片必须完整解码成功才能成为 passed 或 noncompliant；二者的 bytes、actualFormat、宽高、方向及 hasAlpha 均非 null。unreadable 可以保留已可信读出的部分属性，不能据此继续自动处理。无扩展名时 extension 为 null。文件后缀警告与实际编码判定分开，详见第 11 节。

`passed` 的 failures 必须为空；`noncompliant`、`unreadable` 至少一条。读取问题可以与已知的大小问题同时保留；unreadable 始终优先阻止处理。warnings 不改变 inspection.status。

### 4.2 处理状态语义

| 状态 | 含义与约束 |
| --- | --- |
| not_needed | 原检测通过，不进入处理；output=null |
| not_applicable | 原图无法检测，不尝试修复；output=null |
| not_started | 检测不通过，但尚未确认本次批量处理 |
| queued / running | 已确认，等待或执行候选处理；不能显示已经修改原件 |
| awaiting_commit | 候选复检通过，未提交；output 仍为 null，候选路径不暴露 |
| succeeded | 结果确已提交；output 非 null；原件 disposition 为 replaced 或 removed |
| unachievable | 策略允许的尝试已结束，无法同时达标；原件 untouched |
| skipped | 小于下限、名称冲突或源内容变化等；附具体原因，原件 untouched |
| failed | 编解码、写入或包提交失败；附原因；正常失败原件 untouched，不能确认磁盘状态则 unknown |
| cancelled | 该对象未提交，因取消停止；原件 untouched |
| partial | 新格式文件已创建，但旧文件未移除；output 非 null，原件 retained，不能计入 succeeded |

terminal 状态为 succeeded、unachievable、failed、skipped、cancelled、partial。not_needed、not_applicable 属于排除项；not_started 是处理前状态。

output 只能表示已发布且已验证的结果，不表示临时候选。成功时其所有必要图片属性完整，且按任务规则复检通过。partial 中新文件也必须达标；报告新旧两个位置，提示用户自行确认，应用不自动清理其中之一。若磁盘状态无法确认，使用 failed + `COMMIT_STATE_UNKNOWN`，不伪造 output。

所有 noncompliant 图片都属于批量处理范围，包括确定会跳过的低于下限图片；前端不传 itemIds 子集。首版不新增勾选任意子集处理。

### 4.3 来源异常

不能对应某张图片的目录读取、链接跳过、ZIP 结构问题另存 SourceIssue，不伪造 ImageRecord。

```ts
interface SourceIssue {
  issueId: string;
  displayPath: string;
  severity: "warning" | "error";
  blocksProcessing: boolean;
  problem: Problem;
}
```

来源异常同样分页获取。某个子目录不可读可以继续其他路径，但界面须提示扫描不完整；ZIP 整体损坏、危险条目或无法完整保留内容，阻断整个 ZIP 的写回。

## 5 任务状态、快照与计数

```ts
type JobState =
  | "scanning" | "ready" | "preparing" | "processing"
  | "cancelling" | "completed" | "cancelled" | "failed";

interface ScanCounts {
  discovered: number;
  inspected: number;
  passed: number;
  noncompliant: number;
  unreadable: number;
  ignoredEntries: number;       // 已排除的非图片/不支持格式，不含目录项
  sourceIssues: number;
}

interface ProcessingCounts {
  scope: number;                // 确认时全部 noncompliant 数量
  queued: number;
  running: number;
  awaitingCommit: number;
  succeeded: number;
  unachievable: number;
  failed: number;
  skipped: number;
  cancelled: number;
  partial: number;
}

interface JobSnapshot {
  jobId: string;
  source: SourceRef;
  ruleSnapshot: RuleSet;
  processingPolicyVersion: string;
  state: JobState;
  phase: "scan" | "prepare" | "transform" | "verify_archive" | "commit" | "idle";
  revision: number;             // 任意可见任务状态改变后递增
  resultsRevision: number;      // 图片记录增改后递增
  issuesRevision: number;       // 来源异常增改后递增
  lastEventSeq: number;
  scanComplete: boolean;        // 完成遍历和所有已发现候选的检测
  scanCoverage: "complete" | "partial" | "unknown";
  scan: ScanCounts;
  processing: ProcessingCounts | null;  // start_processing 接受前为 null
  currentPlanId: string | null;
  cancelRequested: boolean;
  canCancel: boolean;
  canPrepare: boolean;
  canRelease: boolean;
  sourceCommit: "not_applicable" | "not_started" | "building" | "verifying"
    | "committing" | "committed" | "failed" | "cancelled";
  terminalError: ApiError | null;
  createdAt: string;
  updatedAt: string;
  finishedAt: string | null;
}
```

sourceCommit 只表示 ZIP 整包提交；普通文件/目录恒为 not_applicable，每张图按自身结果计数。ZIP 无修改候选且正常结束时维持 not_started；不可把“没有重写”显示成 committed。

### 5.1 状态转换

```mermaid
stateDiagram-v2
    [*] --> scanning: start_scan
    scanning --> ready: 完成检测
    ready --> preparing: prepare_processing
    preparing --> ready: 返回计划或可恢复错误
    ready --> processing: start_processing + 有效计划
    processing --> completed: 所有对象结算
    scanning --> cancelling: cancel_job
    preparing --> cancelling: cancel_job
    processing --> cancelling: cancel_job
    cancelling --> cancelled: 未完成工作取消，提交结果已结算
    cancelling --> completed: 全部工作已在取消生效前完成
    scanning --> failed: 整体不可继续
    processing --> failed: 整体不可继续且已结算
```

- ready 包括“结果页”和“已有计划、确认框打开”两种 UI 状态；确认框取消仅回结果页，不需要一个取消确认命令。
- prepare 开始即清空旧计划；完成后回 ready。可恢复错误回 ready 并返回 ApiError；无法继续的来源问题进入 failed。重复 prepare 成功生成新 planId，旧计划失效。
- completed 只表示批量流程结束，不表示全部图片成功。界面根据各终态数量展示“部分完成”“全部完成”等文案。finishedAt 仅在 completed/cancelled/failed 中非 null；其余状态为 null。
- 取消扫描后仍可查看已完成记录，但不能处理不完整批次；取消准备计划后不保留可执行计划。
- ready / completed / cancelled / failed 且已无后台工作时 canRelease=true。取消接受后须等 workers、提交和清理结算；不能立即释放正在使用的临时文件。
- preparing 中以及任何活动阶段拒绝第二个扫描或处理命令。completed 任务不能原地重试；重新扫描才能形成新任务，避免使用已经改变的源数据。
- canPrepare 表示 ready、scanComplete=true、noncompliant>0 且没有已知的整来源写入阻断；它不保证预检后 eligibleCount>0。canCancel 表示 scanning/preparing/processing 且尚未请求取消；进入提交区间后仍可提出取消，但只能在该次提交结束后生效。
- ready 与终态的 phase 为 idle；preparing 为 prepare，scanning 为 scan。处理时 phase 描述批次当前主要阶段，逐张图片的 stage 描述自身阶段，不要求所有并发项同时处于相同阶段。

### 5.2 计数不变量

1. `inspected = passed + noncompliant + unreadable`，`discovered ≥ inspected`。discovered 包含已发现但尚未检查完的候选；结果页仅包含已形成 Inspection 的记录。
2. 正常扫描结束时 `discovered = inspected`；取消或整体失败可不相等。未结束时不显示一个假定的总量百分比。
3. `scanCoverage=partial` 表示已知路径被遗漏或限制导致范围不完整；不支持格式作为既定范围排除，不导致 partial。unknown 用于尚不能确定覆盖范围。
4. processing 不为 null 后，`scope = scan.noncompliant`，且 scope 等于所有处理计数字段（不含 scope 自身）的和。接受处理时将计划中的跳过项直接置为 skipped、其余置为 queued，并在同一锁内建立初始计数。passed、unreadable 不进入此分母。
5. 任务进入处理终态前，queued、running、awaitingCommit 必须全部归零；未开始的项也要结算成 cancelled 或 failed。扫描阶段未创建 processing 时不需要伪造处理结果。
6. ZIP 的 awaitingCommit 在整包提交成功后一次性转 succeeded；整包失败时转 failed，取消时转 cancelled。已判定 skipped/unachievable 的图片保持自身原因；ZIP 中不能出现 partial。

## 6 处理计划与确认数据

```ts
interface ProcessingPlan {
  planId: string | null;        // 不可执行时为 null
  jobId: string;
  basedOnResultsRevision: number;
  processingPolicyVersion: string;
  createdAt: string;
  scopeCount: number;
  eligibleCount: number;
  skippedCount: number;
  skipReasons: Array<{ code: string; count: number }>;
  conversionCount: number;
  geometryChangeCount: number;
  whiteCompositeCount: number;
  defaultTargetFormat: ImageFormat;
  outputFormatCounts: Array<{ format: ImageFormat; count: number }>;
  warnings: Array<"OVERWRITE_ORIGINALS" | "ZIP_REPLACEMENT"
    | "STRETCH_DISTORTION" | "FIRST_ALLOWED_FORMAT" | "WHITE_BACKGROUND">;
  blockingProblems: Problem[];
}
```

计划由后端生成，不包含图片二进制和所有目标路径；后端保存逐项目标、跳过原因和源指纹。接口返回聚合确认信息，扫描结果中的原始不通过原因保持不变。

- `scopeCount = eligibleCount + skippedCount`；每个跳过项只选一个主原因计数，优先级：小于下限 → 源已变化 → 名称冲突 → 写入不支持。原检测仍显示全部问题。
- eligibleCount 表示“值得尝试且预检允许”，不是保证达标。conversionCount、geometryChangeCount、whiteCompositeCount 在 eligible 集合内计算，彼此可重叠。
- outputFormatCounts 只覆盖 eligible 项，数量之和等于 eligibleCount；不是最终成功分布。
- 每次均包含覆盖、拉伸、第一种目标格式三项提示；ZIP 增加整包覆盖提示；实际涉及透明合成时增加白底提示。
- 有 blockingProblems 或 eligibleCount=0 时 planId=null，确认按钮不可执行；仍返回摘要解释原因，不用通用错误掩盖“无需处理”。
- 计划没有固定分钟数的有效期；在内存内绑定任务、规则、结果修订和后端源指纹。新 prepare、任务释放、开始处理或已检测到源变化都会使原计划失效。
- prepare 会检查源身份/指纹、冲突和写入支持，但不能保证之后不变。start_processing 只接受有效计划；随后每个对象在处理前及提交前再次检查。外部变化发生在计划之后时，仍不得覆盖。
- 确认框绑定当前 planId；不能保留旧框、后台重建新计划，再让按钮提交新计划。开始处理按钮禁用直到 Rust 接受或拒绝。

## 7 Tauri 命令规格

下表的 request 是 `invoke` 的 `request` 参数内部内容；`onEvent` 是同层 Channel 参数。所有返回均为 Promise 的成功值，失败使用 ApiError。

| 命令 | request | 成功返回 | 前置条件 / 行为 |
| --- | --- | --- | --- |
| choose_source | `{ kind: SourceKind | null }` | `{ source: SourceRef \| null }` | 无任务；kind 为 null 时打开图片 / ZIP 合并选择器并自动识别来源，其余打开对应系统选择器；取消返回 null |
| register_dropped_sources | `{ paths: string[] }` | `{ source: SourceRef }` | 无任务；paths 必须恰好一项；后端识别类别 |
| list_rules | `{}` | `{ schemaVersion: 1, storeRevision: number, rules: SavedRule[] }` | 文件不存在返回 revision=0 与空列表；文件坏了报错 |
| save_rule | 见 7.1 | `{ storeRevision: number, savedRule: SavedRule }` | 串行校验及安全写入成功后才返回 |
| delete_rule | `{ ruleId: string, expectedRevision: number, expectedStoreRevision: number }` | `{ storeRevision: number, deletedId: string }` | ID、规则及文件修订均匹配；不存在报 RULE_NOT_FOUND |
| start_scan | `{ sourceId: string, rule: RuleSet }` + onEvent | `{ jobId: string }` | 无任务、来源有效、规则有效；创建快照后迅速返回，扫描后台运行 |
| get_job_snapshot | `{ jobId: string }` | JobSnapshot | 活跃/空闲/终态均可读取 |
| get_result_page | 见 7.2 | ResultPage | 当前任务均可读；未检查完成候选不作为结果返回 |
| get_source_issue_page | 见 7.2 | SourceIssuePage | 追加的必要读接口，防止快照携带无界异常清单 |
| prepare_processing | `{ jobId: string }` | ProcessingPlan | state=ready、完整检测结束；有界后台预检，命令异步等待计划 |
| start_processing | `{ jobId: string, planId: string }` + onEvent | `{ jobId: string, acceptedPlanId: string }` | state=ready、可执行计划匹配；锁内一次性消费计划并创建 processing 计数 |
| cancel_job | `{ jobId: string }` | `{ jobId: string, disposition: "requested" \| "already_requested" \| "no_op" }` | scanning/preparing/processing 请求取消；空闲/终态 no_op |
| release_job | `{ jobId: string }` | `{ released: true }` | canRelease=true；释放内存、来源、计划及归该任务所有的残留临时对象 |

release_job 对已经不存在的 jobId 返回 released=true，但绝不影响当前其他任务。其他带 jobId 的命令对未知 ID 返回 JOB_NOT_FOUND。sourceId 过期返回 SOURCE_NOT_FOUND。

### 7.1 规则写入

```ts
type SaveRuleRequest =
  | {
      mode: "create";
      expectedStoreRevision: number;
      name: string;
      rule: RuleSet;
    }
  | {
      mode: "update";
      ruleId: string;
      expectedRevision: number;
      expectedStoreRevision: number;
      name: string;
      rule: RuleSet;
    };
```

创建时由 Rust 分配 id、revision=1 和时间；修改保留 id/createdAt、递增 revision。规则内容相同的保存也算一次明确修改，避免两种修订语义。更新成功后整个文件 storeRevision +1。

先检查存储文件自加载后是否被外部改动，再检查 storeRevision 与单条 revision。任一冲突返回 RULE_CONFLICT，重新 list_rules 并让用户核对；不盲目重发保存，不默认覆盖。图片任务可执行期间仍允许管理规则，因为其快照不受影响。

### 7.2 分页读取

```ts
interface ResultQuery {
  offset: number;               // 非负安全整数
  limit: number;                // 1～500
  inspection: "all" | "passed" | "noncompliant" | "unreadable";
  processing: ProcessingStatus | "all";
  search: string;               // 不区分 ASCII 大小写的字面子串，不是正则
  expectedRevision: number | null;
}

// get_result_page request = { jobId: string, query: ResultQuery }
interface ResultPage {
  jobId: string;
  revision: number;             // 本页读取瞬间的 resultsRevision
  offset: number;
  limit: number;
  total: number;                // 当前过滤条件下结果数
  items: ImageRecord[];
}

interface SourceIssueQuery {
  jobId: string;
  offset: number;
  limit: number;
  expectedRevision: number | null;
}
// get_source_issue_page request = SourceIssueQuery；范围约束与图片分页相同
interface SourceIssuePage {
  jobId: string;
  revision: number;             // issuesRevision
  offset: number;
  limit: number;
  total: number;
  items: SourceIssue[];
}
```

多条件是 AND；search 仅匹配展示路径，ZIP 匹配 archivePath 和 entryPath。图片按 ordinal 升序；来源异常按首次发现顺序；本版不增加任意字段排序。offset 超出 total 返回空 items，不能当错误。

每次分页获取 total 和 items 使用同一份受保护视图。expectedRevision=null 表示获取最新一页；指定值不等于当前对应修订时返回 RESULT_REVISION_CHANGED，前端从第一页或当前页重新读取。分页不承诺跨请求冻结整个数据集；活动阶段使用最新页，不能不停重试旧修订。终态结果不再变动，适合逐页稳定浏览。

### 7.3 重复请求与调用结果不明

读取可重试；cancel/release 按上表幂等。prepare 重复点击在 preparing 时返回 JOB_BUSY，不并行生成计划。start_processing 在锁内核对并消费 planId，第二次调用返回 PLAN_CONSUMED 或 JOB_STATE_CONFLICT，绝不执行第二批写入。

start_scan/create-rule 等非幂等写操作不自动重试。start_scan 返回前可能已经产生 Channel 消息，前端需先创建 Channel；从首次消息获取 jobId。若调用返回与消息均丢失，单任务管理器通过 `get_job_snapshot({jobId})` 无法解决未知 ID，因此增加一个最小恢复入口：

| 命令 | request | 成功返回 | 用途 |
| --- | --- | --- | --- |
| get_current_job | `{}` | `{ job: JobSnapshot \| null }` | App 挂载或 IPC 结果不明时找到进程内现存任务；不恢复已退出进程的历史 |

规则保存结果不明时重新 list_rules，核对 id、名称及内容，再让用户决定下一步；不能通过一次自动重试创建重复规则。start_processing 结果不明时先读快照/当前任务，不能再次弹框启动新写入。

## 8 Channel 与界面恢复

```ts
interface JobEvent {
  jobId: string;
  seq: number;                 // 每任务从 1 起，实际发送消息时递增
  kind: "progress" | "state_changed" | "terminal";
  snapshot: JobSnapshot;       // 聚合快照，不带完整结果清单
}
```

状态变更消息及时发送，持续进度最多约每 100 ms 合并一次，终态及时发送。消息不携带图片二进制、临时文件路径或全量 ImageRecord。快照中的 lastEventSeq 等于该消息 seq；通过普通读取拿到的快照记录最近已分配的消息序号。revision 与 seq 不是同一个计数器。

1. App 持有 Channel，步骤组件卸载不销毁任务监听；开始扫描前先绑定回调，再 invoke。
2. start_scan 的 Channel 持续服务扫描、ready 和 preparing；start_processing 接受时才原子替换成新 Channel，不接受命令时不得替换。seq 跨 Channel 连续递增。
3. jobId 不匹配当前任务的消息丢弃；seq 不大于已接收值时丢弃；消息 snapshot.revision 小于当前展示快照时也不回滚状态。重复终态通知不得重复弹成功提示。
4. resultsRevision 变化时使当前结果页失效，合并刷新；不要每个图片事件都请求一整页。issuesRevision 同理。读页响应晚于新修订时丢弃旧页并重新读取。
5. 消息发送失败后，Rust 停止启动新写入并请求协作取消；正在提交者结束再结算。前端重新挂载通过 get_current_job/get_job_snapshot 和分页展示最终状态，首版不提供后台继续、断点恢复或重绑定后续跑。
6. 仅组件重挂载且 App Channel 仍有效时任务继续。真实 Channel 失联的检测依赖发送失败，不宣称能够瞬间感知所有 UI 卡死。

任务处于 idle 的 ready 时 Channel 失联不产生写入，也无需取消；之后必须重新扫描或保持原 App Channel 的正常流程，不能给已失联任务启动处理。后端将活动写入连接状态作为 start_processing 的前置检查，错误为 CHANNEL_UNAVAILABLE。

## 9 错误和原因码

code 用于程序分支，message 用于展示。字段问题的路径示例为 `rule.maxBytes`、`rule.geometry.width`、`rule.allowedFormats`。不返回堆栈、临时路径或未经裁剪的系统错误；必要的用户源路径已在记录中展示。

### 9.1 命令错误 ApiError

| code | 触发条件 | recovery |
| --- | --- | --- |
| INVALID_ARGUMENT | 类型、范围、枚举、未知字段或组合错误；fieldErrors 列全字段问题 | edit_input |
| MULTIPLE_SOURCES_UNSUPPORTED | 拖入路径数量不是一项 | edit_input |
| SOURCE_NOT_FOUND / JOB_NOT_FOUND | 注册对象不存在或已释放 | rescan |
| SOURCE_UNREADABLE / UNSUPPORTED_SOURCE | 导入不可读或类别不支持 | edit_input |
| ZIP_INVALID / ZIP_UNSUPPORTED / ZIP_UNSAFE_ENTRY | 根 ZIP 无法继续；也可作为任务 terminalError 的 code | edit_input |
| JOB_BUSY / JOB_STATE_CONFLICT | 已存在任务或当前阶段不允许操作 | none |
| PLAN_STALE / PLAN_CONSUMED | 计划不匹配、失效或已经被消费 | rescan |
| RULE_NOT_FOUND | 修改/删除目标已不存在 | retry |
| RULE_NAME_EXISTS | 建议的同名约束冲突 | edit_input |
| RULE_CONFLICT | 单条修订、存储修订或文件外部修改冲突 | retry |
| RULE_STORE_CORRUPT / RULE_SCHEMA_UNSUPPORTED | 规则文件无法完整解析或版本不支持 | none |
| RULE_STORE_WRITE_FAILED | 临时写入或提交失败；原文件不得静默清空 | retry |
| RESULT_REVISION_CHANGED | 分页的修订不匹配 | retry |
| CHANNEL_UNAVAILABLE / IPC_UNAVAILABLE | 无有效通知通道或传输不可用 | retry |
| RESOURCE_LIMIT | 任务级资源限制导致无法继续 | edit_input |
| CANCELLED | 长命令 prepare 等在返回前被取消 | none |
| CLEANUP_FAILED | 无法安全清理本任务临时文件，尚不能完全释放 | retry |
| INTERNAL_ERROR | 非预期后端失败，附可展示摘要 | none |

retry 表示可重新获取状态或由用户明确重试，不是自动覆盖写入许可。expectedRevision 冲突必须先刷新。未另行指定时 fieldErrors 为 []。

任务级 terminalError 也可复用第 9.3 节的 ZIP 构建/提交、写入、源变化及状态未知等稳定码：源变化的 recovery 为 rescan，可明确重新尝试的存储故障为 retry，状态未知为 none。对象级处理失败不会自动令任务 failed；只有协调器无法继续整个任务时才设置 terminalError。单张失败但其余都已结算时，任务仍为 completed。

### 9.2 检测失败 Problem

下表 details 的键与类型是契约；不依赖解析中文 message 提取数值。

| code | details | 语义 |
| --- | --- | --- |
| SIZE_BELOW_MIN | actualBytes:number, minBytes:number | 原图过小；整张禁止自动处理 |
| SIZE_ABOVE_MAX | actualBytes:number, maxBytes:number | 文件体积超过上限 |
| DIMENSION_MISMATCH | actualWidth:number, actualHeight:number, expectedWidth:number, expectedHeight:number | 固定尺寸不符 |
| RATIO_MISMATCH | actualWidth:number, actualHeight:number, ratioWidth:number, ratioHeight:number | 比例不符 |
| FORMAT_NOT_ALLOWED | actualFormat:string, allowedFormats:string[] | 数组按规则顺序包含格式枚举 |
| IMAGE_READ_FAILED / IMAGE_DECODE_FAILED | {} | 无法读取或完整解码 |
| UNSUPPORTED_IMAGE_VARIANT | variant:string | 不支持的动画、色彩或位深等变体 |
| RESOURCE_LIMIT | limitName:string, limit:number, actual:number\|null | 尺寸、内存、条目等超限；actual 未知时 null |
| EXTENSION_MISMATCH | extension:string\|null, actualFormat:string | 建议只作为 warning；不以此触发自动更名 |

业务失败按大小下限、大小上限、宽高、格式顺序展示；读取类问题优先展示。不合格可以有多个 failure，但同一个 code 不重复。

### 9.3 处理 / 来源问题 Problem

| code | 常见最终状态 | details 与处理含义 |
| --- | --- | --- |
| BELOW_MIN_NOT_FIXABLE | skipped | minBytes、actualBytes；即使其他参数可修正也跳过整张 |
| OUTPUT_NAME_CONFLICT | skipped | targetDisplayPath:string；不能覆盖无关文件或 ZIP 条目 |
| SOURCE_CHANGED | skipped | {}；重新扫描才能再处理；ZIP 源变化阻断整包 |
| UNSAFE_COMMIT_UNSUPPORTED | skipped 或任务阻断 | {}；存储目标未满足安全提交条件 |
| RULES_UNSATISFIABLE | unachievable | attempts:number；策略内没有同时达标候选，不能声称数学上永远不可能 |
| ENCODE_FAILED / CANDIDATE_INVALID | failed | {}；编码失败或候选完整解码失败 |
| PERMISSION_DENIED / FILE_BUSY / DISK_FULL / WRITE_FAILED | failed | {}；保留原件，不能强制覆盖 |
| COMMIT_FAILED | failed | {}；确认原件仍完整的提交失败 |
| COMMIT_STATE_UNKNOWN | failed | {}；需要用户检查源位置，不自动重试写入 |
| ORIGINAL_REMOVE_FAILED | partial | originalDisplayPath:string, outputDisplayPath:string；新旧都保留 |
| CANCELLED | cancelled | {}；未提交工作取消 |
| JOB_ABORTED | failed | {}；其他任务级致命错误导致未完成项终止 |
| ZIP_INVALID / ZIP_UNSUPPORTED / ZIP_UNSAFE_ENTRY | 来源阻断 | entryIndex:number\|null；结构、变体或路径问题 |
| ZIP_BUILD_FAILED / ZIP_VERIFY_FAILED / ZIP_COMMIT_FAILED | failed | {}；候选不能计为已覆盖；无法确认源状态时改用 COMMIT_STATE_UNKNOWN |
| PATH_UNREADABLE / LINK_SKIPPED / FILE_IDENTITY_UNSAFE | 来源异常或阻断 | {}；明确说明影响范围，不能默默漏扫 |

源 ZIP 在处理前发现变化：不构建新包，全部尚待处理项 skipped/SOURCE_CHANGED。构建过程中或提交前变化：所有待提交项不得提交，结算为 skipped/SOURCE_CHANGED；已失败或原本跳过项保留原因。任务可 completed，但 sourceCommit=failed，界面明确“源 ZIP 已变化，未写回”。

## 10 规则文件与后端内部数据

### 10.1 rules.json

实际位置通过 Tauri 应用配置目录解析，不能写死用户目录，也不依赖安装目录或当前工作目录。编码 UTF-8。唯一持久化的业务文件为规则文件，结构如下：

```json
{
  "schemaVersion": 1,
  "storeRevision": 1,
  "rules": [
    {
      "id": "rule_demo_01",
      "name": "一寸证件照",
      "revision": 1,
      "createdAt": "2026-10-18T02:30:00.000Z",
      "updatedAt": "2026-10-18T02:30:00.000Z",
      "rule": {
        "minBytes": 20480,
        "maxBytes": 204800,
        "geometry": { "mode": "exact", "width": 295, "height": 413 },
        "allowedFormats": ["jpeg", "png"]
      }
    }
  ]
}
```

schemaVersion 管结构，storeRevision 管一次保存/删除后的文件版本，SavedRule.revision 管单条记录，不能混用。示例 ID 仅为文档数据，真实值由 Rust 生成。

- 文件不存在：读出空集合、storeRevision=0；第一次保存才创建文件。
- 读取：校验版本、所有字段、唯一 ID、名称约束、顺序及规则合法性；不把部分坏规则静默丢弃后覆盖原文件。
- 保存：单一写锁 → 核对外部文件指纹与修订 → 校验完整新文件 → 同目录临时写入与同步 → 受控替换 → 更新内存 → 返回成功。
- 写入前失败：保持原文件和内存版本；提交结果不明：重新核对磁盘，返回错误直到确认，不把内存当作已经持久化。
- 更高 schemaVersion：拒绝修改，保留文件。V1 不实现通用迁移框架；未来升级明确写出逐版本迁移。
- 不保存来源、jobId、检测结果、处理计划、图片内容、用户任务历史或 UI 主题到该文件。

### 10.2 仅 Rust 持有的数据

| 数据 | 最小字段 / 语义 |
| --- | --- |
| RegisteredSource | sourceId、PathBuf、来源类别、根目录/文件身份、使用中的 jobId |
| SourceFingerprint | 文件身份、字节数、修改时间、SHA-256；ZIP 包整体指纹与原条目索引；hash 不暴露给前端授权写入 |
| Job | JobSnapshot 数据、结果与异常集合、有界工作队列、取消标志、通知通道、当前计划 |
| InternalPlan | planId、规则/策略/结果版本、逐项目标格式与位置、源指纹、主跳过原因、是否已消费 |
| Candidate | 临时文件句柄、候选属性、复检结论、所属 itemId；不能仅用可猜测文件名认定所有权 |
| CommitResult | 未修改、已替换、已更名完成、新旧并存、状态未知；驱动 ProcessingResult，不由 UI 推测 |
| ResourceLimits | 图片/ZIP/内存/临时空间边界及有限搜索次数；固定内部配置，不新增用户高级设置页 |

指纹用于识别变化，不能代替提交时的身份确认和访问约束。跨后缀写入不是跨文件原子事务。进程崩溃后的孤立临时文件或新旧副本不做自动续跑，也不能盲目删除。

## 11 本次提出的处理口径

本节算法结合最新用户决定作为 V1 实现口径；实际功能验证结果记入阶段记录。协议不新增用户开关。

### 11.1 比例判定与生成建议

不采用隐含的百分比容差；采用整数像素舍入规则。设最简目标比为 p:q，图片逻辑宽高为 W:H，定义 `roundHalfUp(a/b)=floor((2a+b)/(2b))`，使用足够宽的整数并检查运算溢出。

首先要求 W≥295 且 H≥413；低于下限以 DIMENSIONS_BELOW_MIN 判为不合格，并在处理时跳过。满足该下限后，下面任一条件成立即视为符合比例：

```text
H == roundHalfUp(W*q/p)
或
W == roundHalfUp(H*p/q)
```

修正时：若 W*q > H*p，保持 H，令 W'=roundHalfUp(H*p/q)；否则保持 W，令 H'=roundHalfUp(W*q/p)。生成值必须不大于原边界、宽≥295、高≥413 且经过同一判定；否则跳过并返回 MIN_DIMENSIONS_NOT_FIXABLE，不得放大。

| 输入 / 目标 | 建议结果 |
| --- | --- |
| 1200×800，1:1 | 800×800 |
| 800×1200，1:1 | 800×800 |
| 1200×800，2:3 | 533×800 |
| 400×300，4:3 | 高度低于 413，跳过；不允许交换一寸下限 |
| 1000×666，3:2 | 判定不通过；应修正为 999×666 |
| 1000×667，3:2 | 判定通过，因 1000×2/3 舍入为 667 |
| 1×1，1000:1 | 判定不通过且无法缩小达标，不能生成零高图片 |

为减少体积而继续缩小时，每次从解码原图派生，并重新按这一整数规则生成候选；fixed/exact 模式始终只允许指定的精确宽高。比例规则容许的是像素离散化，不能把它用于放宽 exact 尺寸。

### 11.2 其他建议与待验证参数

| 项目 | 本次建议 / 尚需验证 |
| --- | --- |
| 常用比例 | 1:1、2:3、3:2、3:4、4:3、9:16、16:9；仅作为表单快捷值 |
| 大小单位 | KiB/MiB，内部 bytes；换算及取整按第 2 节 |
| 规则同名 | trim + Unicode NFC 归一后精确比较，区分大小写；同名创建拒绝，用户通过编辑已有规则更新，不静默覆盖 |
| 图片发现 | 目录/ZIP 的每个普通文件读取受限头部识别 JPG/PNG/BMP；已知图片后缀但头部损坏也产生 unreadable 记录。其他格式忽略，单文件显式选择不支持文件则直接报错 |
| 错误后缀 | 独立 warning；按实际编码检测。仅因后缀错误不触发处理；发生实际格式转换才改后缀，JPEG 新目标使用 .jpg。保留格式的处理保留原文件名 |
| EXIF | 按显示方向检测逻辑宽高；输出像素归一方向，不能保留一个会再次旋转的旧标签 |
| ZIP | 仅普通未加密、非分卷、Stored/Deflate；嵌套包保留；任何无法验证/保留的条目阻断整包写回 |
| PNG / BMP | 不支持 APNG 动画，不以丢帧方式处理；PNG 无损，BMP 输出不透明；透明合成白色 |
| 元数据与色彩 | 不承诺复制 EXIF/ICC；先验证常见 RGB/RGBA 样本和方向归一。无法保证正确颜色的色彩配置、位深或编码变体明确拒绝，不能静默转色 |
| JPEG 搜索 | 质量≥50；单张最多 5 次候选编码，包含调整尺寸后的重试；实际测量候选，不假设严格单调 |
| 比例缩小下限 | 固定宽≥295、高≥413，不交换横竖；无法满足时跳过，不放大；精确尺寸模式不套用该限制 |
| 资源上限 | 每批一个顺序工作项；单图≤128 MiB、2400 万像素，解码器分配≤256 MiB；ZIP≤10000 条、单条≤128 MiB、展开总量≤2 GiB；结果≤20000 张。磁盘不足返回写入失败并保留未提交原件 |

方向、比例和搜索默认值形成后端 `processingPolicyVersion`，例如评审中使用 `v1-draft`。任务与计划都记录该值；它不提供用户切换算法版本的功能。正式发布前必须冻结策略，并将确定值同步到 PRD 和实现测试。

发现阶段无法读取头部且文件名属于支持的图片后缀时，建立 unreadable 记录；其他无法判断类别的文件记录 PATH_UNREADABLE 来源异常并将扫描覆盖标为 partial。已知 .jpg 文件实际为可识别但不支持的其他编码时，目录/ZIP 扫描按不支持格式忽略，不伪装为可处理 JPEG；显式单文件导入则报 UNSUPPORTED_SOURCE。

## 12 调用示例与前端状态映射

### 12.1 扫描请求

下面是 start_scan 的 request JSON；onEvent 在 invoke 的同层另行传入。

```json
{
  "sourceId": "source_demo_01",
  "rule": {
    "minBytes": null,
    "maxBytes": 204800,
    "geometry": { "mode": "ratio", "width": 1, "height": 1 },
    "allowedFormats": ["jpeg", "png"]
  }
}
```

典型调用顺序：

```text
get_current_job                         → 恢复进程内现有任务或进入导入页
list_rules                             → 规则列表
choose_source / register_dropped_sources → 来源 ID
start_scan + Channel                   → jobId
Channel / get_job_snapshot              → ready + scanComplete=true
get_result_page / get_source_issue_page → 用户先看到检测结果
prepare_processing                     → 展示该 planId 的确认信息
用户明确确认
start_processing + Channel             → 计划一次性消费
Channel / get_job_snapshot              → completed / cancelled / failed
get_result_page                        → 按真实提交情况展示结果
release_job                            → 清理并开始下一次任务
```

### 12.2 确认摘要示例

场景：5 张不合格图片，1 张低于下限、1 张名称冲突，剩余 3 张尝试；它们不一定最终全部成功。

```json
{
  "planId": "plan_demo_01",
  "jobId": "job_demo_01",
  "basedOnResultsRevision": 12,
  "processingPolicyVersion": "v1-draft",
  "createdAt": "2026-10-18T02:35:00.000Z",
  "scopeCount": 5,
  "eligibleCount": 3,
  "skippedCount": 2,
  "skipReasons": [
    { "code": "BELOW_MIN_NOT_FIXABLE", "count": 1 },
    { "code": "OUTPUT_NAME_CONFLICT", "count": 1 }
  ],
  "conversionCount": 1,
  "geometryChangeCount": 2,
  "whiteCompositeCount": 1,
  "defaultTargetFormat": "jpeg",
  "outputFormatCounts": [
    { "format": "jpeg", "count": 2 },
    { "format": "png", "count": 1 }
  ],
  "warnings": ["OVERWRITE_ORIGINALS", "STRETCH_DISTORTION", "FIRST_ALLOWED_FORMAT", "WHITE_BACKGROUND"],
  "blockingProblems": []
}
```

这个例子独立于上一份扫描请求；其规则设置了有限大小下限。执行可能最终得到 succeeded=2、unachievable=1、skipped=2，其余处理计数为 0，scope 始终为 5。

### 12.3 四步 UI 映射

| 界面 | 权威数据 | 可执行操作 |
| --- | --- | --- |
| Step 1 导入与规则 | SourceRef、SavedRule、当前 RuleSet | 导入、配置、保存规则、检测 |
| Step 2 检测结果 | JobSnapshot.scan、ImageRecord.inspection、SourceIssue | 分页、筛选、准备计划；不能直接写文件 |
| Step 3 处理确认 | ProcessingPlan | 明确确认绑定 planId；返回结果页不写文件 |
| Step 4 处理完成 | JobSnapshot.processing、ImageRecord.processing | 看成功/跳过/失败/部分完成；释放任务后新建检测 |

准备和处理中展示对应阶段、取消按钮和实际数量。源路径及文件名以文本渲染。状态徽标从 inspection 与 processing 分别映射，不能把“原检测不通过但已修复”误显示为仍未修复，也不能抹去原失败原因。

## 13 后续实现的契约验收

以下是必须实现的验收用例，本轮文档设计不代表已执行：

| 编号 | 用例 / 断言 |
| --- | --- |
| C01 | TS 与 Rust 使用同一 JSON 样例，字段、null、枚举和 tagged union 一致；拒绝未知请求字段 |
| C02 | bytes 两端 inclusive、null 独立生效、0 不等于不限；安全整数溢出和非法尺寸被拒绝 |
| C03 | 6:4 归一到 3:2；第 11 节整数样例在扫描、候选与复检中一致 |
| C04 | JPG/JPEG 映射 jpeg，格式顺序不变；允许的 PNG 不因为 jpeg 排第一就被转换 |
| C05 | 修改/删除保存规则不改变已开始任务；同名、过期修订与外部文件修改不静默覆盖 |
| C06 | start_scan 消息早于响应、重复 start_processing、失联和旧任务消息不触发二次写入或状态回滚 |
| C07 | 分页 total/items 同版本；修订变化显式处理，结果与异常数量大时快照不膨胀 |
| C08 | 低于下限且有其他失败时列全原因；整张跳过；计划与 processing 分母、终态合计一致 |
| C09 | 准备后取消确认不修改原件；再次准备使旧 planId 失效；计划后源变化也能阻止提交 |
| C10 | ZIP 候选通过时仍 awaiting_commit；整包提交前失败/取消不得显示 succeeded；非图片与失败图片保留 |
| C11 | 新格式发布成功、旧文件删除失败时 partial，展示两处路径，不计入 succeeded |
| C12 | 取消与提交竞争按真实磁盘结果结算；release 不清理活跃工作；清理失败不丢失所有权记录 |
| C13 | rules.json 不存在、损坏、高版本、写入失败分别处理；重启只恢复规则，不出现任务历史 |
| C14 | 普通文件/ZIP 权限、重名、磁盘不足、身份变化、提交结果未知均有稳定码，不以中文字符串分支 |

实现落点为 `model.rs` / `contracts.ts` 的 DTO，`commands.rs` / `api.ts` 的命令，`jobs.rs` 的状态与计数，`rules.rs` 的同源判定及 `presets.rs` 的版本化规则存储。它们共用本文语义，不新增接口网关、数据库或类型生成框架。
