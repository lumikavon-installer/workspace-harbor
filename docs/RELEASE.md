# 构建、安装与发布

## 版本与标签

同步修改 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` 和界面版本文本，重新生成 npm/Cargo 锁文件。应用标识应跨升级保持 `com.workspaceharbor.desktop`。

配置真实远端并登录：`git remote add origin <repository-url>`；按使用的 Git HTTPS/SSH 方式配置凭据。提交完整源码后运行 `npm run release:tag`。脚本检查版本一致、工作树干净、分支和 origin；创建 `v<version>` annotated tag，并原子推送分支和 tag。如果同名本地标签已指向当前提交，会复用标签以支持重试；指向其他提交则拒绝。推送失败会真实报错；本地标签保留以便核查和重试，不伪造发布成功。

推送 tag 触发 GitHub Actions：测试、前端构建、Rust 静态检查和编译，构建 Windows NSIS、Linux deb/AppImage、macOS Intel/Apple Silicon，上传至同一草稿 Release。可手动触发仅构建产物。草稿确认产物和签名后再发布。

## 签名与更新

macOS 正式分发应配置 `APPLE_CERTIFICATE`（base64 p12）、`APPLE_CERTIFICATE_PASSWORD`、`APPLE_SIGNING_IDENTITY`、`APPLE_ID`、`APPLE_PASSWORD`、`APPLE_TEAM_ID`。未配置时构建结果不可视为已 notarize。Windows 本地包未签名；组织正式发布需在 Windows 构建环境配置证书和 Tauri `bundle.windows.signCommand`（如 Azure Trusted Signing 或 signtool），私钥放秘密管理服务，不提交到 Git。

目前提供按版本下载安装包升级；不启用 Tauri 自动更新器，避免虚构公钥、更新 URL 或签名产物。将来启用时需配置真实 HTTPS endpoint、updater 公钥和 CI `TAURI_SIGNING_PRIVATE_KEY`，并开启 `createUpdaterArtifacts`；需要同时更新平台 manifest 和 Release 产物。

## Windows 安装与升级

`npm run tauri build -- --bundles nsis`。NSIS 提供 English/简体中文选择，当前用户安装无需管理员权限。安装目录与用户配置分离。升级保持标识和应用数据位置；卸载保留工作区配置，并通过 hook 删除本应用 Run 注册项。再次安装可恢复已有配置。

本地实际安装验证可通过 `installer.exe /S /D=<absolute-directory>` 静默初装（`/D` 必须最后）。已有版本的静默升级使用 `installer.exe /S /UPDATE`，否则默认重装选项可能使安装退出码为 2。交互安装时显示语言选择器。验证语言、快捷键、关闭托盘、单实例、`--silent`、持久化、本地和远程打开请求。真实 SSH 连接、容器附加及开机登录需要对应系统资源，不将 CLI 接受请求等同于远端连接成功。
