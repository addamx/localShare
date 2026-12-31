use crate::apierr::ApiError;
use crate::{events, file_transfer::FileTransfer, store::{ClipboardFileMeta, SaveClipboardInput, Store}};
use sha2::{Digest, Sha256};
use std::{path::Path, time::{Duration, SystemTime, UNIX_EPOCH}};
use tauri::Emitter;
use tokio::sync::watch;

const POLL_INTERVAL: Duration = Duration::from_millis(800);
const MAX_TEXT_BYTES: usize = 65_536;

/// Starts the desktop clipboard watcher. Windows reads file, image and text
/// clipboard formats; other targets keep the same API but intentionally do nothing.
pub fn start_monitor(app: tauri::AppHandle, store: Store, source_device_id: String, mut shutdown: watch::Receiver<bool>) {
    #[cfg(windows)]
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(POLL_INTERVAL);
        let mut last_key: Option<String> = None;
        let mut last_image_sequence = None;
        let staging_root = store.path().parent().unwrap_or_else(|| Path::new(".")).join("file-staging");
        let transfers = FileTransfer::new(staging_root);
        loop {
            tokio::select! {
                _ = ticker.tick() => {}
                result = shutdown.changed() => {
                    if result.is_err() || *shutdown.borrow() {
                        break;
                    }
                    continue;
                }
            }
            // 大截图停留在剪贴板时，避免每 800ms 重读、解码和压缩同一张图。
            let sequence = unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() };
            if last_image_sequence == Some(sequence) { continue; }
            if let Ok(Some(paths)) = read_files() {
                if !paths.is_empty() {
                    let key = file_clipboard_key(&paths);
                    if last_key.as_deref() == Some(key.as_str()) { continue; }
                    let last_index = paths.len().saturating_sub(1);
                    // Store currently models one path per file item, so a
                    // multi-file CF_HDROP selection becomes one item per path
                    // while the aggregate key prevents polling duplicates.
                    for (index, path) in paths.iter().enumerate() {
                        let path_string = path.to_string_lossy().into_owned();
                        let meta = file_meta(path);
                        let item_key = format!("{key}:{index}");
                        let Ok(item) = store.insert_clipboard(SaveClipboardInput {
                            item_kind: "file".into(),
                            content: path_string,
                            content_type: meta.mime_type.clone(),
                            hash: item_key,
                            preview: meta.file_name.clone(),
                            char_count: 0,
                            file_meta: Some(meta),
                            source_kind: "desktop_local".into(),
                            source_device_id: Some(source_device_id.clone()),
                            pinned: false,
                            mark_current: index == last_index,
                        }) else { continue; };
                        let payload = events::ClipboardRefreshPayload {
                            item_id: item.id,
                            source_kind: item.source_kind,
                            observed_at_ms: now_ms(),
                        };
                        let _ = app.emit(events::CLIPBOARD_REFRESH, payload);
                    }
                    last_key = Some(key);
                    continue;
                }
            }

            if let Ok(Some(bytes)) = read_image() {
                let key = image_clipboard_key(&bytes);
                if last_key.as_deref() != Some(&key) && !store.is_current_hash(&key) {
                    let saved = save_image(&app, &store, &transfers, &source_device_id, &bytes, key.clone()).await;
                    if saved.is_err() { continue; }
                }
                last_image_sequence = Some(sequence);
                last_key = Some(key);
                continue;
            }

            let Ok(Some(text)) = read_text() else { continue };
            if text.trim().is_empty() || text.len() > MAX_TEXT_BYTES { continue; }

            let key = text_clipboard_key(&text);
            if last_key.as_deref() == Some(key.as_str()) { continue; }
            let preview = text_preview(&text);
            let char_count = text.chars().count() as i32;
            let Ok(item) = store.insert_clipboard(SaveClipboardInput {
                item_kind: "text".into(),
                content: text,
                content_type: "text/plain".into(),
                hash: key.clone(),
                preview,
                char_count,
                file_meta: None,
                source_kind: "desktop_local".into(),
                source_device_id: Some(source_device_id.clone()),
                pinned: false,
                mark_current: true,
            }) else { continue; };
            last_key = Some(key);
            let payload = events::ClipboardRefreshPayload {
                item_id: item.id,
                source_kind: item.source_kind,
                observed_at_ms: now_ms(),
            };
            let _ = app.emit(events::CLIPBOARD_REFRESH, payload);
        }
    });
    #[cfg(not(windows))]
    {
        let _ = (app, store, source_device_id, shutdown);
    }
}

