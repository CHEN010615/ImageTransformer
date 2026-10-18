# ImageTransformer 技术架构设计

版本：V1.0 评审稿  
日期：2026年10月18日  
技术方向：Rust + React  
依据：[PRD](Z:/project/ImageTransformer/docs/PRD.md)、[Stitch 界面导出](Z:/project/ImageTransformer/design/stitch/3808869450342199853/README.md)  
接口细化：[接口与数据规格 V1](Z:/project/ImageTransformer/docs/api-data-spec.md)；字段、状态、分页和错误码以该评审稿的具体契约为准，待定产品策略仍需评审。  
状态：V1 已实现。最终选型及实测结果见 docs/development-log.md；正文保留架构评审过程，旧建议以本段及需求第 12 节覆盖。

开发前定稿：最新确定项见[需求文档第 12 节](Z:/project/ImageTransformer/docs/requirements.md)。JPEG 最低质量 50、最多尝试 5 次；比例只缩小且固定宽≥295、高≥413，不允许横竖交换，无法满足时跳过；Windows 10+、x64、EXE 安装包已确定。扩展故障场景专项验证暂缓，保留基本候选复检与成功后替换。测试在大模块完成或修改完成后集中执行，以[AGENTS.md](Z:/project/ImageTransformer/AGENTS.md)为准。本文与上述决定冲突的旧建议不再作为前置阻断要求。

## 1 架构结论

采用 **Tauri 2 + React + TypeScript + Vite** 构建本地桌面软件。React 负责四步交互和亮暗主题；Rust 负责文件访问、规则判定、图片处理、ZIP 更新及最终提交。图片原始数据不进入 React 状态，不通过前端 Canvas 实现最终转换。

第一版使用一个主窗口、一个活动批次和一个 Rust crate，内部按职责拆分模块。规则保存为带版本号的 JSON，任务与结果只存在于内存。无需本地 HTTP 服务、数据库或独立后台进程。

软件支持范围继续遵循 PRD：Windows 10 及以上，JPG/JPEG、PNG、BMP，单文件、目录及 ZIP。界面原型中超出这一范围的示例文案不自动扩充功能。

## 2 方案比较

| 方案 | 对本项目的适配 | 取舍 |
| --- | --- | --- |
| Tauri 2 + React + Rust | 推荐；Rust 直接承担文件和图片处理，React 承载已有界面 | Windows 使用 WebView2，须处理运行时安装和版本验证 |
| Electron + React + Rust 模块或子进程 | 也可实现，但引入 Node 与 Rust 的额外集成和分发工作 | 当前功能不需要额外的 Node 运行时 |
| Rust 服务 + 浏览器 React 页面 | 可复用网页技术 | 需要服务生命周期和本地端口管理，不符合本项目优先采用桌面软件的方向 |

