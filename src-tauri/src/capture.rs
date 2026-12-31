use crate::{apierr::ApiError, clipboard, state::AppState};
use tauri::{
    ipc::{InvokeBody, Request, Response},
    AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

fn capture_error(error: impl std::fmt::Display) -> ApiError {
    ApiError::new("CAPTURE_FAILED", error.to_string())
}

#[tauri::command]
pub async fn start_capture(app: AppHandle) -> Result<(), ApiError> {
    if app.get_webview_window("capture").is_some() {
        return Ok(());
    }
    let main = app.get_webview_window("main").unwrap();
    let restore = main.is_visible().map_err(capture_error)?;
    // WebView2 需要在异步命令中创建。先隐藏工具窗口，等画面准备好再显示编辑器。
    let editor = WebviewWindowBuilder::new(&app, "capture", WebviewUrl::default())
        .title("截图")
        .decorations(false)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .focused(false)
        .disable_drag_drop_handler()
        .build()
        .map_err(capture_error)?;
    if restore {
        main.hide().map_err(capture_error)?;
    }
    editor.on_window_event(move |event| {
        if restore && matches!(event, WindowEvent::Destroyed) {
            crate::show_main_window(&main);
        }
    });
    Ok(())
}

#[tauri::command]
pub fn capture_screen(window: WebviewWindow) -> Result<Response, ApiError> {
    let cursor = window.cursor_position().map_err(capture_error)?;
    let monitor = window
        .monitor_from_point(cursor.x, cursor.y)
        .map_err(capture_error)?
        .ok_or_else(|| capture_error("没有找到鼠标所在的屏幕"))?;
    let position = *monitor.position();
    let size = *monitor.size();
    window.set_position(position).map_err(capture_error)?;
    window.set_size(size).map_err(capture_error)?;
    screen_bitmap(position.x, position.y, size.width, size.height).map(Response::new)
}

#[cfg(windows)]
fn screen_bitmap(x: i32, y: i32, width: u32, height: u32) -> Result<Vec<u8>, ApiError> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::*;
    // 负高度让 GDI 按从上到下写入，直接拼接 BMP 头交给 WebView 解码，无需落盘。
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    let header = &mut info.bmiHeader;
    header.biSize = 40;
    header.biWidth = width as i32;
    header.biHeight = -(height as i32);
    header.biPlanes = 1;
    header.biBitCount = 32;
    let bytes = width * height * 4;
    let mut bmp = Vec::with_capacity((54 + bytes) as usize);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&(54 + bytes).to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&54u32.to_le_bytes());
    unsafe {
        bmp.extend_from_slice(std::slice::from_raw_parts(
            std::ptr::from_ref(header).cast::<u8>(),
            40,
        ));
        let screen = GetDC(null_mut());
        let memory = CreateCompatibleDC(screen);
        let mut pixels = null_mut();
        let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
        let old = SelectObject(memory, bitmap);
        let copied = !pixels.is_null()
            && !old.is_null()
            && BitBlt(
                memory,
                0,
                0,
                width as i32,
                height as i32,
                screen,
                x,
                y,
                SRCCOPY | CAPTUREBLT,
            ) != 0;
        if copied {
            GdiFlush();
            bmp.extend_from_slice(std::slice::from_raw_parts(
                pixels.cast::<u8>(),
                bytes as usize,
            ));
        }
        SelectObject(memory, old);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        if !copied {
            return Err(capture_error("无法读取屏幕画面"));
        }
    }
    Ok(bmp)
}

#[cfg(not(windows))]
fn screen_bitmap(_: i32, _: i32, _: u32, _: u32) -> Result<Vec<u8>, ApiError> {
    Err(capture_error("当前平台暂不支持截图"))
}

#[tauri::command]
pub fn show_capture(window: WebviewWindow) -> tauri::Result<()> {
    window.show()?;
    window.set_focus()
}

#[tauri::command]
pub async fn finish_capture(
    window: WebviewWindow,
    state: State<'_, AppState>,
    request: Request<'_>,
) -> Result<(), ApiError> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(capture_error("截图数据为空"));
    };
    #[cfg(windows)]
    clipboard::save_capture(window.app_handle(), &state, bytes).await?;
    window.destroy().map_err(capture_error)
}

#[tauri::command]
pub fn cancel_capture(window: WebviewWindow) -> tauri::Result<()> {
    window.destroy()
}
