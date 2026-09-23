# Rust 领域层第二轮

已在 `src-tauri/src/` 增加三个最小领域模块：

- `store/`：版本兼容的 camelCase JSON 模型与 `Store`，支持剪贴板列表、按 hash 去重插入、置顶、软删除、单项读取；写入使用同目录 `NamedTempFile` 后原子替换。
- `auth/`：入口令牌和设备会话的 SHA-256 哈希、60 分钟凭据、入口激活、待配对请求及审批骨架。
- `http_server/`：`/api/v1` Axum router、健康/会话/入口激活/配对/在线设备路径、统一 JSON envelope 和 `SseBroker` 广播总线。

Web 历史语义保持本地优先：`GET /api/v1/clipboard-items` 明确返回 `LOCAL_HISTORY_ONLY`，不会提供服务端全量 hydration。SSE 路由暂返回 `SSE_PENDING`，broker 已可供后续流适配层订阅；文件传输和系统剪贴板未在本轮实现。

由于任务边界限制，未修改 `main.rs`、`state.rs`、`apierr.rs`、`events.rs`、Cargo 或前端，也未执行 build/测试。接入时在 `main.rs` 添加：

```rust
mod store;
mod auth;
mod http_server;
```

并由运行时创建 `Store`、`AuthService`、`SseBroker`，将 `http_server::router(HttpContext { ... })` 挂载到 Axum 服务。
