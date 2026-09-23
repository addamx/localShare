# Rust/Tauri 运行时骨架

## 已完成

- 新增 `src-tauri/Cargo.toml`，锁定 Tauri 2、Tokio、Axum、Serde、UUID、SHA-2、tempfile、image 等基础依赖。
- Tauri 插件边界包含全局快捷键、单实例与 opener；首版不启用 Shell 权限，Windows 依赖通过 target cfg 限定 `windows-sys` feature。
- 新增 `src-tauri/src/main.rs`，完成 Tauri Builder、插件注册、AppState 管理与最小命令桥接。
- 新增 `state.rs`、`apierr.rs`、`events.rs`，提供共享状态、稳定错误结构、事件名称和运行时状态 payload。
- 新增 `commands.rs`，仅暴露 `get_bootstrap_context` typed stub，不包含业务实现。
- 新增最小 `build.rs` 与 `tauri.conf.json`，为 Tauri 2 生成上下文和 512×384 隐藏主窗口提供配置。

## 未验证项

- 按任务要求未执行 `build`、测试或依赖解析。
- 尚未接入 Store、迁移、鉴权、剪贴板、文件传输和 Axum 路由；这些由后续任务实现。
- 尚未验证各 Tauri 插件在目标 Windows 工具链上的版本兼容性。

## 风险

- `tauri.conf.json` 当前将生产前端目录指向 `../frontend/dist`，需由前端构建任务提供对应产物。
- `AppState` 目前只保存启动状态和随机设备 ID，重启持久化及设备身份迁移尚未实现。
- `ApiError` 的错误码集合和事件 payload 仍需与后续 HTTP/前端 DTO 对齐。
