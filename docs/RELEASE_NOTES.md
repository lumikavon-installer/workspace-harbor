VS工作区 / Workspace Harbor 1.0.1

- 中文应用名称统一为「VS工作区」，覆盖应用侧栏、窗口标题、系统托盘提示和关于信息。
- 保持应用标识、安装目录和配置目录，升级后继续使用原有工作区。
- 新增 GitHub CI：Windows、Linux 和 macOS 上执行格式、版本、测试、前端构建及 Rust 检查。
- 版本标签触发 Windows x64 NSIS、Linux x64 deb/AppImage、macOS Apple Silicon/Intel DMG 打包，所有平台成功后发布完整 Release。
- 附带 SHA256SUMS.txt，便于核验下载文件。

选择适合系统的安装包。Windows 支持 English/简体中文安装界面；已有安装的静默升级使用 `/S /UPDATE`。

本次发行未配置 Windows 签名证书或 Apple 开发者签名/公证凭据，因此安装包不代表已经通过平台签名或公证。远程工作区需要用户自行配置对应 VS Code 扩展、SSH 主机或容器环境。
