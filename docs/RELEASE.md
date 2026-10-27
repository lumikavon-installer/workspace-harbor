# 构建、安装与发布

## 版本与标签

同步修改 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`，重新生成 npm/Cargo 锁文件，并更新 `docs/RELEASE_NOTES.md`。界面版本从 package.json 读取。`npm run version:check` 同时校验应用与锁文件版本，tag 构建还会检查标签匹配。应用标识跨升级保持 `com.workspaceharbor.desktop`。

配置真实远端并登录：`git remote add origin <repository-url>`；按使用的 Git HTTPS/SSH 方式配置凭据。提交完整源码后运行 `npm run release:tag`。脚本检查版本一致、工作树干净、分支和 origin；创建 `v<version>` annotated tag，并原子推送分支和 tag。如果同名本地标签已指向当前提交，会复用标签以支持重试；指向其他提交则拒绝。推送失败会真实报错；本地标签保留以便核查和重试，不伪造发布成功。

仓库为 `https://github.com/lumikavon/vs-workspace`。`main` 推送与 PR 触发 CI，在 Windows、Linux、macOS 校验格式、版本、测试、前端构建及 Rust 静态检查。

推送 `v<version>` tag 触发 Release：四个并行任务构建 Windows x64 NSIS、Linux x64 deb/AppImage、macOS Intel/Apple Silicon DMG，收集安装包并上传 Actions artifacts。全部成功后，独立发布任务校验五种产物齐全、生成 SHA256SUMS.txt，创建草稿、上传并发布正式 Release。任意平台失败均不会发布不完整版本；修复后可重新运行失败任务。手动选择分支触发只构建产物，选择版本标签触发也会发布。

构建任务仅有 `contents: read`，独立发布任务才有 `contents: write`，通过自动生成的 `GITHUB_TOKEN` 发布，无需在仓库保存个人访问令牌。未配置平台签名时照常生成安装包，发行说明会明确未签名/未公证状态。

## 签名与更新

macOS 正式分发应配置 `APPLE_CERTIFICATE`（base64 p12）、`APPLE_CERTIFICATE_PASSWORD`、`APPLE_SIGNING_IDENTITY`、`APPLE_ID`、`APPLE_PASSWORD`、`APPLE_TEAM_ID`。未配置时构建结果不可视为已 notarize。Windows 本地包未签名；组织正式发布需在 Windows 构建环境配置证书和 Tauri `bundle.windows.signCommand`（如 Azure Trusted Signing 或 signtool），私钥放秘密管理服务，不提交到 Git。

目前提供按版本下载安装包升级；不启用 Tauri 自动更新器，避免虚构公钥、更新 URL 或签名产物。将来启用时需配置真实 HTTPS endpoint、updater 公钥和 CI `TAURI_SIGNING_PRIVATE_KEY`，并开启 `createUpdaterArtifacts`；需要同时更新平台 manifest 和 Release 产物。

1.0.2 使用 v2 配置结构：读取 v0/v1 配置时移除全局搜索绑定，将旧默认主窗口快捷键迁移到 `Alt+W`，保留自定义及禁用设置。第一次保存或打开工作区后写入 v2，旧应用会显示版本不兼容并进入只读模式；如需降级应先导出备份并使用旧版本兼容的配置。

1.1.0 使用 v3 配置结构，新增工作区 `status`（`development`、`maintenance`、`archived`）。读取 v0/v1/v2 配置时，缺少状态的工作区默认为开发；v2 已保存的快捷键不会再次迁移。首次保存或打开工作区后写入 v3，防止旧应用保存时丢失状态。升级前可导出备份，降级需恢复旧版本兼容的配置。状态随配置保存、备份、导入和导出，列表状态筛选仅在当前会话中保留，启动默认为开发。

## Windows 安装与升级

`npm run tauri build -- --bundles nsis`。NSIS 提供 English/简体中文选择，当前用户安装无需管理员权限。安装目录与用户配置分离。升级保持标识和应用数据位置；卸载保留工作区配置，并通过 hook 删除本应用 Run 注册项。再次安装可恢复已有配置。

本地实际安装验证可通过 `installer.exe /S /D=<absolute-directory>` 静默初装（`/D` 必须最后）。已有版本的静默升级使用 `installer.exe /S /UPDATE`，否则默认重装选项可能使安装退出码为 2。交互安装时显示语言选择器。验证语言、快捷键、关闭托盘、单实例、`--silent`、持久化、本地和远程打开请求。真实 SSH 连接、容器附加及开机登录需要对应系统资源，不将 CLI 接受请求等同于远端连接成功。
