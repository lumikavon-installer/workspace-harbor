# 验证记录

环境：Windows x64，Node 24.21.0，Rust 1.99.1，Visual Studio 2019 Build Tools，WebView2。执行日期 2026-10-25（本机时间，部分日志 UTC 时间为次日）。

## 已完成

| Story | 证据 |
|---|---|
| S1 工程与设计 | `docs/PLAN.md` 包含编码前需求拆解、原型、技术边界和验收顺序；TypeScript strict + Vite production 构建通过 |
| S2 存储 | Rust 测试通过，覆盖 URI 与注入参数拒绝、重复和循环、原子写入/备份/损坏恢复、revision 并发保护、v0 迁移和未来版本只读 |
| S3 列表与组织 | 浏览器实际创建父子分组、标签及带分组/标签/备注的工作区；删除父分组后子分组提升、工作区数量保持；重复工作区显示表单错误；收藏路由含预期条目 |
| S4 搜索 | 4 项前端测试覆盖按标签/组名/远程地址/模糊多词搜索、完整分组路径和安全删除；实际 Ctrl+K、方向键、Enter、Escape 验证；首次打开输入焦点和模态内错误展示已修复 |
| S5 VS Code | Rust 编译通过；安全参数数组调用；多窗口共享 PID 时清除不可靠进程目标，basename 不作为唯一地址证据；完整地址激活与 Code 自身按地址去重 |
| S6 生命周期 | 原生托盘、单实例、快捷键、自启动及 --silent/--search 实现已编译；系统注册错误不会阻塞 UI；无托盘时保留主窗口 |
| S7 设置与异常 | 中英切换、主题及浏览器刷新后持久化已操作验证；浅色列表、深色设置、搜索和编辑模态 axe 4.12.1 扫描均为 0 violations；640×480 与 375×812 无横向溢出；缺失 group/tag 路由可返回列表 |
| S8 构建 | Windows release 编译与 NSIS 打包成功，安装包约 1.34 MiB；生成安装脚本确认 English/SimpChinese 与语言选择器配置；严格 Clippy 无警告；npm 全依赖和生产依赖 audit 均 0 vulnerabilities |

## 安装及原生集成

已使用生成的 NSIS 包实际安装至 `%LOCALAPPDATA%\Programs\Workspace Harbor`，退出码 0。通过安装版 WebView2 的临时 CDP 调试端口执行原生 UI 和 Rust IPC 验证；该端口仅由测试进程环境变量启用，源码不包含固定调试端口。

- 首次启动创建 `%APPDATA%\com.workspaceharbor.desktop\config.json`，VS Code 自动检测成功。
- 工作区通过原生 UI 保存到 JSON；中文设置保存后原生窗口标题与托盘菜单同步更新。
- 自启动启用/禁用均验证注册项增删；发现上游 Windows 路径未加引号后，改为 Rust 原生注册项实现，以支持含空格的安装目录。
- 隐藏主窗口后原进程继续运行；使用 `--search` 再次启动，原 PID 不变且搜索框显示；模拟系统全局 Ctrl+Shift+J 也能从隐藏状态打开搜索并聚焦输入。
- 托盘隐藏区域通过 Windows UI Automation 确认 Workspace Harbor 图标；原生右键菜单包含四项中英文菜单。
- 无效快捷键触发结构化 `shortcut_failed` 提示，不阻塞应用；恢复有效组合后系统提示清除。
- 原生导出/导入 IPC 已验证，导入后 revision 增加且条目保留。
- 交互启动安装程序，通过 UI Automation 确认真实语言选择对话框，包含 English 与中文选项；取消后不修改安装。
- 本机 VS Code 使用版本哈希资源目录；首次打开暴露传统 CLI 路径失效，已修复为安全解析只读 launcher 中的相对 cli.js 路径，并添加真实布局回归测试。
- 最终 6 项 Rust 单元测试、4 项前端逻辑测试、严格 Clippy 与前端构建均通过。
- 使用 `/S /UPDATE` 实际升级安装退出码 0，原有工作区和中文设置保留。普通 `/S` 在已有版本时退出码 2，升级场景必须使用 `/UPDATE` 或交互选择重新安装。
- 修复后的安装版通过真实 UI 打开本地项目，第二次打开保持同一窗口句柄；本地 `.code-workspace` 也成功打开。最近打开时间持久化且有效备份存在。
- `vscode://vscode-remote/ssh-remote+localhost/harbor-verification` 已通过 Rust 校验、保存并由 CLI 成功接受打开请求。未配置可连接的 SSH 服务/扩展，因此不将此结果视为远程连接成功。临时远程/工作区文件验证条目已从应用配置移除。
- Windows 自启动 Run 值实测为 `"<安装目录>\workspace-harbor.exe" --silent`，禁用后移除。测试结束保留禁用状态。
- 重启 `--silent` 后 UI Automation 未发现可见主窗口，后台进程继续运行；再次普通启动唤起同一实例，工作区与语言设置保留。
- 将关闭行为设为退出后，向原生窗口发送关闭消息，应用进程退出。实际静默卸载退出码 0，配置文件保留。

## 可复现命令

```sh
npm ci
npm run format:check
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --bundles nsis
```

浏览器验证通过独立 `agent-browser --session harbor-qa` 会话完成，preview 数据与桌面数据隔离。截图暂存在本机临时目录，不作为产品数据或源码示例植入应用。

## 平台与发布边界

- macOS/Linux 具备条件编译实现和 CI 构建配置，本次 Windows 环境无法进行对应桌面实际操作验证；X11 激活需要 wmctrl，Wayland 与 macOS 权限限制有说明和回退。
- 未配置远端 origin，GitHub CLI 未登录；无法执行真实远端推送和 Release。仓库提供可运行发布脚本和 tag CI，不将本地编译当作已发布。
- 未提供平台签名证书；本地 Windows 包为未签名产物，macOS 公证/Windows 正式签名需在真实发行环境配置。
- 未提供可连接的 SSH 主机、运行中的开发容器和远程扩展配置。远程 URI 校验、保存与 CLI 请求和远端成功连接是不同的验证项目。
