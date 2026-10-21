# ImageTransformer

一款面向 Windows 的本地图片批量检测与处理工具。先设置图片规格，再检查哪些图片不符合要求，确认后自动完成缩放、压缩和格式转换。

适合报名照片整理、证件照规格检查，以及按统一尺寸、体积和格式要求处理一批图片。图片检测与处理均在本机完成，无需上传文件。

**Windows 10 及以上 · x64 · Rust + React + Tauri 2 · 浅色 / 深色主题**

## 能做什么

- **多种导入方式**：支持单张图片、文件夹和 ZIP 压缩包，自动遍历目录及压缩包中的图片。
- **自定义检测规则**：设置文件大小上下限、宽高比例或精确像素，以及一个或多个允许格式。
- **常用规格与规则复用**：内置一寸、二寸等规格，可自定义参数并保存规则。
- **清晰的检测结果**：查看图片路径、大小、尺寸、格式和不通过原因，支持搜索与筛选。
- **批量修正**：对不合格图片执行尺寸调整、压缩与格式转换，展示处理成功、跳过或无法达标的结果。

当前支持 **JPG / JPEG、PNG、BMP**。只保存检测规则，不保存任务历史。

## 安装

使用 [ImageTransformer v0.1.2 Windows x64 小体积安装包](release/ImageTransformer_0.1.2_x64-online-setup.exe)，按安装向导完成安装后启动。更新前请退出旧版。

安装包采用 WebView2 按需下载方式（downloadBootstrapper），不再内置完整的离线运行时安装器：

- 电脑已安装 WebView2 Runtime：直接复用已有运行时。
- 电脑未安装 WebView2 Runtime：安装过程中联网从微软下载安装；下载或运行时安装失败时，会提示并中止安装。
- 图片检测与处理仍在本机完成，不上传图片。联网需求仅涉及缺失运行时的安装。

同为 v0.1.2、Windows x64 NSIS 安装包，2026-10-22 实测：

| 安装方式 | 文件大小 | 本地安装包 |
| --- | ---: | --- |
| 原离线包（offlineInstaller） | 209.43 MiB（219,599,510 字节） | [离线包](release/ImageTransformer_0.1.2_x64-setup.exe) |
| 按需下载包（downloadBootstrapper） | **2.54 MiB（2,659,675 字节）** | [小体积安装包](release/ImageTransformer_0.1.2_x64-online-setup.exe) |

安装包减少 **206.89 MiB，约 98.79%**。原离线包保留，适合未预装运行时且不能联网的环境。此处比较的是安装包体积，不代表运行时内存或安装后的磁盘占用同比减少。

安装包保存在本地 release 目录，未纳入 Git；克隆源码后需自行构建或另行获取安装包。

## 四步使用

以下截图来自 v0.1.2 的实际界面组件，图片路径、文件数量和处理结果为演示数据。

### 1. 导入图片，设置规则

将文件夹、ZIP 或单张图片拖入窗口，也可以点击“浏览文件夹”或“选择单文件 / ZIP”。

选择常用规格或自定义宽高，设置文件大小范围与允许格式，再点击“开始检查”。大小范围的任意一端都可以不限；常用配置可通过“保存 / 管理规则”复用。

![导入与规则：选择来源、设置尺寸、大小范围和允许格式](docs/screenshots/ui-v0.1.2/light-1.png)

### 2. 查看检测结果

查看合格、不合格和无法读取的数量。清单展示每张图片的原始信息、目标规格和检测结论；可按状态筛选、搜索文件，并展开不通过原因。

确认需要处理的图片后，点击底部按钮进入处理确认页。**检测本身不会修改原文件。**

![检测结果：查看图片信息、筛选结果并展开不通过原因](docs/screenshots/ui-v0.1.2/light-2.png)

### 3. 确认处理方式

阅读覆盖写入、画面调整和格式转换说明，核对处理范围及跳过原因。勾选确认后，点击“开始批量处理”。

**处理成功后会覆盖原文件，没有内置撤销功能。** 比例不一致时使用拉伸，画面可能变形；需要转换格式时，默认使用允许格式列表中的第一种格式。透明图片转换为 JPEG / BMP 时使用白色背景。

![处理确认：核对覆盖范围、尺寸调整和格式转换规则](docs/screenshots/ui-v0.1.2/light-3.png)

