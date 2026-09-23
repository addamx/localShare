# Web React 工作区交付记录

## 已完成

- `frontend/src/web/WebPage.tsx`：Web 入口，组合可替换的 HTTP/SSE adapter，并加载 Web 专用样式。
- `frontend/src/web/components/WebWorkspace.tsx`：响应式 Web Workspace，包含关联入口、文本/文件撰写、本地历史、在线设备和同步目标。
- `frontend/src/web/hooks/useWebWorkbench.ts`：浏览器本地历史、会话、设备、发送、删除、清空和 SSE 事件状态编排。
- `frontend/src/web/hooks/useSse.ts`：SSE 生命周期和事件状态 hook。
- `frontend/src/web/services/browserStore.ts`：基于 localForage 的当前浏览器历史和会话存储。
- `frontend/src/web/services/webApi.ts`：类型化 `/api/v1` Web API adapter，保留真实后端接入边界。
- `frontend/src/web/services/sse.ts`：类型化 EventSource adapter。
- `frontend/src/web/types.ts`：Web 会话、关联、历史、设备、同步、文件和事件 DTO。
- `frontend/src/web/styles.css`：Web 专用设计 token、状态样式、焦点样式、动效和移动端单栏布局。
- SSE adapter 同时监听服务端的自定义 `refresh`、`file-transfer`、`sync`、`revoked` 事件，兼容旧服务端的 `event:` 帧。

## 语义边界

Web 首屏只从当前浏览器 localForage 恢复历史，不调用服务端历史列表。服务端接口只通过 adapter 提供关联、会话、在线设备、同步和文件传输能力；发送成功或 SSE 接收事件发生后，项目才写入当前浏览器历史。

## 未验证项

- 未接入 Rust/Axum 真实接口，HTTP envelope、鉴权和 SSE payload 需要后续联调。
- 未配置前端依赖和入口文件，等待主代理统一建立 Vite/Tauri 工程配置。
- 未执行 build、运行时浏览器验证或测试，依照任务约束保留。
