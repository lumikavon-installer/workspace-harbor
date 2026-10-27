# VS工作区 / Workspace Harbor

本地优先的 VS Code 工作区管理桌面应用。支持文件夹、`.code-workspace`、Remote SSH、Dev Containers、WSL 和 tunnel URI，多级分组、标签、收藏、最近打开与模糊搜索。Tauri 2 + Rust + React + TypeScript，无账号，无遥测。

## 本地开发

环境：Node.js 24、Rust stable（至少 1.90）及 [Tauri 系统依赖](https://v2.tauri.app/start/prerequisites/)。Windows 需要 Visual Studio C++ Build Tools 和 WebView2；Linux 需要 WebKitGTK 4.1 和 AppIndicator；macOS 需要 Xcode command line tools。

```sh
npm ci
npm run tauri dev
```

仅浏览器预览：`npm run dev`。浏览器使用独立 localStorage，系统集成操作会明确提示需桌面应用，不会操作原生配置。

```sh
npm test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
npm run tauri build -- --bundles nsis
```

Windows 安装包位于 `src-tauri/target/release/bundle/nsis/`。macOS 使用 `--bundles dmg,app`，Linux 使用 `--bundles deb,appimage`。跨平台实际验证状态见 [docs/VERIFICATION.md](docs/VERIFICATION.md)。

## 使用

- 添加本地目录或工作区文件，或填写如 `vscode://vscode-remote/ssh-remote+my-server/home/me/app`、`vscode-remote://dev-container+<authority>/workspaces/app` 的 URI。远程端需要安装相应 VS Code 扩展并完成 SSH/容器配置；应用不存储 SSH 密码。
- 拖动工作区至分组，或编辑工作区所属分组。拖动分组或编辑其上级可调整层级。删除分组前确认：直接子分组和工作区移至上级，工作区不丢失。
- 工作区状态包括开发、维护和归档。列表每次启动默认只显示开发状态，可按状态筛选或选择全部状态，并与名称搜索、分组、标签、收藏及最近打开组合使用。行操作栏中，开发状态显示“维护”，维护状态显示“归档”；编辑工作区可直接选择任一状态或恢复开发。旧工作区自动作为开发状态读取，快速搜索仍覆盖所有状态。
- `Ctrl/Cmd+F` 打开快速搜索，搜索范围始终包含所有工作区；方向键选择、Enter 打开、Escape 关闭。`Ctrl/Cmd+K` 保留为搜索别名；`Ctrl/Cmd+N` 添加工作区。编辑或确认弹窗打开时不会覆盖当前表单。点击工作区行的名称、地址、备注或空白处即可打开，收藏、分组、标签和更多菜单独立响应。
- 只保留一个全局快捷键「切换主窗口显示」，默认 `Alt+W`：窗口显示时隐藏，隐藏时显示，最小化时恢复。设置中可自定义或留空禁用。升级将旧默认 `Ctrl/Cmd+Shift+H` 迁移到 `Alt+W`，保留自定义或禁用的主快捷键，移除旧全局搜索绑定。
- 默认关闭窗口时驻留托盘。托盘菜单包含显示、搜索、重新加载和退出。设置中可改为关闭即退出，或启用登录后静默启动。命令行 `--silent` 隐藏启动，`--search` 显示搜索，重复启动唤起现有实例。
- 中英语言、主题、快捷键和启动行为均需点击“保存更改”。快捷键冲突/自启动权限问题会显示系统提示。若系统设置未成功，修复权限后点击“从磁盘重新加载”重试。
- VS Code 常见安装位置会自动检测，无需加入 PATH。自定义路径需选择真实 VS Code 可执行文件，Windows 不接受 `.cmd`/`.bat`。存在可靠完整地址匹配时激活原生窗口，其余情况让 VS Code CLI 按地址识别现有工作区。未使用 `--new-window`。只有文件夹名的窗口标题不足以证明路径相同。

## 数据与恢复

配置存储在 Tauri `app_config_dir()/config.json`，设置页显示实际路径。Windows 通常为 `%APPDATA%\com.workspaceharbor.desktop\config.json`；macOS 为 `~/Library/Application Support/com.workspaceharbor.desktop/`；Linux 为 `$XDG_CONFIG_HOME/com.workspaceharbor.desktop/`（默认 `~/.config/`）。

同目录临时文件同步后原子替换；上一个有效配置保存为 `config.json.bak`。损坏配置隔离为 `config.corrupt-<uuid>.json`，恢复有效备份或新建空列表，并显示提示。新版本 schema 或读取权限问题会进入只读状态，不覆盖原文件。兼容缺少版本号的 v0 格式。导入替换配置前有确认与备份，导出会通过原生保存对话框选择 JSON 位置。卸载默认保留用户配置，移除本应用自启动项。

日志由 Tauri 写入系统推荐日志目录，单文件约 1 MB，最多保留三份；不输出工作区备注。日志可能包含 CLI 错误信息，分享前检查个人路径。

## 项目结构

`src/`：类型、字典、数据操作、界面与表单；`src-tauri/src/`：校验、存储、VS Code 与生命周期；`docs/PLAN.md`：需求、原型和 Story；`.github/workflows/release.yml`：三平台 tag 构建与草稿 Release。

## Release

见 [docs/RELEASE.md](docs/RELEASE.md)。当前版本 `1.1.0`，中文名称「VS工作区」，英文名称 Workspace Harbor。应用标识 `com.workspaceharbor.desktop` 和安装包产品名保持稳定，已有配置可继续使用。当前采用下载安装包升级；不启用缺少公钥/服务地址的自动更新器。

## License

MIT，见 [LICENSE](LICENSE)。
