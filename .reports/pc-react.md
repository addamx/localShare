# PC React 前端骨架

## 已完成

- `frontend/src/shared/desktop.ts`：定义剪贴板记录、文件元数据、设备、关联请求、连通性、桌面设置和桌面事件 DTO。
- `frontend/src/desktop/desktopAdapter.ts`：定义不依赖 Tauri 的 `DesktopAdapter` 接口，覆盖历史、激活、置顶、删除、事件订阅、设置、诊断、设备和关联审批。
- `frontend/src/desktop/DesktopPage.tsx`：紧凑剪贴板工作台，包含搜索、记录列表、激活、置顶、删除、空状态、快捷键聚焦和事件刷新。
- `frontend/src/desktop/DesktopSettingsPage.tsx`：快捷键/窗口设置、局域网诊断、入口凭据刷新、待处理关联和已关联设备管理。
- `frontend/src/desktop/useReducedMotion.ts` 与 `desktop.css`：监听 `prefers-reduced-motion`，通过 `motion-reduced` class 和 CSS 停止过渡/动画；所有交互控件提供可见键盘焦点。

## 边界

页面只依赖注入的 adapter，没有调用 `@tauri-apps/api` 或具体 `invoke` 实现。真实 Tauri adapter、应用路由和 Web 页面由主代理/其他任务接入。

## 未验证项

- 未执行 build、类型检查或测试，按任务约束保留。
- 尚未在浏览器或 Tauri 窗口中验证实际尺寸、键盘行为和系统级 reduced-motion 效果。
- 尚未验证 DTO 字段与 Rust 命令返回值的最终一致性。
