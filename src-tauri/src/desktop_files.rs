use crate::{apierr::ApiError, state::AppState};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
};

#[derive(Default)]
pub struct Preview(pub Mutex<Option<String>>);

#[tauri::command]
pub fn preview_image(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Option<String>,
) -> tauri::Result<()> {
    let preview = app.get_webview_window("preview").unwrap();
    let active = app.state::<Preview>();
    *active.0.lock().unwrap() = id.clone();
    #[cfg(windows)]
    unsafe {
        ShowWindow(preview.hwnd()?.0, SW_HIDE);
    }
    #[cfg(not(windows))]
    preview.hide()?;
    let path = id.and_then(|id| {
        let meta = state.store.get_clipboard(&id)?.file_meta?;
        Some((id, meta.local_path?))
    });
    app.emit_to("preview", "preview-image", path)
}

#[tauri::command]
pub fn show_preview(
    window: tauri::WebviewWindow,
    active: State<'_, Preview>,
    id: String,
    width: f64,
    height: f64,
) -> tauri::Result<()> {
    // 解码大图期间鼠标可能已离开，旧图片的 load 事件不能重新唤起浮窗。
    if active.0.lock().unwrap().as_ref() != Some(&id) {
        return Ok(());
    }
    let cursor = window.cursor_position()?;
    let Some(monitor) = window.monitor_from_point(cursor.x, cursor.y)? else {
        return Ok(());
    };
    let area = monitor.work_area();
    let scale = (area.size.width as f64 * 0.6 / width)
        .min(area.size.height as f64 * 0.7 / height)
        .min(1.);
    let w = (width * scale).round() as i32;
    let h = (height * scale).round() as i32;
    let gap = (12. * monitor.scale_factor()) as i32;
    let right = area.position.x + area.size.width as i32;
    let bottom = area.position.y + area.size.height as i32;
    let mut x = cursor.x as i32 + gap;
    let mut y = cursor.y as i32 - h - gap;
    if x + w > right {
        x = cursor.x as i32 - w - gap;
    }
    if y < area.position.y {
        y = cursor.y as i32 + gap;
    }
    x = x.max(area.position.x);
    y = y.min(bottom - h);
    // Windows 反复调用普通 show 会激活浮窗，导致工作台失焦并自动隐藏。
    #[cfg(windows)]
    unsafe {
        SetWindowPos(
            window.hwnd()?.0,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    #[cfg(not(windows))]
    {
        window.set_position(tauri::PhysicalPosition::new(x, y))?;
        window.set_size(tauri::PhysicalSize::new(w as u32, h as u32))?;
        window.show()?;
    }
    Ok(())
}

#[tauri::command]
pub async fn save_clipboard_file(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, ApiError> {
    let meta = state
        .clipboard_item(&id)?
        .file_meta
        .ok_or_else(|| ApiError::new("FILE_UNAVAILABLE", "记录中没有文件"))?;
    let source = meta
        .local_path
        .ok_or_else(|| ApiError::new("FILE_UNAVAILABLE", "文件尚未下载到本机"))?;
    let Some(destination) = save_dialog(&window, &meta.file_name)? else {
        return Ok(false);
    };
    tokio::fs::copy(source, destination)
        .await
        .map_err(|e| ApiError::new("FILE_IO", e.to_string()))?;
    Ok(true)
}

#[cfg(windows)]
fn save_dialog(
    window: &tauri::WebviewWindow,
    name: &str,
) -> Result<Option<std::path::PathBuf>, ApiError> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::Path};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    // 仅用文件名预填，保存路径和覆盖确认均由系统对话框决定。
    let name = Path::new(name)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let mut buffer: Vec<u16> = name.encode_utf16().collect();
    buffer.resize(32768, 0);
    let ext: Vec<u16> = Path::new(name.as_ref())
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .encode_utf16()
        .chain([0])
        .collect();
    let filter: Vec<u16> = "所有文件\0*.*\0\0".encode_utf16().collect();
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = window.hwnd().unwrap().0;
    dialog.lpstrFile = buffer.as_mut_ptr();
    dialog.nMaxFile = buffer.len() as u32;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrDefExt = ext.as_ptr();
    dialog.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 {
            Ok(None)
        } else {
            Err(ApiError::new(
                "SAVE_DIALOG",
                format!("无法打开另存为窗口 ({error})"),
            ))
        };
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap();
    Ok(Some(OsString::from_wide(&buffer[..len]).into()))
}

#[cfg(not(windows))]
fn save_dialog(_: &tauri::WebviewWindow, _: &str) -> Result<Option<std::path::PathBuf>, ApiError> {
    Err(ApiError::new(
        "UNSUPPORTED_PLATFORM",
        "当前平台暂不支持另存为",
    ))
}
