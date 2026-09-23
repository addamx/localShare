# 静态集成复核

复核范围：最新工作区的 Rust HTTP/SSE、静态 Web、Web 配对凭据、迁移幂等逻辑及其 React adapter。按任务约束未执行 build、测试或运行时验证；Windows 工具链与前端依赖在环境配置阶段已通过镜像安装。

## Findings

### 已确认边界：Web 同步内容写入桌面 Store 作为投递暂存

- `src-tauri/src/http_server/mod.rs:77-78` 的文本和文件接口都调用 `ctx.store.insert_clipboard(...)`。
- `Store` 是桌面历史的唯一数据源，`commands::list_clipboard_items` 会直接读取它（`src-tauri/src/commands.rs:16`）。因此 Web 提交的项目会出现在 PC 历史中；Web 虽然不做 hydration，服务端仍然保存并暴露了这些项目给桌面端。
- 当前产品边界允许服务端/桌面 Store 暂存同步项目用于投递；Web 初始化历史只读取当前浏览器 IndexedDB，不读取该暂存区。该边界已同步到需求与技术方案。

### 已修复：入口轮换撤销旧会话

- `src-tauri/src/commands.rs:88-91` 的 `rotate_session_token` 调用 `rotate_entry`；旧入口会话先标记为 `revoked`，再生成新 token。

### 已修复：桌面端报告局域网访问地址

- HTTP listener 在 `src-tauri/src/main.rs` 绑定 `0.0.0.0`，`state` 与诊断通过 `network::access_host()` 返回可发现的本机局域网地址；无法发现时才回退环回地址。

### 已修复：移除设备撤销并即时通知 SSE

- `src-tauri/src/commands.rs` 会先撤销该设备全部 active session，再通过共享 `SseBroker` 发布 `revoked`；Web 收到后清理本地凭据并关闭 EventSource。

### 已修复：迁移逐条导入旧数据并处理文件

- `src-tauri/src/migration.rs` 会备份旧 JSON，逐条导入设备、会话和剪贴板项目；允许目录内的旧文件复制到新 `file-staging`，失效路径保留元数据并标记失败。

### 已修复：默认数据目录使用平台持久化位置

- `src-tauri/src/state.rs` 默认使用 Windows `LOCALAPPDATA`、Linux `XDG_DATA_HOME`/`~/.local/share`，并保留 `LOCALSHARE_DATA_DIR` 覆盖；仅在这些环境变量均不可用时回退临时目录。

### 已修复：同步响应返回未送达设备

- `src-tauri/src/http_server/mod.rs` 对指定目标计算 `delivered` 与 `failed`，并返回 `partial` 或 `failed`；Web adapter 将状态写入本地历史。

### 低：当前静态检查未发现可直接确定的 TypeScript 编译错误

React adapter、SSE 类型、`PairRequest` 的 `pollToken` 字段和 Rust 返回的 camelCase 字段在静态层面可以对应。由于当前环境没有 `frontend/node_modules`，且本轮禁止执行 build/typecheck，类型检查仍待具备依赖的环境确认。Rust 代码同样未在 Cargo/Windows 工具链中编译验证。

## 已完成的最小修复

移除 Web 设备时，`remove_linked_web_device` 现在会撤销该设备所有 active session，并写入 `revoked_at`，再从桌面内存列表移除。修改涉及：

- `src-tauri/src/auth/mod.rs:49-51`
- `src-tauri/src/store/mod.rs:92-102`
- `src-tauri/src/commands.rs:89-95`

## 复核后续修正

- 入口刷新改为撤销旧入口会话后生成新 token。
- 同步响应补充指定目标的 `failedDeviceIds`，并根据送达结果返回 `partial`/`failed` 状态。
- 桌面连接信息使用本机可发现的局域网地址；默认数据目录改为平台持久化目录，保留环境变量覆盖。
- `/web` 重定向到 `/web/`，避免相对资源基路径导致懒加载 chunk 路径错误。
- Web 设备移除后的 SSE 连接和迁移导入在后续修正中已补齐，仍需目标环境编译验证。

后续复核已补齐上述两项：撤销事件通过共享 SSE broker 广播并由 Web 主动关闭 EventSource；迁移器现在逐条导入兼容快照，并复制允许目录内仍存在的旧文件。运行时生命周期也已补齐：Tauri `RunEvent::Exit` 触发共享停止信号，Axum 使用 `with_graceful_shutdown`，SSE 使用 `take_until`，剪贴板轮询和 Presence 心跳响应停止信号退出。

## 最终静态检查（2026-09-13）

- `frontend/package.json`、`src-tauri/tauri.conf.json`、capabilities JSON 解析通过。
- Rust 与 TSX 文件轻量括号平衡检查通过。
- 已确认 WebApiClient 包含 `downloadFile`，pairing 使用 `pollToken` 与 `X-LocalShare-Pair-Token`，`/web` 尾斜杠重定向存在，Windows Cargo feature 包含 `Win32_UI_Shell`。
- LAN 静态资源解析优先使用 Tauri `resource_dir` 中的打包产物，并兼容常见嵌套目录和源码目录回退；桌面设置初始化与各项异步操作均有错误反馈和重复操作禁用状态。
- 入口直接激活的 Web 会话现在同步写入内存关联设备列表，桌面设置页可继续查看和移除该设备。
- Windows 环境检查 `cargo tauri info` 通过：识别 WebView2 152.0.4191.66、Visual Studio Build Tools 2022、stable-msvc、Node 22.14.0、pnpm 10.26.0 和 `devUrl`/`frontendDist` 配置。
- 前端依赖已使用 npmmirror 完成安装；pnpm 提示的 `esbuild` 构建脚本已通过 `pnpm rebuild esbuild` 执行成功，并在 `package.json` 中声明为允许构建依赖。
- 未执行 Cargo build、前端 typecheck/build 或运行时验证：Windows 工具链和依赖已安装，但目标工程仍需在后续明确的验证阶段确认 Tauri 2、Axum、Windows API 和 TypeScript 编译兼容性。