#[cfg(windows)]
async fn save_image(app: &tauri::AppHandle, store: &Store, transfers: &FileTransfer, source_device_id: &str, bytes: &[u8], key: String) -> Result<(), ApiError> {
    let transfer = transfers.stage("clipboard-image.png", bytes).await
        .map_err(|error| ApiError::new("FILE_IO", error.to_string()))?;
    let meta = ClipboardFileMeta {
        file_name: "clipboard-image.png".into(),
        extension: "png".into(),
        mime_type: "image/png".into(),
        size_bytes: transfer.size_bytes as i64,
        thumbnail_data_url: None,
        transfer_state: transfer.status,
        progress_percent: transfer.progress_percent,
        local_path: Some(transfer.path.to_string_lossy().into_owned()),
        downloaded_at: Some(now_ms()),
    };
    let item = store.insert_clipboard(SaveClipboardInput {
        item_kind: "file".into(),
        content: transfer.path.to_string_lossy().into_owned(),
        content_type: "image/png".into(),
        hash: key,
        preview: "图片".into(),
        char_count: 0,
        file_meta: Some(meta),
        source_kind: "desktop_local".into(),
        source_device_id: Some(source_device_id.to_owned()),
        pinned: false,
        mark_current: true,
    })?;
    let payload = events::ClipboardRefreshPayload {
        item_id: item.id,
        source_kind: item.source_kind,
        observed_at_ms: now_ms(),
    };
    let _ = app.emit(events::CLIPBOARD_REFRESH, payload);
    Ok(())
}

#[cfg(windows)]
fn capture_png(image: &image::RgbImage) -> Result<Vec<u8>, ApiError> {
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).map_err(|e| ApiError::new("IMAGE_WRITE_FAILED", e.to_string()))?;
    Ok(png.into_inner())
}

#[cfg(windows)]
pub async fn save_capture(app: &tauri::AppHandle, state: &crate::state::AppState, bytes: &[u8]) -> Result<(), ApiError> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|error| ApiError::new("IMAGE_READ_FAILED", error.to_string()))?.to_rgb8();
    // 浏览器和系统剪贴板的 PNG 编码不同，按监听器读回的 RGB 图片计算同一个去重键。
    let png = capture_png(&image)?;
    let key = image_clipboard_key(&png);
    use tauri::Manager;
    let main = app.get_webview_window("main").unwrap();
    copy_rgb(&image, main.hwnd().map_err(|e| ApiError::new("CLIPBOARD_UNAVAILABLE", e.to_string()))?.0)?;
    save_image(app, &state.store, &state.transfers, &state.device_id, &png, key).await
}

fn text_clipboard_key(value: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(value.as_bytes());
    format!("text:{:x}", digest.finalize())
}

#[cfg(windows)]
fn image_clipboard_key(value: &[u8]) -> String {
    let mut digest = Sha256::new();
    digest.update(b"image:");
    digest.update(value);
    format!("image:{:x}", digest.finalize())
}

#[cfg(windows)]
fn file_clipboard_key(paths: &[std::path::PathBuf]) -> String {
    let mut digest = Sha256::new();
    digest.update(b"files:");
    for path in paths {
        digest.update(path.to_string_lossy().as_bytes());
        digest.update([0]);
    }
    format!("file:{:x}", digest.finalize())
}

#[cfg(windows)]
fn file_meta(path: &Path) -> ClipboardFileMeta {
    let file_name = path.file_name().map(|value| value.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string_lossy().into_owned());
    let extension = path.extension().map(|value| value.to_string_lossy().into_owned()).unwrap_or_default();
    let mime_type = mime_type_for_extension(&extension);
    let metadata = std::fs::metadata(path).ok();
    let available = metadata.is_some();
    ClipboardFileMeta {
        file_name,
        extension,
        mime_type,
        size_bytes: metadata.as_ref().map_or(0, |value| value.len()) as i64,
        thumbnail_data_url: None,
        transfer_state: if available { "received" } else { "failed" }.into(),
        progress_percent: if available { 100 } else { 0 },
        local_path: Some(path.to_string_lossy().into_owned()),
        downloaded_at: available.then(now_ms),
    }
}

