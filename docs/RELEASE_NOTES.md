VS工作区 / Workspace Harbor 1.0.2

- 全局快捷键只保留「切换主窗口显示」，默认 Alt+W，支持隐藏、显示和恢复最小化窗口，可自定义或禁用。
- 应用内 Ctrl/Cmd+F 快速搜索所有工作区，Ctrl/Cmd+N 添加工作区；Ctrl/Cmd+K 保留为搜索别名。
- 点击工作区行的名称、地址、备注、图标或空白即可通过 VS Code 打开；收藏、分组、标签和菜单操作保持独立，拖动不会误打开。
- 升级时旧默认主快捷键迁移至 Alt+W，自定义及禁用设置保留，移除旧全局搜索快捷键。
- 配置结构升级为 v2，兼容读取旧配置和备份。升级后请使用新版应用编辑 v2 配置。
- 安装包名称与 SHA256SUMS.txt 保持一致，可直接核验下载文件。

提供 Windows x64 NSIS、Linux x64 deb/AppImage、macOS Apple Silicon/Intel DMG。Windows 静默升级使用 `/S /UPDATE`。

本次发行未配置 Windows 正式签名证书或 Apple 公证凭据。远程工作区仍需配置相应 VS Code 扩展、SSH 主机或容器环境。
