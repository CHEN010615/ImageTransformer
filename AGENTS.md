# ImageTransformer 项目开发规范

## 工作范围与依据

- 在当前项目目录开发。技术栈采用 Rust + React，通过 Tauri 构建 Windows 桌面应用。
- 按用户最近确认的需求执行；已有文档与新决定冲突时，先同步文档，再实现相关行为。需求文档第 12 节记录已确定的最终边界。
- 实际开发前制定阶段实施计划，明确模块交付物、依赖、验收范围和测试时点。用户已授权在当前目录初始化 Git 和工程，并在需求收口后按阶段连续执行，不重复询问是否开始。
- 不新增 RAR、WebP、TIFF、裁剪、GPU 加速、任务历史或云端功能。UI 沿用已有视觉，删除超出需求的文案和控件。

## 测试执行时机

用户要求：开发过程中的测试仅在完成大模块的功能实现或修改时执行。

- 开始工作时先明确本次大模块及完成标准。初始模块边界为：基础工程与桌面壳、规则与检测、图片处理、ZIP 与文件提交、UI 集成、打包交付；具体拆分以阶段计划为准。
- 模块内部可以编写或调整测试，但不逐个函数、逐个文件、逐次小改运行测试，不采用要求每次小改都运行的红绿测试循环。
- 模块功能实现或本轮模块修改完成后，集中运行与该模块相关的测试、类型检查和构建验证。纯文案或文档改动不运行应用测试。
- 模块验收发现失败时，完成相关修正后重跑受影响的检查；通过后不因没有新变化而重复执行同一套测试。
- 不用“冒烟”“快速检查”等名义绕过该约定，对同一未完成模块频繁运行验证。必要的源码阅读、版本查询和错误输出查看不属于测试执行。
- 没有运行的测试明确标记为未执行，不能将文档样例检查、依赖安装成功或编译通过说成功能测试通过。
- 最终交付阶段集中进行跨模块回归、Windows 打包验证和空闲内存测量。

## 处理与资源约束

- JPEG 编码质量不得低于 50；最大尝试次数为 5。候选尝试应有明确计数，禁止在缩放循环内无界重置预算；具体分配写入实施计划。
- 比例模式始终限制在原图边界内，只缩小、不放大；固定下限为宽≥295、高≥413，不允许横竖交换。无法满足时跳过；固定尺寸模式不套用这个下限。
- 特殊或不支持的图片/压缩包不尝试兼容修复，展示“文件无法处理”及简短原因。
- 用户确认后才覆盖原文件。保留“临时结果生成、复检、成功后替换”的基本写入流程，失败不得先删除原件；不额外建设备份、撤销或崩溃恢复系统。
- 第一版暂不开展外部并发修改、断电、不同存储介质等扩展场景的专项验证，不因此宣称已覆盖这些场景。
- 无检测或处理任务时，不保留解码缓冲、工作队列和不再使用的临时对象，不安排无必要的周期轮询；规则和页面状态可按实际需要保留。
- 内存评估记录整个应用进程树（含 WebView2）的实际占用，分别记录启动后空闲和任务结束释放后的结果，不只看 Rust 主进程。
- 交付目标：Windows 10 及以上、x64、EXE 安装包。不得把当前开发机运行成功等同于所有目标 Windows 版本均已验证。

<!-- CODEGRAPH_START -->
## CodeGraph

In repositories indexed by CodeGraph (a `.codegraph/` directory exists at the repo root), reach for it BEFORE grep/find or reading files when you need to understand or locate code:

- **MCP tool** (when available): `codegraph_explore` answers most code questions in one call — the relevant symbols' verbatim source plus the call paths between them, including dynamic-dispatch hops grep can't follow. Name a file or symbol in the query to read its current line-numbered source. If it's listed but deferred, load it by name via tool search.
- **Shell** (always works): `codegraph explore "<symbol names or question>"` prints the same output.

If there is no `.codegraph/` directory, skip CodeGraph entirely — indexing is the user's decision.
<!-- CODEGRAPH_END -->

## UI 还原与验收

- UI 以 design/stitch/3808869450342199853 中用户指定的深浅两套 8 页为视觉依据。用户要求 90% 视觉还原，并已确认允许既定功能、文案和数据差异；不以每页完整截图 SSIM ≥ 0.90 作为硬性要求。
- 页面重排须在模块完成后生成统一视口截图，逐页对照布局、字体、色彩、图标、控件状态和留白；不能只凭能运行判断 UI 完成。
- 布局交并比和 SSIM 分开报告，不将主要面板的几何重合度冒充整体视觉相似度。不得修改原始设计截图或向生产代码加入假数据来抬高指标。
- 保留真实错误、空状态、处理策略和数据安全提示；不能为了贴合原稿隐藏失败原因。视觉改动后的规则编辑、确认门槛、结果展开和新批次流程需要一并回归。