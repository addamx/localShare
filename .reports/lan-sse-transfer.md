# LAN HTTP / SSE / 文件传输接线报告

本次在 `src-tauri/src/http_server`、`file_transfer`、`presence`、`network` 内补齐最小运行骨架：

- Axum 路由覆盖 health、session activate/renew、pair request、online devices、clipboard-sync、file-items、SSE 以及 `/web` 回退。
- SSE 使用 `tokio::sync::broadcast` + `tokio_stream::wrappers::BroadcastStream`，带 Axum keep-alive；事件名沿用 `clipboard/received`、`file-transfer/progress`。
- Web 历史接口固定返回 `LOCAL_HISTORY_ONLY`，服务端不提供历史 hydration。
- 文本同步写入现有 Store 并发布 SSE；文件上传暂存到 FileTransfer 根目录，写入文件元数据并发布 100% 完成事件。
- Presence 维护短时在线设备列表（90 秒过期）；network 提供 peer IP 转换辅助。

主线接线依赖/接口：

1. 在 `Cargo.toml` 为 `tokio-stream` 开启 `sync` feature（用于 `BroadcastStream`）。
2. 启动时构造 `Presence`、`FileTransfer`（传入暂存目录）、`SseBroker`，并填充 `HttpContext` 后挂载 `http_server::router`。
3. Presence 心跳由设备连接/命令调用 `heartbeat(id, name, device_type, ip)`；离线时调用 `mark_offline`。
4. FileTransfer 当前返回 `TransferRecord`，后续可在传输层替换为分块读写，保持 `stage/get` 接口。
5. `/web` 通过 `tower-http::ServeDir` 提供 `frontend/dist`，并以 `index.html` 作为前端路由 fallback。

未执行 build 或测试（遵循任务约束）。
