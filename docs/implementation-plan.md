# ImageTransformer V1 阶段实施计划

日期：2026-10-18

**Goal:** 交付本地运行、先检测后确认覆盖的 Windows x64 图片批处理桌面应用和 EXE 安装包。

**Architecture:** React 负责四步 UI，Tauri 命令连接单进程 Rust 处理核心。每次一个批次，先以单个图片工作项顺序处理控制内存；结果分页、Channel 通知，空闲无任务轮询。

**Tech Stack:** Tauri 2、React、TypeScript、Vite、Rust、image、zip、serde、tempfile。

**Spec:** [需求最终边界](Z:/project/ImageTransformer/docs/requirements.md:234)、[接口规格](Z:/project/ImageTransformer/docs/api-data-spec.md)、[开发规范](Z:/project/ImageTransformer/AGENTS.md)。

执行方式：当前目录、当前会话逐模块连续实施（executing-plans）；用户已明确需求收口后直接执行。测试频率按用户规范覆盖通用技能中的逐步红绿循环。先编写相应测试，完成整个模块后集中运行；无中间批准停点。

## Global Constraints

- JPG/JPEG、PNG、BMP；文件、目录和普通 ZIP；特殊文件提示无法处理。
- JPEG 质量不得低于 50，单图最多 5 次编码候选；候选复检全部通过才提交。
- 比例模式只缩小、不放大，固定宽≥295、高≥413；无法满足时跳过。exact 模式精确尺寸，可放大。
- 小于文件体积下限整张跳过；允许格式保持，转换才选择列表第一项；透明转 JPEG/BMP 使用白底。
- 只保存规则；用户确认后覆盖，失败保留原件；不增加备份、云端和任务历史。
- Windows 10+ x64；NSIS EXE；原型视觉保留，删掉超范围控件/文案，生产版无远程字体/CDN。
- 单图输入最多 128 MiB、24 百万像素，解码器分配上限 256 MiB；每个 ZIP 最多 10,000 条、单条展开 128 MiB、累计展开 2 GiB；扫描最多 20,000 张结果、来源异常最多 1,000 条。超限明确返回原因，均为保守工程初值。
- 工作缓冲随每项释放；已结束任务仅保留有界元信息供结果页。开始新任务/关闭窗口释放结果。

## Review Focus

- 1200×800→2:3 必须 533×800；400×300→4:3 跳过，不能把 295/413 交换（阶段 2/3）。
- 透明 PNG 转 JPEG 白色合成；PNG 原有透明度保留（阶段 3）。
- 目标已存在或新旧格式文件同时出现时不能误报成功；提交失败不删原件（阶段 4）。
- ZIP 保存失败/取消不能把包内候选计为 succeeded，其他文件和空目录不遗漏（阶段 4）。
- Channel 消息早于响应、重复确认、结束后旧消息和取消竞争不能产生第二轮覆盖（阶段 5）。

## 阶段 1：最小工程与桌面壳

文件：package.json、pnpm-lock.yaml、tsconfig.json、vite.config.ts、src/main.tsx、src/App.tsx、src/styles.css、src-tauri/Cargo.toml、src-tauri/tauri.conf.json、src-tauri/src/lib.rs、src-tauri/src/main.rs、README.md、.gitignore。

产出：Git 仓库、React 壳、Tauri 主窗口、严格 CSP 和本地样式；依赖固定。保留 Windows 标准标题栏。图标使用项目内 SVG 设计稿经图标工具生成。

- [x] 初始化 Git 与必要配置，安装锁定依赖。
- [x] 构建四步页面外壳，挂接 Rust 命令入口。
- [x] 模块完成后 `pnpm build`；原生编译与阶段 2 核心集中验收，避免对占位入口重复编译。

## 阶段 2：规则、检测与数据契约

文件：src-tauri/src/model.rs、rules.rs、presets.rs、scan.rs、jobs.rs；src/lib/contracts.ts、api.ts；src-tauri/tests/core.rs。

接口：RuleSet、ImageRecord、JobSnapshot、ProcessingPlan 对齐接口规格。rules::validate/inspect 为扫描与输出复检共用。scan 以回调逐项发布有界元信息，不保留解码图。presets 串行写入版本化 rules.json。

- [x] 实现规则验证/归一、全部失败原因、固定模式和比例模式下限。
- [x] 实现规则 CRUD、目录/文件/ZIP 检测、特殊变体拒绝、EXIF 显示方向和大小限制。
- [x] 写入可再生测试样本生成器：JPG、PNG、BMP、透明 PNG、损坏文件、目录与 ZIP；不使用用户图片测试。
- [x] 模块完成后集中 `cargo test`：大小边界/不限、格式顺序、比例下限、规则持久化、真实图片扫描。

## 阶段 3：图片自动修正

文件：src-tauri/src/imaging.rs；扩充 core.rs。

接口：imaging::candidate(input, rule, cancelled) 返回复检达标的候选或结构化跳过/无法达标原因；输入始终来自原图，不链式重编码。

策略：JPEG exact 模式候选质量依次 100、85、70、60、50。ratio 模式先在原边界内求比例尺寸，尝试 100、75、50，若仍超上限，剩余两次使用质量 50 并依据实际体积按平方根估算缩小，且不低于 295×413。PNG/BMP 保持无损编码，exact 无效时不空转重试；ratio 在最多五次内逐步缩小。任何候选低于字节下限或无法同时达标均不提交。

