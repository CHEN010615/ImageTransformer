# ImageTransformer

Windows 10 及以上 x64 的本地图片批量检测与处理工具。使用 Rust + React + Tauri 2。

## 使用

安装包：[ImageTransformer 0.1.2 x64](Z:/project/ImageTransformer/release/ImageTransformer_0.1.2_x64-setup.exe)（约 209.43 MiB，包含 WebView2 离线安装组件）。

1. 选择或拖入一张图片、目录或普通 ZIP。
2. 设置大小范围、宽高比例 / 精确像素、允许格式；可保存规则。
3. 开始检测，查看所有不通过原因。
4. 点击处理不合格图片，勾选覆盖、拉伸、默认格式提示后执行。

支持 JPG/JPEG、PNG、BMP。目录递归扫描，ZIP 保留非图片内容及空目录。只保存规则，不保存任务历史。

- 比例模式仅缩小；1200×800 → 2:3 为 533×800。宽至少 295、高至少 413，不能交换，无法满足时跳过。
- 精确像素模式允许放大；一寸 295×413、二寸 413×579。
- 低于文件大小下限的图片整张跳过。尺寸与体积同时达标才写入；JPEG 最低质量 50，最多 5 次候选编码。
- 已允许的实际格式保持不变；需要转换时使用第一种允许格式。透明转 JPEG/BMP 使用白底。
- 覆盖前生成临时结果并复检；目标重名时跳过，未达标不覆盖。转换后旧文件删除失败会明确显示“新旧文件并存”。

## UI 还原

深浅两套共 8 页以用户指定的 Stitch 稿为基础。v0.1.2 按最新反馈调整平台顶部栏、移除导入页步骤标签、增强暗色完成卡片绿色渐变，并将确认页锁图标改为原稿绿色。验收允许既定功能、文案和真实数据差异；旧版布局指标保留在历史报告中，不代替本次视觉检查。

[八页并排 / 叠加对照](Z:/project/ImageTransformer/docs/ui-comparison.html) · [视觉及真实桌面验收记录](Z:/project/ImageTransformer/docs/ui-restoration.md)

## 第一版边界

不支持 RAR、WebP、GIF、TIFF、HEIC、动画 PNG、16 位 PNG、CMYK/特殊位深 JPEG、嵌入 ICC 配置、加密或分卷 ZIP。链接/重解析点不处理。普通 EXIF 方向会应用到像素；重编码不保证保留 EXIF、ICC、DPI 等元数据。

为控制资源：单图不超过 128 MiB / 2400 万像素；ZIP 最多 10000 条、单条展开不超过 128 MiB、累计展开不超过 2 GiB；每批最多 20000 张图片。超限会说明原因。

安装包未进行代码签名。此前在 Windows 10 专业版 22H2 x64（19045）验证了 v0.1.1 生成的应用；v0.1.2 的前端、截图及打包验证见验收记录。未执行安装/卸载回归和 Windows 11 实机验证。并发外部修改、断电及不同介质专项测试按约定暂不开展。

## 开发

需要 Node.js/pnpm、Rust MSVC、Visual Studio C++ 工具、Windows SDK、WebView2。

```powershell
pnpm install --frozen-lockfile
pnpm tauri dev
```

按 [AGENTS.md](Z:/project/ImageTransformer/AGENTS.md) 的要求，只在大模块完成或修改完成后集中测试：

```powershell
pnpm test
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

打包前退出正在运行的本项目 EXE，以免安装器读取文件时发生占用冲突：

```powershell
pnpm tauri build --target x86_64-pc-windows-msvc
```

已构建的应用只重新打包时：

```powershell
pnpm tauri bundle --target x86_64-pc-windows-msvc --bundles nsis --no-binary-patching
```

生成测试样本（必须使用不存在的新目录，拒绝覆盖）：

```powershell
cargo run --manifest-path src-tauri/Cargo.toml --example generate_samples -- .work/new-samples
```

[需求定稿](Z:/project/ImageTransformer/docs/requirements.md) · [实施计划](Z:/project/ImageTransformer/docs/implementation-plan.md) · [实测报告](Z:/project/ImageTransformer/docs/validation.md) · [开发记录](Z:/project/ImageTransformer/docs/development-log.md)

![处理完成页（v0.1.2 测试数据截图）](Z:/project/ImageTransformer/docs/screenshots/ui-v0.1.2/dark-4.png)