Tauri 在 Windows 上使用 WebView2，应用交付必须考虑该运行时；不能把“本地应用”理解成没有系统运行时依赖。[Tauri WebView 说明](https://v2.tauri.app/reference/webview-versions/)

## 3 cc-switch 的参考结论

参考对象固定为 [cc-switch 提交 77c6dc7](https://github.com/farion1231/cc-switch/tree/77c6dc793d4fbc13bc96163d55d747b02f887a8b)，避免将未来分支变化混入本次设计。已读取依赖配置、Tauri 配置、前端 API、事件 hook、Rust 命令、配置写入和 CI 文件。

| 实际观察 | 本项目采用方式 |
| --- | --- |
| React、TypeScript、Vite、Tailwind、Radix 及 Tauri 2 组合 | 沿用技术组合，按实际页面需要引入组件，不整体复制依赖表 |
| 前端通过 API 文件集中封装 invoke | 业务组件通过 api.ts 调用后端，不到处硬编码命令字符串 |
| Rust commands 调用业务模块，主入口注册命令 | 命令保持薄层，图片算法与 ZIP 逻辑不依赖窗口组件 |
| useTauriEvent 处理异步监听注册和卸载 | 借鉴生命周期管理；批次数据采用任务 Channel，不照搬所有全局事件 |
| config.rs 将临时写入与提交分离 | 借鉴先生成、后提交；图片需增加完整解码与复检，ZIP 需整包校验 |
| capabilities、构建和测试配置独立 | 按本工具需要配置权限及 Windows 验证，不照抄网络权限 |
| SQLite、网络代理、托盘、自动更新和多种业务服务 | 属于 cc-switch 的业务规模，第一版不引入 |

源码依据：[前端依赖](https://github.com/farion1231/cc-switch/blob/77c6dc793d4fbc13bc96163d55d747b02f887a8b/package.json)、[Rust 依赖](https://github.com/farion1231/cc-switch/blob/77c6dc793d4fbc13bc96163d55d747b02f887a8b/src-tauri/Cargo.toml)、[API 示例](https://github.com/farion1231/cc-switch/blob/77c6dc793d4fbc13bc96163d55d747b02f887a8b/src/lib/api/settings.ts)、[监听 hook](https://github.com/farion1231/cc-switch/blob/77c6dc793d4fbc13bc96163d55d747b02f887a8b/src/hooks/useTauriEvent.ts)、[临时写入与提交](https://github.com/farion1231/cc-switch/blob/77c6dc793d4fbc13bc96163d55d747b02f887a8b/src-tauri/src/config.rs)、[CI](https://github.com/farion1231/cc-switch/blob/77c6dc793d4fbc13bc96163d55d747b02f887a8b/.github/workflows/ci.yml)。

参考工程结构和实现思路，不以其配置文件覆盖本项目需求。如果后续实际复制源码，需要保留该代码适用的许可证声明。

## 4 总体结构

```mermaid
flowchart TB
    subgraph UI[React 界面]
        Views[导入与规则 / 检测结果 / 处理确认 / 完成]
        State[页面状态与任务快照]
        API[类型化 API]
        Views --> State --> API
    end
    subgraph Host[Tauri 与 Rust]
        Commands[命令与权限边界]
        Jobs[任务协调器]
        Scan[目录与 ZIP 扫描]
        Rules[纯规则判定]
        Imaging[解码 / 缩放 / 拉伸 / 编码]
        Commit[候选复检与提交]
        Store[规则存储]
        Commands --> Jobs
        Commands --> Store
        Jobs --> Scan
        Jobs --> Rules
        Jobs --> Imaging
        Jobs --> Commit
        Commit --> Rules
    end
    API -->|invoke| Commands
    Jobs -->|Channel 阶段与增量通知| State
    Store --> JSON[本地 rules.json]
    Scan --> Files[用户图片与 ZIP]
    Commit --> Files
```

Rust 是任务状态和结果的唯一权威来源。前端表单负责即时提示，Rust 必须再次校验规则和路径；前端不能传入“已通过检测”等标志来绕过后端判断。

## 5 技术选型

| 层次 | 建议 | 用途与边界 |
| --- | --- | --- |
| 桌面 | Tauri 2 | 窗口、IPC、安装包；使用现成 dialog 和 single-instance 插件 |
| 界面 | React + TypeScript | 四个步骤共享布局、规则表单、结果表格、风险提示 |
| 构建 | Vite + pnpm | 前端构建与依赖锁定 |
| 样式 | Tailwind 构建产物 + CSS 变量 | 将 Stitch 样式转为本地资源，亮暗模式共用组件 |
| 可访问控件 | 按需使用 Radix 组件 | 确认对话框、复选框等交互；保持原型视觉 |
| 状态 | React useReducer + Context | 页面步骤、表单、当前任务摘要与当前页结果；暂不引入全局状态库 |
| 调度 | Tauri/Tokio 运行时 + 有界阻塞工作 | 图片和 ZIP 运算不阻塞 UI 或异步执行器 |
| 图片 | image crate | 识别、JPG/PNG/BMP 解码编码、尺寸调整；只启用所需格式 |
| ZIP | zip crate | 读取条目、复制未修改条目、构建新包 |
| 遍历 | walkdir | 目录遍历和错误隔离，不跟随目录符号链接形成循环 |
| 数据与错误 | serde、serde_json、thiserror | 规则序列化、IPC 数据和稳定错误码 |
| 临时文件 | tempfile | 创建临时文件，候选与提交目标保持同卷 |
| 源文件指纹 | sha2 + 文件元信息 | 比较检测时与提交前的内容，识别来源变化 |
| 测试 | cargo test、Vitest、React Testing Library | 业务规则、文件安全与界面状态验证 |

image 提供格式识别、解码/编码和资源限制入口；zip 提供 ZIP 读写能力。实际采用的版本和 feature 集在验证后固定到锁文件，不直接复制 cc-switch 的旧版本，也不在构建中使用浮动 latest。[image 文档](https://docs.rs/image/latest/image/)、[zip 文档](https://docs.rs/zip/latest/zip/)

不预先加入 OpenCV、ImageMagick、GPU 库、Rayon、数据库、HTTP 服务、自动更新或大型表单框架。若后续测量发现性能瓶颈，再针对证据调整，不以原型页脚中的 GPU 文案作为实现要求。

## 6 前端组织与原型对齐

四个页面对应四个步骤，共享一个应用外壳、一个规则编辑组件和一个结果表格。亮色与暗色采用语义 CSS 变量切换，不复制两份页面。无需为了四步流程引入路由库。

建议目录仅描述未来结构，不表示已经生成：

```text
src/
  app/                 应用壳、步骤切换、主题
  features/
    rules/             规则表单与保存操作
    batch/             导入、检测、确认、完成和结果表格
  components/ui/       按需使用的通用控件
  lib/api.ts           invoke 与 Channel 接入
  lib/contracts.ts     前后端数据约定
  styles/              本地样式和主题变量
src-tauri/
  src/
    lib.rs             初始化、插件及命令注册
    commands.rs        IPC 参数验证与调用
    model.rs           规则、任务、结果、错误码
    jobs.rs            状态转换、调度、取消
    scan.rs            文件与目录发现
    rules.rs           可重复使用的纯判定
    imaging.rs         解码、方向、尺寸、编码、复检输入
    archive.rs         ZIP 条目读取与整包重建
    commit.rs          源文件校验、冲突处理、提交
    presets.rs         rules.json 读写
  tests/               图片、ZIP、取消及失败保护测试
  capabilities/        窗口权限
design/stitch/          原始设计资料，保持不变
docs/                  需求、PRD、架构
```

Stitch HTML 作为视觉参考，拆分为 React 组件；不将整份 HTML 放入 iframe 或 dangerouslySetInnerHTML。Tailwind 在构建时生成 CSS；图标和许可允许的字体本地打包，移除 Google Fonts 和 Tailwind CDN 运行时依赖。

已发现的原型冲突：

| 原型内容 | 实现约束 |
| --- | --- |
| 支持 WebP、TIFF 等格式 | 校正为 JPG/JPEG、PNG、BMP |
| 智能裁剪、严格保持比例选项 | 按 PRD 的比例或尺寸模式处理，失配用拉伸，不增加裁剪 |
| 保留 EXIF 选项 | 尚未确认元数据策略，不显示成已经保证的能力 |
| GPU / Metal / Vulkan 提示 | 第一版是 CPU 处理，显示真实运行状态 |
| 示例数量、版本号及结果 | 绑定真实任务数据，不保留演示值 |

结果列表按需获取，建议每次 200 行。前端不持有所有解码图片、不随每张图片完成而重新渲染整个结果集。分页足够时不额外引入虚拟列表；如果最终交互要求连续滚动，优先采用成熟虚拟列表组件。

## 7 IPC 与状态约定

### 7.1 命令边界

| 命令 | 作用 |
| --- | --- |
| choose_source(kind) | 后端打开系统选择器，注册本次来源并返回 sourceId 与展示信息 |
| register_dropped_sources(paths) | 校验拖入路径并注册来源，不能绕过范围检查 |
| list_rules / save_rule / delete_rule | 读取及更新规则文件 |
| start_scan(sourceId, rule, channel) | 校验规则、创建批次、返回 jobId，后台开始扫描 |
| get_job_snapshot(jobId) | 获取阶段、统计、修订号和异常摘要 |
| get_current_job() | 界面恢复或调用响应丢失时查询当前任务，避免重复启动 |
| get_result_page(jobId, query) | 按页读取结果；限制每次行数 |
| get_source_issue_page(jobId, query) | 分页读取无法对应单张图片的目录或 ZIP 来源异常 |
| prepare_processing(jobId) | 在检测完成后生成确认摘要、源状态检查结果与 planId |
| start_processing(jobId, planId, channel) | 用户确认后启动，拒绝过期计划和重复执行 |
| cancel_job(jobId) | 发出协作式取消请求 |
| release_job(jobId) | 无后台工作时释放已检测或已结束批次、来源及所属临时文件 |

后端注册来源后，以 ID 访问路径。处理命令不接受任意替换路径或前端伪造的结果列表。来源、规则或检测结果变更时，使旧 planId 失效。planId 用于一致性校验，不被视为独立的用户授权证明；用户确认仍由应用流程保证。

### 7.2 数据约定

- RuleSet：minBytes/maxBytes（不限为 null）、geometry（ratio 或 exact）、allowedFormats 有序数组。SavedRule 保存 id、name、revision 和 RuleSet；schemaVersion 放在规则文件根节点，具体结构见接口规格。
- Source：后端保留 PathBuf；ZIP 图片以 archiveId 和条目序号定位，同时保留原始条目名称。
- ImageRecord：itemId、来源展示路径、实际格式、字节数、按约定方向计算的宽高、完整问题列表。
- Job：jobId、规则快照、状态、扫描清单、结果、取消标志、源指纹、计划版本。
- ProcessingResult：itemId、状态、原始信息、最终信息、最终路径、结构化错误。
- ApiError：稳定 code、可读 message、可选 itemId；不以解析错误字符串决定业务行为。

字节数和尺寸在 Rust 中采用适当的无符号整数，计算使用溢出检查。JSON 数值上限必须限制在 JavaScript 安全整数范围内，不能将任意 u64 无条件当作前端 number。

首版可以手写少量 TypeScript 数据类型，并用 Rust JSON 样例与前端契约测试检查字段和枚举一致；只有接口规模增长后才考虑类型生成工具。

### 7.3 进度通信

使用 invoke 发起操作，使用 Tauri Channel 传递有序阶段通知、统计和结果修订号。Channel 更适合任务进度流；大结果集仍通过分页命令读取，不把全部图片二进制或整批结果塞入消息。[Tauri Channel 文档](https://v2.tauri.app/develop/calling-frontend/#channels)

建议进度合并至约每 100 毫秒一次；终态必须及时发送。消息携带 jobId 和单调递增序号，React 忽略旧批次消息。Rust 先更新状态，再通知前端；消息丢失或界面重新挂载时，通过快照和当前页恢复，不重跑处理命令。

采用 App 级订阅，切换步骤不重建任务。前端失联时停止安排新的写入，已进入提交的对象按实际结果结束；不因无法发送进度就回滚已经提交的文件。

## 8 任务调度与资源控制

第一版每次只运行一个批次，检测结束后才能进入处理。批次内部使用有限并发，不为每张图片无界创建线程。single-instance 避免同一应用多开时意外同时处理同一目录，但不能代替外部修改检查。

V1 实现：批次内顺序处理，每次最多一个解码/转换工作项。单图最多 128 MiB、2400 万像素，解码器分配上限 256 MiB；每个候选及原图处理完释放。元信息最多 20000 项，结果按页返回。这里的解码限制不等于整个进程树的内存上限；实测见开发记录。

ZIP 第一版一个包由一个工作项顺序读取和构建，避免多个写入者共享 ZipWriter。不将整个 ZIP 解压到任意目录，也不把所有候选图片同时保存在内存。

有限时长的解码编码调用放入有界 spawn_blocking。不能依赖 abort 强行停止已开始的阻塞调用，取消检查放在文件之间、候选编码尝试之间、复制块之间和提交前；大图单次编解码可能延迟取消响应。[Tokio 说明](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html)

提交开始后暂不响应中断，完成一次文件或整包提交后再确认取消状态。关闭窗口时，如有活动写入，应请求取消并等待当前提交结束，而不是直接退出。强杀、断电和存储设备故障不能承诺与正常取消相同的结果。

扫描先读元数据以控制分配，但不能仅凭头部就声明图片完整可读。被标记为正常可检测的图片需要完整解码验证并及时释放缓冲；这样可以识别头部正常但内容截断的图片。

## 9 图片处理流水线

1. 注册来源并记录文件身份、长度和修改信息；对实际读取内容计算指纹。
2. 嗅探实际格式，限定 JPG/PNG/BMP；应用解码限制并完成解码验证。
3. 按最终确认的 EXIF 方向策略计算逻辑宽高，由 rules.rs 返回全部不通过项。
4. 低于原文件大小下限时跳过整张；通过项不重新编码。
5. 不合格图片处理前检查源仍与检测时一致；锁定规则快照和目标路径，预检重名。
6. 根据比例或固定尺寸生成候选，必要时透明区域合成白色，再编码为目标格式。
7. 对候选重新完整解码，验证文件大小、宽高和实际格式。
8. 候选达标后进入统一提交模块；成功提交后才发布“已达标并覆盖”。

规则判定保持纯函数：输入图片属性与规则，输出问题列表。扫描和复检共用，不维护两套独立的前后端判定。

### 尺寸与编码策略

- 比例模式先在原边界内保持一边、缩短另一边。仍超体积时允许按目标比例进一步缩小。
- 固定尺寸模式必须保持目标像素宽高，不允许为减小体积擅自改变尺寸。
- 选定的输出格式已在允许列表内时保留；只有格式不允许时使用列表第一项。
- JPEG 使用有限的质量候选搜索，不依赖“字节数严格随质量单调”的假设；实际测量每个候选大小。
- PNG 使用无损编码设置，不自动调色板量化为有损输出。BMP 不伪装成具有 JPEG 式质量压缩。
- 不反复解码已经压缩的候选来生成下一候选；从同一解码原图重新派生，减少累计损失。
- 搜索受尝试次数、最低质量和最小尺寸限制；只承诺“在允许策略内寻找达标结果”，不承诺数学意义上的最优画质。
- 当候选低于下限时不能继续盲目减小体积。不能同时满足上下限时保留原件。

image 的底层 decoder 可读取方向和 ICC 等元数据，但这不代表高层 load/save 自动保留所有元数据或完成色彩管理。对于非标准色彩和特殊位深图片，必须在选型验证中确认结果，无法可靠处理的样本明确拒绝，不能默默产生错误颜色。[ImageDecoder 文档](https://docs.rs/image/latest/image/trait.ImageDecoder.html)

## 10 ZIP 处理与文件提交

### 10.1 ZIP 构建

建议首版支持未加密、非分卷、Stored/Deflate 的普通 ZIP，嵌套压缩包作为普通文件保留。该建议是 PRD 特殊 ZIP 边界的候选决策，不自动将所有 ZIP 变体宣布为支持。

读取阶段校验路径、条目数、解压后大小、解压总预算和实际流读取量。拒绝路径穿越、绝对路径、盘符/设备路径、符号链接及无法安全映射的条目。对重名条目、大小写折叠冲突和转换目标冲突预先给出结果，不能通过名称覆盖不同条目。

逐条读取原包：修改成功的图片写入候选内容，失败或跳过图片与非图片条目保留原始内容。可使用库提供的原始条目复制功能，但复制不等于完整性验证；必须读取验证 CRC/长度并保持原始名称、顺序和必要属性，不悄悄遗漏空目录或不支持内容。[ZipWriter 文档](https://docs.rs/zip/latest/zip/write/struct.ZipWriter.html)

完成临时包后重新打开，验证条目清单、未修改条目内容一致性、CRC、已修改图片复检结果。关闭相关句柄后，再通过统一提交逻辑替换原包。包内候选达标状态在整包提交前均为“待写入”。

不能通过直接向原 ZIP 追加条目替代重建验证流程，否则取消或写入异常会影响源包。

### 10.2 同路径替换

候选文件和临时 ZIP 创建在目标所在目录，避免跨卷替换。候选写完后 flush/sync、关闭写入、完整复检，再执行受控替换。规则 JSON 也复用这一基本原则。

tempfile 的 persist 可替换目标，但不自动完成文件和目录同步，且不能跨文件系统；因此不能把调用成功等同于所有掉电场景都有持久性保证。[tempfile 文档](https://docs.rs/tempfile/latest/tempfile/struct.NamedTempFile.html#method.persist)

Windows 提交集中在 commit.rs。需要验证替换后的权限及属性；必要时使用 windows-sys 调用系统替换能力，不复制一套不必要的通用文件系统框架。系统 ReplaceFileW 也有同卷要求和特定失败语义，必须分类处理后检查文件状态。[Microsoft ReplaceFileW 文档](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-replacefilew)

先验证本地 NTFS 的提交行为。网络共享、映射盘、同步盘、可移动介质必须做独立测试；未验证或不支持安全提交时返回明确错误，不降级成“先删原文件再复制”。

### 10.3 转换扩展名

a.png 转 a.jpg 涉及两个路径，不能声称像同路径替换一样具备单操作原子性：

1. 生成并复检候选。
2. 以不覆盖已有目标的方式发布 a.jpg；重名立即失败。
3. 核对 a.png 仍是本次处理的源文件，再移除旧文件。
4. 新文件发布成功但旧文件删除失败时，保留两份并报告“新文件已生成，原文件未移除”，不标记完整覆盖成功，也不自动删除可能被外部修改的新文件。

第一版不建设跨文件事务数据库或崩溃自动续跑。此策略优先保留内容，但崩溃可能留下新旧两份或临时文件；重启后不自动删除来源不明的副本。

### 10.4 外部修改与取消

源指纹在检测、处理开始及提交前检查，并核对文件身份。仅比较时间戳和长度不足以保证内容没有变化。Windows 需配合适当共享模式/句柄约束；一次 hash 后立即按路径删除仍存在竞态，不能据此承诺阻止所有并发替换。

这一部分列为必须验证的工程边界：在无法可靠确认源身份或取得必要访问条件时拒绝提交，不用“重试强行覆盖”解决。普通图片已经完成的替换不回退；ZIP 以整包提交点决定是否已修改。

## 11 存储、安全与本地运行

通过 Tauri 应用配置目录定位 rules.json，不写入安装目录或依赖当前工作目录。文件包含 schemaVersion 和规则数组。保存由 Rust 串行执行并安全替换；解析失败提示错误，不用空规则静默覆盖损坏文件。

只有规则跨会话保存。任务清单、详细结果和文件内容不进入持久数据库。可以记录不含图片内容和默认完整路径的短诊断信息，但不把诊断日志做成任务历史。异常退出遗留临时文件的清理只能针对可证明归本应用所有的文件，不能递归清理用户目录。

前端仅加载本地打包资源，生产版禁止 CDN 脚本及任意远程导航。CSP、窗口 capabilities 和自定义命令参数校验共同约束权限；不赋予前端通用文件系统或 shell 执行权限。Tauri 权限配置并不替代自定义命令的业务鉴权和路径检查。[Tauri capabilities](https://v2.tauri.app/security/capabilities/)

文件名和路径按文本渲染，不作为 HTML；错误消息不拼接执行命令。图片处理不需要联网。若后续实现预览，只按 itemId 读取有大小限制的缩略图，不开放全盘 asset scope，也不让 WebView 直接读取任意路径。

## 12 Windows 交付与版本管理

推荐第一版使用 Windows x64 NSIS 安装包，优先验证 Windows 10 22H2 与 Windows 11。更早的 Windows 10、LTSC、ARM64、32 位是否列入正式支持矩阵，需要明确；这不是将 Windows 10 及以上目标改成已经验证的全版本承诺。

建议安装包内置 WebView2 离线安装器，保证缺少运行时的机器可离线安装，代价是安装包增大。如果接受首次安装联网，可以改用 bootstrapper；两者不影响安装后的离线图片处理能力。首版不同时维护多种安装器及固定运行时分发。[Tauri Windows 安装说明](https://v2.tauri.app/distribute/windows-installer/#webview2-installation-options)

锁定 Rust 工具链、Node/pnpm、Cargo.lock 与 pnpm-lock.yaml。构建应用本身需要的 SDK、工具链不要求最终用户安装。精确依赖版本在最小兼容性验证后记录，不将参考项目中的 Rust MSRV 直接复制过来。

保留 Windows 标准窗口行为；自定义标题栏如沿用原型，需要实现拖动、缩放、键盘操作和系统关闭流程。视觉上不依赖 Windows 11 专属效果才能正常显示。

## 13 验证设计与关键风险

| 验证层 | 必须覆盖 |
| --- | --- |
| 规则单测 | 大小边界、不限、格式顺序、JPEG 等价、尺寸精确匹配、比例取整、整数溢出 |
| 图片集成 | 真实 JPG/PNG/BMP、透明合成、损坏尾部、EXIF 方向、非标准色彩、超大尺寸、候选低于下限 |
| ZIP 集成 | 深层目录、中文名、重复/恶意路径、CRC 错误、非图片保留、压缩炸弹限制、临时包验证 |
| 提交故障注入 | 无权限、占用、磁盘不足、源文件变更、目标竞态、转换后旧文件无法删除 |
| 取消与状态 | 任务各阶段取消、关闭窗口、丢失 Channel、重复点击处理、ZIP 待提交与已提交区分 |
| React | 四步状态、规则修改后重检、确认取消、终态与错误显示、亮暗主题及键盘操作 |
| Windows 实机 | Win10/11、WebView2 缺失、离线安装、不同缩放比例、长路径、本地与映射盘区别 |

前端执行类型检查、构建与交互测试；Rust 执行 fmt、clippy 和业务/文件测试。端到端测试必须至少有 Windows 打包应用的冒烟验证，浏览器中的 mock 不能代替原生文件覆盖验证。Windows 10 测试不能仅由较新的 CI Windows 镜像代替。

需要先验证的高风险项为：源文件变化时的可靠拒绝、同路径替换、跨扩展名部分成功、ZIP 保留与校验、解码内存预算、特殊色彩处理。尚未执行这些实验，因此不承诺具体吞吐量、内存峰值或安装包大小。

## 14 待评审决策

| 决策 | 推荐方向 | 当前状态 |
| --- | --- | --- |
| 桌面架构 | Tauri 2 + React，Rust 为唯一处理核心 | 本文推荐 |
| 任务模型 | 一个活动批次，有限并发；CPU 处理 | 本文推荐 |
| 规则存储 | 版本化 JSON，不使用 SQLite | 本文推荐 |
| 发行目标 | x64 NSIS，Win10/11 验证，离线 WebView2 安装器 | 需纳入支持矩阵 |
| 大小单位 | 明确显示 KiB/MiB，内部存整数 bytes，避免 KB 含义不一致 | 产品口径待确认 |
| 比例取整 | 生成与判定共用一套整数像素算法，允许范围用样例明确 | 实现前确定 |
| 图片元数据 | 方向归一化；ICC、位深与 EXIF 保留策略由样本验证决定 | 实现前确定 |
| JPEG 质量、缩小下限 | 有限候选搜索；最低画质不得靠无限压缩突破 | 产品与样本共同确定 |
| ZIP 变体 | 普通未加密非分卷 ZIP；嵌套包原样保留 | 产品边界待确认 |
| 原型冲突 | 保留视觉，按 PRD 校正文案和行为 | 已识别，尚未修改 UI 文件 |

当前实现和验证以阶段实施计划、需求第 12 节及开发记录为准。
