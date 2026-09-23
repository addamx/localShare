# Web 协议与本地历史收尾

## 已完成

- `/web` 读取 `entryToken`、兼容的 `token` 和 `deviceName` query；入口激活成功后由 Web hook 使用 `history.replaceState` 清理敏感 query。
- Web API 兼容 Rust 与旧 Go 的 `ok/data/error` envelope、嵌套 `session/request`、`sessionStatus/selfDeviceId/credential`、在线设备及同步响应字段。
- 浏览器设备 ID 保存在 localForage，入口激活和申请关联时复用该 ID。
- SSE 兼容 `sync`、`file-transfer`、`revoked`、`refresh` 以及旧 Go 的 envelope 事件；文件进度事件允许不带完整 item，并在本地历史中合并进度状态。
- `sync` 只有在目标列表包含当前浏览器设备 ID 时写入 localForage；Web 不请求服务端历史列表。
- 会话 401、过期、撤销时清理 localForage 中的会话凭据并回到未关联状态；首次恢复或激活 active 会话会刷新在线设备。
- 配对申请使用 `X-LocalShare-Pair-Token` 轮询；桌面审批后凭据只返回一次，Web 自动保存并切换为 active。

## 验证

- 已执行 `pnpm typecheck`，但当前 `frontend/node_modules` 不存在，命令因 `tsc: not found` 未能运行。
- 未执行 build，未新增测试。
