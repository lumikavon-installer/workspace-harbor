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
- 也可以添加 `https://` 网页工作区，点击后用浏览器打开。默认优先使用 Google Chrome，未安装时回退到系统默认浏览器；设置页可选择其他浏览器可执行文件。
- 工作区行和更多菜单提供“在终端中打开”：本地目录、`.code-workspace`、SSH、WSL 和具名 Dev Container 会打开对应终端并定位到工作目录；浏览器工作区不显示该操作。
- 列表工具栏的“选择”进入多选模式，可全选当前筛选结果并批量删除；删除只移除库内记录，不会删除磁盘文件。
- 窗口使用自定义标题栏，可拖动、最小化、最大化、还原和关闭；关闭按钮沿用“关闭到托盘”设置。窗口大小、位置和最大化状态保存在本机，启动时恢复；断开原显示器时由系统选择位置。WebView 默认右键菜单已禁用。
- 拖动工作区至分组，或编辑工作区所属分组。拖动分组或编辑其上级可调整层级。删除分组前确认：直接子分组和工作区移至上级，工作区不丢失。
- 工作区状态包括开发、维护和归档。列表每次启动默认只显示开发状态，可按状态筛选或选择全部状态，并与名称搜索、分组、标签、收藏及最近打开组合使用。行操作栏中，开发状态显示“维护”，维护状态显示“归档”；编辑工作区可直接选择任一状态或恢复开发。旧工作区自动作为开发状态读取，快速搜索仍覆盖所有状态。
- `Ctrl/Cmd+F` 打开快速搜索，搜索范围始终包含所有工作区；方向键选择、Enter 打开、Escape 关闭。`Ctrl/Cmd+K` 保留为搜索别名；`Ctrl/Cmd+P` 打开快捷菜单，可运行命令或跳转到工作区；`Ctrl/Cmd+I` 打开工作区助手；`Ctrl/Cmd+N` 添加工作区。编辑或确认弹窗打开时不会覆盖当前表单。点击工作区行的名称、地址、备注或空白处即可打开，收藏、分组、标签和更多菜单独立响应。
- 只保留一个全局快捷键「切换主窗口显示」，默认 `Alt+W`：窗口显示时隐藏，隐藏时显示，最小化时恢复。设置中可自定义或留空禁用。升级将旧默认 `Ctrl/Cmd+Shift+H` 迁移到 `Alt+W`，保留自定义或禁用的主快捷键，移除旧全局搜索绑定。
- 默认关闭窗口时驻留托盘。托盘菜单包含显示、搜索、重新加载和退出。设置中可改为关闭即退出，或启用登录后静默启动。命令行 `--silent` 隐藏启动，`--search` 显示搜索，重复启动唤起现有实例。
- 中英语言、主题、快捷键和启动行为均需点击“保存更改”。快捷键冲突/自启动权限问题会显示系统提示。若系统设置未成功，修复权限后点击“从磁盘重新加载”重试。
- VS Code 常见安装位置会自动检测，无需加入 PATH。自定义路径需选择真实 VS Code 可执行文件，Windows 不接受 `.cmd`/`.bat`。存在可靠完整地址匹配时激活原生窗口，其余情况让 VS Code CLI 按地址识别现有工作区。未使用 `--new-window`。只有文件夹名的窗口标题不足以证明路径相同。
- 侧边栏「工作区助手」或右下角精灵球打开 AI 抽屉。助手读取 `~/.config/ai.yml` 的 OpenAI 兼容配置（与 AI 配置管理器相同），并按需从系统凭据库解密密钥；密钥不会传给前端或写入日志。工作区名称与路径默认共享，用于准确执行操作。助手通过工具调用直接创建、编辑、移动和删除工作区、分组与标签，并可安排打开工作区或终端；也可以通过普通对话提供整理建议。只有点击发送后才会携带聊天内容和库上下文访问配置的端点。
- 列表工具栏可在列表与网格视图之间切换，选择保存在本机。底部状态栏、任务栏和系统托盘均使用应用字符图标。
- 每次成功打开工作区都会累计打开次数；侧边栏「排行榜」按次数展示常用工作区。分组、标签和工作区列表支持自定义右键菜单，可执行打开、新建、编辑、收藏、状态调整、复制地址和删除等常用操作。

## 命令行

应用运行时在用户配置目录提供本地 Unix socket（Windows 同样使用 AF_UNIX，路径过长时回退到临时目录），同目录的 `agent.token` 用于本地鉴权。CLI 与应用共用同一套校验和存储逻辑，操作会立即反映到界面。