pub fn mime_type_for_extension(extension: &str) -> String {
    match extension.to_ascii_lowercase().as_str() {
        "txt" | "log" | "md" | "csv" => "text/plain",
        "html" | "htm" => "text/html",
        "json" => "application/json",
        "pdf" => "application/pdf",
        "png" => "image/png",
        "bmp" => "image/bmp",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "zip" => "application/zip",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }.into()
}

fn text_preview(value: &str) -> String {
    let normalized = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = normalized.chars();
    let preview: String = chars.by_ref().take(120).collect();
    if chars.next().is_some() { format!("{preview}...") } else { preview }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock before epoch").as_millis() as i64
}

#[cfg(windows)]
pub fn read_text() -> Result<Option<String>, ApiError> {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法打开系统剪贴板"));
        }
        let result = if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
            Ok(None)
        } else {
            let handle = GetClipboardData(CF_UNICODETEXT);
            if handle.is_null() {
                Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法读取系统剪贴板"))
            } else {
                let pointer = GlobalLock(handle);
                if pointer.is_null() {
                    Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法锁定剪贴板内容"))
                } else {
                    let mut values = Vec::new();
                    let mut offset = 0;
                    loop {
                        let value = *(pointer.cast::<u16>().add(offset));
                        if value == 0 { break; }
                        values.push(value);
                        offset += 1;
                    }
                    GlobalUnlock(handle);
                    Ok(Some(String::from_utf16_lossy(&values)))
                }
            }
        };
        CloseClipboard();
        result
    }
}

#[cfg(windows)]
pub fn read_files() -> Result<Option<Vec<std::path::PathBuf>>, ApiError> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard};
    use windows_sys::Win32::UI::Shell::DragQueryFileW;

    const CF_HDROP: u32 = 15;
    const ALL_FILES: u32 = u32::MAX;
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法打开系统剪贴板"));
        }
        let result = if IsClipboardFormatAvailable(CF_HDROP) == 0 {
            Ok(None)
        } else {
            let handle = GetClipboardData(CF_HDROP);
            if handle.is_null() {
                Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法读取系统文件剪贴板"))
            } else {
                // windows-sys exposes HANDLE and HDROP as equivalent opaque
                // pointers on current versions; keep the cast local to this
                // API boundary so the parser does not depend on the alias.
                let hdrop = handle as _;
                let count = DragQueryFileW(hdrop, ALL_FILES, std::ptr::null_mut(), 0);
                let mut paths = Vec::with_capacity(count as usize);
                for index in 0..count {
                    let length = DragQueryFileW(hdrop, index, std::ptr::null_mut(), 0);
                    let mut buffer = vec![0u16; length as usize + 1];
                    let written = DragQueryFileW(hdrop, index, buffer.as_mut_ptr(), buffer.len() as u32);
                    buffer.truncate(written as usize);
                    paths.push(std::path::PathBuf::from(OsString::from_wide(&buffer)));
                }
                Ok(Some(paths))
            }
        };
        CloseClipboard();
        result
    }
}

#[cfg(windows)]
pub fn read_image() -> Result<Option<Vec<u8>>, ApiError> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard};
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

    const CF_DIB: u32 = 8;
    const CF_DIBV5: u32 = 17;
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法打开系统剪贴板"));
        }
        let format = if IsClipboardFormatAvailable(CF_DIBV5) != 0 { CF_DIBV5 } else if IsClipboardFormatAvailable(CF_DIB) != 0 { CF_DIB } else {
            CloseClipboard();
            return Ok(None);
        };
        let handle = GetClipboardData(format);
        if handle.is_null() {
            CloseClipboard();
            return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法读取系统图片剪贴板"));
        }
        let pointer = GlobalLock(handle);
        if pointer.is_null() {
            CloseClipboard();
            return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法锁定系统图片剪贴板"));
        }
        let length = GlobalSize(handle as _) as usize;
        let dib = std::slice::from_raw_parts(pointer.cast::<u8>(), length).to_vec();
        GlobalUnlock(handle);
        CloseClipboard();
        Ok(dib_to_png(&dib))
    }
}

