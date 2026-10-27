# 1.1.0 工作区状态验证

日期：2026-10-27。环境：Windows x64、Node 24.12.0、Rust 1.92.0、WebView2。验证依据为本次状态管理需求、README 与仓库现有测试/构建流程，执行模式为 `safe_auto`。

## 自动检查

| 检查 | 结果 |
|---|---|
| `npm test` | 7 项通过，覆盖状态筛选、搜索组合及跨状态快速搜索 |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml` | 10 项通过，含 v0/v1/v2 状态迁移、维护/归档持久化、导入导出、非法状态拒绝和 v2 快捷键保留 |
| `cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | 通过；简化原有路径校验布尔表达式，行为保持一致 |
| `npm run check`、`npm run format:check`、`npm run version:check`、`git diff --check` | 全部通过，应用及锁文件版本一致为 1.1.0 |
| `npm run build` | 通过 |
| `npm run tauri build -- --bundles nsis` | 生成 Windows x64 安装包，约 1.37 MiB |

## 界面与持久化

独立 `agent-browser` 会话在浏览器预览中执行 30 项断言，全部通过：

- 旧工作区缺少状态时按开发展示；启动/刷新默认只显示开发。
- 操作栏开发显示“维护”，维护显示“归档”；切换立即保存并从当前筛选列表移出，未触发打开工作区。
- 分别筛选开发、维护、归档、全部；可与搜索、父子分组、标签、收藏和最近打开组合。
- 归档行无继续推进按钮；通过编辑恢复为开发后可再次显示。
- 添加工作区默认开发，也可直接选择归档；刷新后状态保留。
- 开发筛选下，Ctrl+F 快速搜索仍能找到归档项目。
- 中英文状态文字及浅色/深色显示正确；1180×780、640×480、375×812 均无横向溢出。
- axe-core 4.12.1：浅色和深色各 37 项规则通过、0 violations、0 incomplete。

界面截图及自动化结果保存于本机临时目录 `C:/Users/virtualink/AppData/Local/Temp/opencode/harbor-status-*`，未植入应用数据或源码。

## 本地安装升级

使用本地 NSIS 包 `/S /UPDATE` 从 1.0.2 升级至 1.1.0，退出码 0；安装目录仍为 `%LOCALAPPDATA%/Programs/Workspace Harbor`。升级前配置备份在本机临时目录 `harbor-1.0.2-before-1.1.0.json`。

安装版通过 WebView2 临时调试端口执行真实 Rust IPC 与 UI 验证，默认显示原有 5 个开发工作区，读取和保存均无系统提示。通过临时工作区验证开发 → 维护 → 归档与刷新持久化，随后删除该临时条目。逐字段对比升级前备份，原有 5 个工作区（地址、分组、标签、备注、收藏、打开时间）、9 个分组及全部设置均保留，仅增加开发状态并更新 schema/revision。源码不包含固定调试端口，验证后应用按正常方式重启。

本地安装包 SHA256：`b49c42f62852a8d57c82364071fcfc358dbd6eeb0c35826a135a110f10ee60aa`。

## 验证范围

本次功能及 Windows 安装升级检查通过。Linux/macOS 桌面实际操作未在本机执行，三平台打包和发布结果以版本标签对应的 GitHub Actions 为准。远程连接、平台签名和公证范围沿用发行说明。
