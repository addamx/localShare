# localShare React/Tauri Implementation Plan

> **For agentic workers:** Execute the bounded tasks with the subagent-driven workflow. This plan is the implementation companion to `docs/design/技术方案.md`.

**Goal:** Build the React PC shell and browser Web workspace on a Tauri/Rust runtime while preserving local Web history semantics.

**Architecture:** Rust owns clipboard, persistence, LAN API, pairing, synchronization, and file transfer. React has separate desktop and Web adapters; shared code is limited to DTOs, formatting, tokens, and small presentational primitives. Web history remains per-browser IndexedDB/localForage.

**Tech Stack:** Tauri 2, Rust, Tokio, Axum, Serde, React, TypeScript, Vite, Tailwind CSS, Lucide React.

**Spec:** `docs/design/技术方案.md`, `docs/demand/需求方案.md`

## Global Constraints

- Do not introduce a full UI component suite.
- Use Radix UI only for selected headless primitives when local accessibility behavior is insufficient.
- Do not add animation libraries in the first pass; use CSS transitions.
- Web must not hydrate history from the server; localForage is the browser history source.
- Keep `/api/v1`, existing field names, and state values compatible.
- Do not run build or create test files unless explicitly requested.

### Task 1: Rust runtime foundation

**Files:** `src-tauri/Cargo.toml`, `src-tauri/src/main.rs`, `src-tauri/src/state.rs`, `src-tauri/src/apierr.rs`, `src-tauri/src/events.rs`

Create the Tauri runtime and typed service boundaries. Add only required Tauri plugins, Tokio, Axum, Serde, UUID, hashing, image/file helpers, and Windows clipboard feature gates. Keep business logic out of command handlers.

### Task 2: Store, migration, auth, and LAN API

**Files:** `src-tauri/src/store/**`, `src-tauri/src/migration.rs`, `src-tauri/src/auth/**`, `src-tauri/src/http_server/**`, `src-tauri/src/commands.rs`

Port JSON compatibility, atomic persistence, pairing/session state, `/api/v1` routes, and SSE. Preserve Web local-history semantics: server routes support pairing/sync/file transfer, but no Web history hydration contract.

### Task 3: Desktop React workbench

**Files:** `frontend/src/main.tsx`, `frontend/src/desktop/**`, `frontend/src/shared/desktop.ts`

Implement the compact PC workbench, settings, diagnostics, pairing approval, tray/shortcut events, and typed Tauri adapter. Desktop UI owns desktop-only layout and interactions.

### Task 4: Web React workspace

**Files:** `frontend/src/web/**`

Implement pairing states, local browser history, text/file compose, device sync, transfer progress, responsive layout, and reconnect reconciliation for the current browser only.

### Task 5: Shared primitives and visual system

**Files:** `frontend/src/components/primitives/**`, `frontend/src/styles/**`, `frontend/src/utils/**`

Implement tokenized surfaces, controls, status badges, dialogs, drawers, menus, toasts, progress, and empty states. Use Lucide icons, keyboard focus styles, touch targets, reduced-motion CSS, and no page-level dependency on a full UI suite.

### Task 6: Static verification and integration review

Review API paths, DTO compatibility, adapter import boundaries, Web local-history behavior, and dependency graph. Run only non-build checks requested by the task owner.

## Current implementation status

- Rust HTTP/SSE、配对轮询凭据、文件上传/下载、目标设备过滤和静态 Web fallback 已接入。
- Windows 剪贴板监控已覆盖文本和 CF_HDROP 文件路径，文件按组去重并写入元数据。
- `/web` 无尾斜杠会重定向到 `/web/`；同步响应会区分已送达与失败目标；移除 Web 设备会撤销其活动会话；入口刷新会撤销旧入口并生成新 token。
- LAN Server 生产态从 Tauri `resource_dir` 定位 `frontendDist`，兼容资源根目录、`frontend/dist` 和 `dist` 包布局；开发态或资源缺失时回退到源码旁的 `frontend/dist`。
- 迁移器已按兼容快照导入设备、会话、剪贴板和文件元数据；允许目录内文件复制到新 `file-staging`，越界或失效路径标记为失败。
- Windows 剪贴板文本轮询（800ms、65,536 bytes、SHA-256 去重）、文件剪贴板激活、托盘、快捷键和窗口隐藏行为已接入。
- React PC/Web 页面已接入 Tauri adapter、浏览器本地历史和轻量共享 primitives。
- 桌面工作台已接入清空历史；Web 本地文件历史支持带会话鉴权的浏览器下载。
- Web 历史支持本地置顶、文本复制/激活、文件下载，以及文件选择、拖拽和粘贴入口。
- 生产态 LAN Server 已从 Tauri `resource_dir` 定位打包后的 Web 资源；桌面设置初始化、入口刷新、设备管理和配对审批均提供失败反馈与重复操作禁用状态。
- 应用退出通过共享停止信号关闭 HTTP/SSE、剪贴板轮询和 Presence 心跳；文件上传当前仍是完整请求缓冲，只有完成事件，真实分块进度留待流式协议阶段。
- Windows 开发环境已配置 Volta 2.0.2、Node 22.14.0、pnpm 10.26.0、Rust stable-msvc 1.94.0 和 Tauri CLI 2.11.4；前端依赖已通过 npmmirror 安装并生成 `frontend/pnpm-lock.yaml`。仍不在本阶段主动执行 build/typecheck。
- pnpm 10 的 `esbuild` 安装脚本已显式允许并完成 rebuild，避免 Windows Vite 原生二进制缺失。
- `tauri.conf.json` 已配置 Windows 下的 `beforeDevCommand`、`devUrl` 和 `beforeBuildCommand`，由 pnpm 自动连接前端开发服务器或生成打包资源。
