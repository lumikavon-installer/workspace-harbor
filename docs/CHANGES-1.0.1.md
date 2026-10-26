# 1.0.1 验收

- 中文应用名改为「VS工作区」：应用侧栏、页面标题、原生窗口标题、托盘提示、关于文本及 README。
- 英文名与应用标识保持一致，旧配置和安装路径无需迁移；版本统一为 1.0.1。
- npm 锁文件、Cargo 锁文件、Tauri 配置与 tag 的一致性由专用脚本校验；关于页面从 package.json 读取版本。
- 新增分支/PR CI 和四个平台的 tag Release，全部打包成功后才正式发布，并附 SHA256SUMS.txt。
- 验证：前端构建、4 项前端测试、6 项 Rust 测试、严格 Clippy、格式检查和依赖审计。
- Windows NSIS 1.0.1 构建及实际升级安装成功（退出码 0），配置保留，安装版原生窗口标题已改为「VS工作区」。GitHub Actions YAML 通过 actionlint 校验。

GitHub Actions 和 Release 的最终状态以仓库的运行记录及 Release 页面为准。本机 Windows 验证记录见 VERIFICATION.md；远端构建成功不等于各平台全部桌面功能完成实机验证。

## 云端发布验证

2026-10-26：Windows、Linux、macOS CI 全部通过；Release 四个构建任务及独立发布任务全部成功。[v1.0.1](https://github.com/lumikavon/vs-workspace/releases/tag/v1.0.1) 已正式发布 Windows x64 NSIS、Linux x64 deb/AppImage、macOS Apple Silicon/Intel DMG 和 SHA256SUMS.txt。

发布后下载核验发现 GitHub 将资产名空格替换为点，校验文件最初仍使用空格。已按实际下载名重新生成校验文件，并在后续收集脚本中提前规范化名称，校验脚本同时拒绝含空格的安装包名。安装包内容和已发布版本标签保持原样。
