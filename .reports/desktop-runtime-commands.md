# Desktop runtime commands

已在 Tauri 运行时补齐桌面工作台所需命令：剪贴板历史查询、激活、置顶、删除、清空、复制文本，设置读写，连接状态，入口凭据刷新，关联 Web 设备及配对请求审批/拒绝。

`AppState` 现在注入 `Store`、`AuthService`、`SettingsService`，并持有桌面进程内的设备/配对状态。剪贴板写入在 Windows 使用 `windows-sys`，其他平台返回 `UNSUPPORTED_PLATFORM`。

未执行 build、测试或提交。主模块需要声明 `clipboard`、`settings`，并将新增 commands 加入 `tauri::generate_handler!`。