- [x] 实现方向归一、拉伸/缩小、白底合成、有限候选与完整复检。
- [x] 模块完成后集中验证五次预算、最低质量、固定尺寸不偷缩、比值取整、低于体积下限跳过和白底。

## 阶段 4：基本安全写入与 ZIP

文件：src-tauri/src/commit.rs、archive.rs；src-tauri/tests/files.rs。

接口：commit 接收同目录 tempfile 与目标，返回原件保持/替换/跨后缀部分成功等真实结果。archive 从原包流式构建候选包，验证后整包替换；按原条目索引关联，不依赖名称唯一定位。

- [x] 实现同目录暂存、flush/sync、复检后替换、转换目标不覆盖已有文件。
- [x] 实现 ZIP 目录/原样条目保留、路径检查、CRC 验证、统一提交点与取消检查。
- [x] 模块完成后只用临时样本集中验证：未达标原件哈希不变、重名保留、转换成功、ZIP 非图片保留、取消前不写回。
- [x] 外部并发修改、断电、网络盘等专项实验本轮不执行，不对这些场景作保证。

## 阶段 5：四步 UI 与 IPC 集成

文件：src/App.tsx、src/features/RuleEditor.tsx、ResultTable.tsx、src/lib/api.ts、contracts.ts、src/styles.css；src/lib/*.test.ts；src-tauri/src/commands.rs、jobs.rs。

接口：实现规格中的 14 个命令、Channel 进度、get_current_job 恢复、有界分页、单次计划消费及协作取消。业务组件不直接访问文件。

- [x] 导入/拖放、规则保存编辑删除、多格式顺序、检测列表及筛选分页。
- [x] 确认显示覆盖/拉伸/第一种格式/白底；明确点击后才能启动处理。
- [x] 完成状态区分成功、跳过、无法达标、失败、取消和新旧并存；关闭活动窗口先取消等待。
- [x] 清除 WebP/TIFF、智能裁剪、GPU 和假版本文案；字体/图标本地化，浅深主题、键盘焦点、减少动画偏好。
- [x] 模块完成后集中类型检查、前端测试、核心任务状态测试和打包应用冒烟。

## 阶段 6：EXE 交付与最终回归

文件：src-tauri/tauri.conf.json、README.md、docs/development-log.md。

- [x] 固定 x86_64-pc-windows-msvc 构建，生成 NSIS EXE；按可用官方资源打包 WebView2 离线安装器。
- [x] 最终集中 `pnpm test`、`pnpm build`、`cargo test`、fmt/clippy 与 `pnpm tauri build`；不安装或覆盖用户图片。
- [x] 启动生成的桌面程序，检查窗口；测启动空闲与任务结束后整个进程树内存，记录机器、计量口径和实际值。
- [x] 记录尚未实测的 Windows 版本及不能声称已覆盖的异常场景，交付安装包路径与可复现命令。

## 验证参考

原生 Channel 与 Windows 安装器配置以 [Tauri Channel 文档](https://v2.tauri.app/develop/calling-frontend/#channels)、[Windows 安装器文档](https://v2.tauri.app/distribute/windows-installer/)为准。库 API 以实际锁定依赖源码为准，不凭旧版本猜测。

执行结果：阶段 1～6 已完成；验收证据、实际环境和未验证边界见 docs/validation.md。安装/卸载、系统文件选择器和物理拖放未做真实操作回归，未将其计为通过。

## 阶段 7：按既定 Stitch 稿还原 UI

- [x] 逐页读取深浅两套 8 张原稿，提取布局、色彩、字体、图标和控件状态。
- [x] 重做公共桌面壳与导入、检测、确认、完成四页，保留真实业务与需求边界。
- [x] 模块完成后集中执行测试、构建、截图对照及最小窗口检查；发现差异后按批次修正。
- [x] 独立审查并修复规则弹窗反馈、部分成功错误展示。
- [x] 用户确认验收允许既定功能、文案和数据差异；布局与像素指标不混用。
- [x] 验证最终 release EXE 的实际业务流程，交付 v0.1.1 x64 EXE、八页对照和验收记录。
## 阶段 8：四项 UI 反馈修正

- 平台标题栏：macOS 原生按钮及左侧占位；Windows 标题靠左，右侧使用 Windows 风格窗口按钮。
- 补强暗色完成卡片绿色渐变，移除导入页步骤标签，按原稿设置确认页锁图标色值。
- 四项组成一个修改批次，完成后集中运行前端测试、构建、深浅截图及两种平台布局检查；生成新的 Windows 安装包。macOS 原生按钮仍需 Mac 实机验收。

阶段 8 已完成：四项修正、前端回归、深浅截图与平台布局检查、Windows x64 安装包构建通过。Mac 原生按钮仍待实机验证。

## 阶段 9：WebView2 安装包精简（2026-10-22）

- 分支 build/webview2-download-bootstrapper，仅将 offlineInstaller 改为 downloadBootstrapper，保留版本号和业务代码。
- 保留原离线安装包；配置修改完成后集中执行 Windows x64 构建，核对生成的 NSIS 安装策略并测量新旧包体积、SHA-256。
- 更新 README 的下载路径、实际体积及缺少 WebView2 时需要联网的说明，提交并推送新分支。

阶段 9 已完成：Windows x64 生产构建、生成安装策略核对和体积测量通过；安装包由 209.43 MiB 降至 2.54 MiB，减少 98.79%。README 已同步；原离线包保留。缺少 WebView2 环境的联网安装及安装 / 卸载未实测。
