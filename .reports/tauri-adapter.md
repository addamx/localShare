# Tauri adapter 集成记录

## 本轮完成

- `frontend/src/desktop/desktopAdapter.ts` 新增 `createTauriDesktopAdapter`。
- `@tauri-apps/api/core` 和 `@tauri-apps/api/event` 均使用运行时动态导入，Web 入口不会静态加载 Tauri API。
- `get_bootstrap_context` 已映射到现有 Rust 命令。
- 当前尚未实现的桌面命令统一抛出 `DesktopAdapterError`，错误码为 `desktop_adapter_not_implemented`。
- Tauri 事件订阅覆盖剪贴板刷新、关联请求、设备撤销和运行时状态，并支持取消订阅时清理异步注册结果。
- `frontend/src/main.tsx` 增加桌面工作台与 `/settings` 设置页路由，保留外部注入 adapter 的能力。
- 桌面服务状态图标补充无障碍名称。

## 约束与未验证项

- 仅改动桌面 adapter、React 入口和本报告；未修改 Web 页面。
- Rust 端目前只有 `get_bootstrap_context` 命令，其他 adapter 方法需待对应 Tauri commands 落地后接通。
- 按任务约束未执行 build、类型检查或测试。