#[cfg(windows)]
fn dib_to_png(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 { return None; }
    let header_size = u32::from_le_bytes(dib[..4].try_into().ok()?) as usize;
    let bit_count = u16::from_le_bytes(dib[14..16].try_into().ok()?);
    let compression = u32::from_le_bytes(dib[16..20].try_into().ok()?);
    let colors_used = u32::from_le_bytes(dib[32..36].try_into().ok()?) as usize;
    let extra_size = if header_size == 40 && (compression == 3 || compression == 6) {
        if compression == 6 { 16 } else { 12 }
    } else if header_size == 40 && bit_count <= 8 {
        colors_used.max(1usize << bit_count) * 4
    } else { 0 };
    let pixel_offset = 14 + header_size + extra_size;
    if pixel_offset > dib.len() { return None; }
    let mut bmp = Vec::with_capacity(14 + dib.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&((14 + dib.len()) as u32).to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&(pixel_offset as u32).to_le_bytes());
    bmp.extend_from_slice(dib);
    let image = image::load_from_memory_with_format(&bmp, image::ImageFormat::Bmp).ok()?;
    let mut png = Vec::new();
    image.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(png)
}

#[cfg(not(windows))]
pub fn read_text() -> Result<Option<String>, ApiError> { Ok(None) }

#[cfg(not(windows))]
pub fn read_files() -> Result<Option<Vec<std::path::PathBuf>>, ApiError> { Ok(None) }

