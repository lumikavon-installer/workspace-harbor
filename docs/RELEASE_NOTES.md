VS工作区 / Workspace Harbor 1.1.2

- 修复 macOS 浏览器和终端模块的编译检查问题，恢复 Apple Silicon 和 Intel 安装包构建。

- 工作区可保存 HTTPS 地址并在浏览器中打开。支持从工作区打开本地终端，以及定位到 SSH、WSL 或具名 Dev Container 中的目录。
- 新增命令面板、列表和网格视图、批量选择与删除、右键菜单及按打开次数排序的排行榜。自定义标题栏会保留窗口大小、位置和最大化状态。
- 新增工作区助手，可使用已配置的 OpenAI 兼容服务协助整理工作区、分组和标签。发送消息时会将聊天内容和工作区上下文发送到配置的服务。
- 应用运行时，可使用 `vs-workspace-cli` 从本机命令行查询、打开和管理工作区。
- 设置可查看 AI Config Manager 中的配置同步状态，并调整是否参与同步、是否参与自动同步或立即同步。同步仓库与计划由 AI Config Manager 管理。

提供 Windows x64 NSIS、Linux x64 deb/AppImage、macOS Apple Silicon/Intel DMG。可使用 `SHA256SUMS.txt` 校验下载文件。

Windows NSIS 面向整机安装，需要管理员权限。远程工作区仍需配置相应 VS Code 扩展、SSH 主机或容器环境。