```sh
cargo build --release --manifest-path src-tauri/Cargo.toml
# 产物：src-tauri/target/release/harbor-cli

harbor-cli ping
harbor-cli list [--query TEXT] [--json]
harbor-cli open <id|名称|地址>
harbor-cli terminal <id|名称|地址>
harbor-cli create --name NAME --target TARGET [--group GROUP] [--tags A,B]
harbor-cli update <id|名称|地址> [--status maintenance] [--favorite]
harbor-cli delete <id|名称|地址> --yes
```

`harbor-cli help` 查看全部命令。应用未运行时无法连接；socket 与令牌在退出时清理。

## AI Config Manager 配置同步

桌面应用启动本地 socket 后，会自动向当前用户的 AI Config Manager 注册配置项。管理器尚未启动时，每 30 秒重新检查一次；管理器重启后会重新读取轮换的令牌。已有登记的同步开关会保留，回调信息未变化时不重复写入登记。

在新版 AI Config Manager 的同步列表中找到 **Workspace Harbor configuration**，配置同步仓库与加密密码后，即可通过管理器执行手动同步或定时同步。首次登记默认启用该项；登记本身只访问本机管理器。同步仓库、凭据、调度及加密传输由管理器负责。本应用与管理器均需保持运行，关闭到托盘后仍可同步。

- 稳定应用 ID：`workspace-harbor`；配置 ID：`config`。
- 回调复用应用的 `agent.sock`，路径通常为 `~/.config/workspace-harbor/agent.sock`；长路径按命令行 socket 的规则回退。
- `GET /sync/config` 返回 `{"content":"<Base64>","updated_at":"<RFC3339>"}`；`PUT /sync/config` 接受相同字段及 `expected_sha256`。该摘要针对 GET 解码后的原始配置字节；配置在读取后发生变化时返回 HTTP 409。
- 同步包含工作区、分组、标签、收藏、状态、打开记录和应用设置（包括本机路径）。接收时允许其他设备暂不可访问的路径，通过结构校验后原子写入并保留备份，立即刷新界面及运行设置。
- 本机 revision 与同步时间不进入同步内容；接收后递增本机 revision，保留远端时间，重启不会把远端配置变成新的本地编辑。合并顺序由管理器按更新时间与内容摘要决定。
- 新设备未编辑的默认空库使用初始同步时间，使已有远端配置优先恢复；首次本地编辑后才开始使用实际更新时间。
- 解码后的配置最多 **1 MiB**，HTTP body 最多 **2 MiB**。较新 schema、无效配置、只读状态或并发修改均不会覆盖本地配置。更大的库仍可本地使用及导出，但管理器无法同步该项。

管理器连接使用 `~/.config/ai-config-manager/agent.token` 鉴权，兼容 SDK 的长 socket 路径回退规则；应用回调按 SDK 协议不要求 token，仅在当前用户的本地 socket 上开放上述配置读写路径。命令行操作仍使用应用自己的 token。协议参考同级 `.sdk/ai-config-manager/README.md`。

现有管理器注册接口会整体更新登记项；应用刷新回调地址时会先读取并保留当前开关与标签，但该读写不是原子操作。请避免在应用迁移回调地址的同时切换该项开关，更新结束后可在管理器中确认状态。

## 数据与恢复

配置存储在 Tauri `app_config_dir()/config.json`，设置页显示实际路径。Windows 通常为 `%APPDATA%\com.workspaceharbor.desktop\config.json`；macOS 为 `~/Library/Application Support/com.workspaceharbor.desktop/`；Linux 为 `$XDG_CONFIG_HOME/com.workspaceharbor.desktop/`（默认 `~/.config/`）。

同目录临时文件同步后原子替换；上一个有效配置保存为 `config.json.bak`。损坏配置隔离为 `config.corrupt-<uuid>.json`，恢复有效备份或新建空列表，并显示提示。新版本 schema 或读取权限问题会进入只读状态，不覆盖原文件。兼容缺少版本号的 v0 格式。导入替换配置前有确认与备份，导出会通过原生保存对话框选择 JSON 位置。卸载默认保留用户配置，移除本应用自启动项。

日志由 Tauri 写入系统推荐日志目录，单文件约 1 MB，最多保留三份；不输出工作区备注。日志可能包含 CLI 错误信息，分享前检查个人路径。

## 项目结构

`src/`：类型、字典、数据操作、界面与表单；`src-tauri/src/`：校验、存储、VS Code、浏览器、终端与 AI 集成及生命周期；`docs/PLAN.md`：需求、原型和 Story；`.github/workflows/release.yml`：三平台 tag 构建与草稿 Release。

## Release

见 [docs/RELEASE.md](docs/RELEASE.md)。当前版本 `1.1.1`，中文名称「VS工作区」，英文名称 Workspace Harbor。应用标识 `com.workspaceharbor.desktop` 和安装包产品名保持稳定，已有配置可继续使用。当前采用下载安装包升级；不启用缺少公钥/服务地址的自动更新器。

## License

MIT，见 [LICENSE](LICENSE)。