#[cfg(windows)]
pub fn copy_text(text: &str) -> Result<(), ApiError> {
    use std::ffi::c_void;
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.push(0);
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 { return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法打开系统剪贴板")); }
        if EmptyClipboard() == 0 { CloseClipboard(); return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法清空系统剪贴板")); }
        let bytes = wide.len() * std::mem::size_of::<u16>();
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if handle.is_null() { CloseClipboard(); return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法分配剪贴板内存")); }
        let target = GlobalLock(handle) as *mut u16;
        if target.is_null() { CloseClipboard(); return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法锁定剪贴板内存")); }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), target, wide.len());
        GlobalUnlock(handle);
        const CF_UNICODETEXT: u32 = 13;
        if SetClipboardData(CF_UNICODETEXT, handle as *mut c_void).is_null() {
            CloseClipboard();
            return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法写入系统剪贴板"));
        }
        CloseClipboard();
    }
    Ok(())
}

#[cfg(windows)]
pub fn copy_file(path: &str) -> Result<(), ApiError> {
    use std::ffi::c_void;
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    // CF_HDROP uses a DROPFILES header followed by a double-NUL-terminated
    // UTF-16 path list. Explorer consumes the handle after SetClipboardData.
    #[repr(C)]
    struct DropFiles { p_files: u32, pt_x: i32, pt_y: i32, f_nc: i32, f_wide: i32 }

    let mut wide: Vec<u16> = path.encode_utf16().collect();
    wide.extend_from_slice(&[0, 0]);
    let header_size = std::mem::size_of::<DropFiles>();
    let bytes = header_size + wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 { return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法打开系统剪贴板")); }
        if EmptyClipboard() == 0 { CloseClipboard(); return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法清空系统剪贴板")); }
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if handle.is_null() { CloseClipboard(); return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法分配剪贴板内存")); }
        let target = GlobalLock(handle) as *mut u8;
        if target.is_null() { CloseClipboard(); return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法锁定剪贴板内存")); }
        let header = DropFiles { p_files: header_size as u32, pt_x: 0, pt_y: 0, f_nc: 0, f_wide: 1 };
        std::ptr::copy_nonoverlapping((&header as *const DropFiles).cast::<u8>(), target, header_size);
        std::ptr::copy_nonoverlapping(wide.as_ptr().cast::<u8>(), target.add(header_size), wide.len() * std::mem::size_of::<u16>());
        GlobalUnlock(handle);
        const CF_HDROP: u32 = 15;
        if SetClipboardData(CF_HDROP, handle as *mut c_void).is_null() {
            CloseClipboard();
            return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法写入文件剪贴板"));
        }
        CloseClipboard();
    }
    Ok(())
}

#[cfg(windows)]
pub fn copy_image(path: &str) -> Result<(), ApiError> {
    let image = image::open(path).map_err(|error| ApiError::new("IMAGE_READ_FAILED", error.to_string()))?.to_rgb8();
    copy_rgb(&image, std::ptr::null_mut())
}

#[cfg(windows)]
fn rgb_to_dib(image: &image::RgbImage) -> Vec<u8> {
    let width = image.width() as usize;
    let height = image.height() as usize;
    let row_bytes = (width * 3 + 3) & !3;
    let mut dib = vec![0u8; 40 + row_bytes * height];
    dib[..4].copy_from_slice(&40u32.to_le_bytes());
    dib[4..8].copy_from_slice(&(width as i32).to_le_bytes());
    dib[8..12].copy_from_slice(&(height as i32).to_le_bytes());
    dib[12..14].copy_from_slice(&1u16.to_le_bytes());
    dib[14..16].copy_from_slice(&24u16.to_le_bytes());
    dib[20..24].copy_from_slice(&((row_bytes * height) as u32).to_le_bytes());
    for y in 0..height {
        let source_y = height - y - 1;
        let target_row = 40 + y * row_bytes;
        for x in 0..width {
            let pixel = image.get_pixel(x as u32, source_y as u32);
            let offset = target_row + x * 3;
            dib[offset..offset + 3].copy_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
    }
    dib
}

#[cfg(windows)]
fn copy_rgb(image: &image::RgbImage, owner: windows_sys::Win32::Foundation::HWND) -> Result<(), ApiError> {
    use std::ffi::c_void;
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    let dib = rgb_to_dib(image);
    unsafe {
        if OpenClipboard(owner) == 0 { return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法打开系统剪贴板")); }
        if EmptyClipboard() == 0 { CloseClipboard(); return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法清空系统剪贴板")); }
        let handle = GlobalAlloc(GMEM_MOVEABLE, dib.len());
        if handle.is_null() { CloseClipboard(); return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法分配剪贴板内存")); }
        let target = GlobalLock(handle) as *mut u8;
        if target.is_null() { CloseClipboard(); return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法锁定剪贴板内存")); }
        std::ptr::copy_nonoverlapping(dib.as_ptr(), target, dib.len());
        GlobalUnlock(handle);
        const CF_DIB: u32 = 8;
        if SetClipboardData(CF_DIB, handle as *mut c_void).is_null() {
            CloseClipboard();
            return Err(ApiError::new("CLIPBOARD_UNAVAILABLE", "无法写入图片剪贴板"));
        }
        CloseClipboard();
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn copy_text(_text: &str) -> Result<(), ApiError> {
    Err(ApiError::new("UNSUPPORTED_PLATFORM", "当前平台暂不支持系统剪贴板写入"))
}

#[cfg(not(windows))]
pub fn copy_file(_path: &str) -> Result<(), ApiError> {
    Err(ApiError::new("UNSUPPORTED_PLATFORM", "当前平台暂不支持文件剪贴板写入"))
}

#[cfg(not(windows))]
pub fn copy_image(_path: &str) -> Result<(), ApiError> {
    Err(ApiError::new("UNSUPPORTED_PLATFORM", "当前平台暂不支持图片剪贴板写入"))
}

#[cfg(all(test, windows))]
#[test]
fn capture_and_clipboard_watcher_use_identical_image_keys() {
    // 非四字节对齐的宽度，同时验证行填充和上下翻转。
    let image = image::RgbImage::from_fn(7, 5, |x, y| image::Rgb([x as u8, y as u8, 237]));
    let png = capture_png(&image).unwrap();
    let watched = dib_to_png(&rgb_to_dib(&image)).unwrap();
    assert_eq!(image_clipboard_key(&png), image_clipboard_key(&watched));
    assert_eq!(image::load_from_memory(&watched).unwrap().to_rgb8(), image);
}
