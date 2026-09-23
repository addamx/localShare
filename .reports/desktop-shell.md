# Desktop shell runtime

已在 Tauri 外壳接入桌面运行时的最小系统能力：

- `main.rs` 注册配置中的全局快捷键，按下后显示/隐藏主窗口。
- 创建托盘菜单；左键点击和“显示窗口”菜单切换主窗口，“退出 localShare”退出进程。
- 主窗口关闭事件改为隐藏；启动阶段按 `startHidden` 与 `pinned` 应用窗口状态。
- `update_desktop_settings` 在保存设置时同步注册/注销快捷键并应用窗口置顶。
- `activate_clipboard_item` 支持文本和文件记录；Windows 通过 `CF_HDROP` 写入单文件路径，其他平台返回 `UNSUPPORTED_PLATFORM`。

未执行 build 或测试。当前环境没有 Cargo，Tauri v2 菜单、托盘和全局快捷键 API 仍需在目标 Windows 工具链中静态编译确认。