### 4. 查看完成结果

查看成功、无法达标、跳过及异常的数量，展开完整记录了解每张图片的处理情况。未达标的图片不会覆盖原件；部分成功时会提示需要检查的新旧文件。

点击“完成并开始新任务”即可继续处理下一批图片。下图展示浅色主题，可通过窗口顶部随时切换浅色 / 深色主题。

![处理完成：浅色主题下的结果统计与处理记录](docs/screenshots/ui-v0.1.2/light-4.png)

## 处理规则

| 项目 | 行为 |
| --- | --- |
| 宽高比例 | 仅缩小、不放大；例如 1200×800 调整为 2:3 时输出 533×800。输出宽至少 295、高至少 413，不交换横竖，无法满足则跳过。 |
| 精确尺寸 | 支持缩小和放大；一寸预设 295×413，二寸预设 413×579。 |
| 文件大小 | 低于下限的图片整张跳过；尺寸与体积同时达标才写入。JPEG 最低质量 50，最多尝试 5 次候选编码。 |
| 图片格式 | 实际格式已被允许时保持不变；需要转换时使用允许格式列表中的第一种。 |
| 文件写入 | 先生成临时结果并复检，通过后替换；目标重名时跳过。格式转换后旧文件删除失败，会明确提示新旧文件并存。 |
| ZIP | 处理图片时保留压缩包内的非图片文件及空目录。 |

## 支持范围

不支持 RAR、WebP、GIF、TIFF、HEIC、动画 PNG、16 位 PNG、CMYK / 特殊位深 JPEG、嵌入 ICC 配置的图片，以及加密或分卷 ZIP。链接和重解析点不处理，特殊或不支持的文件会给出原因。

普通 EXIF 方向会应用到像素；重编码不保证保留 EXIF、ICC、DPI 等元数据。

<details>
<summary>资源限制与验证范围</summary>

- 单张图片：最多 128 MiB、2400 万像素。
- 每批任务：最多 20000 张图片。
- ZIP：最多 10000 条目，单条展开不超过 128 MiB，累计展开不超过 2 GiB。
- 超出限制时会说明原因，不继续处理该项。

目标平台为 Windows 10 及以上 x64。v0.1.1 已在 Windows 10 专业版 22H2 x64 验证真实应用流程；v0.1.2 已通过前端测试、界面截图检查和 Windows 打包；本分支的按需下载包另完成生产构建、NSIS 策略核对和体积测量，尚未在缺少 WebView2 的环境实测安装。安装包未签名，安装 / 卸载及 Windows 11 实机尚未验证。macOS 仅配置了原生标题栏和界面布局分支，尚未实机验证，也未提供 Mac 安装包。

详细结果见 [实测报告](docs/validation.md) 与 [界面验收记录](docs/ui-restoration.md)。

</details>

## 本地开发

需要 Node.js、pnpm、Rust MSVC 工具链、Visual Studio C++ 工具、Windows SDK 和 WebView2。

安装依赖并启动桌面开发环境：

~~~powershell
pnpm install --frozen-lockfile
pnpm tauri dev
~~~

按照 [项目开发规范](AGENTS.md)，仅在大模块完成或修改完成后集中测试；纯文档改动不运行应用测试。

~~~powershell
pnpm test
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
~~~

退出正在运行的本项目 EXE 后，构建 Windows x64 安装包：

~~~powershell
pnpm tauri build --target x86_64-pc-windows-msvc
~~~

安装包生成在 src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis 目录。已构建应用仅重新打包时，可运行：

~~~powershell
pnpm tauri bundle --target x86_64-pc-windows-msvc --bundles nsis --no-binary-patching
~~~

生成独立测试样本时必须指定不存在的新目录，工具会拒绝覆盖已有目录：

~~~powershell
cargo run --manifest-path src-tauri/Cargo.toml --example generate_samples -- .work/new-samples
~~~

## 项目文档

- [需求说明](docs/requirements.md)
- [接口与数据规格](docs/api-data-spec.md)
- [实施计划](docs/implementation-plan.md)
- [开发记录](docs/development-log.md)
- [实测报告](docs/validation.md)
- [界面原稿与实现对照](docs/ui-comparison.html)
- [界面验收记录](docs/ui-restoration.md)
