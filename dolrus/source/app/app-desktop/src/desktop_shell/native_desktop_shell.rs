use crate::models::desktop::{desktop_app_state::DesktopAppState, desktop_app_state::DesktopLaunchOptions, desktop_repaint_signal::DesktopRepaintSignal};
use crate::views::viewport::viewport_frame_presentation::{new_packed_client_display_buffer, sync_packed_client_display_buffer_from_visible_frame};
use anyhow::{Result, anyhow};
use emulation_gba_input::GbaKey;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicIsize, Ordering},
};

#[cfg(target_os = "windows")]
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLACK_BRUSH, BeginPaint, DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DrawTextW, EndPaint, FillRect,
        GetStockObject, HBRUSH, InvalidateRect, PAINTSTRUCT, SetBkMode, SetTextColor, StretchDIBits, TRANSPARENT, UpdateWindow,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{VK_BACK, VK_DOWN, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP},
        WindowsAndMessaging::{
            CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DispatchMessageW, GWLP_USERDATA, GetClientRect, GetMessageW,
            GetWindowLongPtrW, IDC_ARROW, LoadCursorW, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SW_SHOW, SetWindowLongPtrW, SetWindowTextW,
            ShowWindow, TranslateMessage, WM_APP, WM_DESTROY, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WM_SIZE, WM_SYSKEYDOWN,
            WM_SYSKEYUP, WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        },
    },
};

const NATIVE_REPAINT_MESSAGE: u32 = {
    #[cfg(target_os = "windows")]
    {
        WM_APP + 1
    }

    #[cfg(not(target_os = "windows"))]
    {
        0
    }
};

pub fn run_native_desktop_shell(
    app_title: &str,
    launch_options: DesktopLaunchOptions,
) -> Result<()> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = app_title;
        let _ = launch_options;
        return Err(anyhow!(
            "The native desktop shell is currently Windows-only. Use --desktop-shell egui on this platform."
        ));
    }

    #[cfg(target_os = "windows")]
    {
        run_native_desktop_shell_windows(app_title, launch_options)
    }
}

#[cfg(target_os = "windows")]
struct NativeDesktopShellWindowState {
    app_title: String,
    window_handle: Arc<AtomicIsize>,
    desktop_app_state: Arc<RwLock<DesktopAppState>>,
    displayed_frame_serial: Option<u64>,
    packed_display_buffer: Vec<u32>,
    pressed_keys_mask: u16,
}

#[cfg(target_os = "windows")]
fn run_native_desktop_shell_windows(
    app_title: &str,
    launch_options: DesktopLaunchOptions,
) -> Result<()> {
    let window_handle = Arc::new(AtomicIsize::new(0));
    let repaint_signal = DesktopRepaintSignal::new({
        let window_handle = Arc::clone(&window_handle);
        move || {
            let hwnd = window_handle.load(Ordering::Relaxed) as HWND;
            if !hwnd.is_null() {
                unsafe {
                    PostMessageW(hwnd, NATIVE_REPAINT_MESSAGE, 0, 0);
                }
            }
        }
    });

    let desktop_app_state = Arc::new(RwLock::new(DesktopAppState::load_with_launch_options(repaint_signal, launch_options)));
    let window_state = Box::new(NativeDesktopShellWindowState {
        app_title: app_title.to_string(),
        window_handle,
        desktop_app_state,
        displayed_frame_serial: None,
        packed_display_buffer: new_packed_client_display_buffer(),
        pressed_keys_mask: 0,
    });

    let class_name = to_wide_null("DolrusNativeDesktopShellWindow");
    let window_title = to_wide_null(app_title);
    let hinstance = unsafe { GetModuleHandleW(null()) };
    if hinstance.is_null() {
        return Err(anyhow!("GetModuleHandleW failed while starting the native desktop shell."));
    }

    let window_class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(native_desktop_shell_window_procedure),
        hInstance: hinstance,
        lpszClassName: class_name.as_ptr(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        ..unsafe { std::mem::zeroed() }
    };

    if unsafe { RegisterClassW(&window_class) } == 0 {
        return Err(anyhow!("RegisterClassW failed while starting the native desktop shell."));
    }

    let window_state_pointer = Box::into_raw(window_state);
    let window_handle = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1280,
            840,
            null_mut(),
            null_mut(),
            hinstance,
            window_state_pointer.cast::<c_void>(),
        )
    };
    if window_handle.is_null() {
        unsafe {
            drop(Box::from_raw(window_state_pointer));
        }
        return Err(anyhow!("CreateWindowExW failed while starting the native desktop shell."));
    }

    unsafe {
        ShowWindow(window_handle, SW_SHOW);
        UpdateWindow(window_handle);
        InvalidateRect(window_handle, null(), 0);
    }

    let mut message: MSG = unsafe { std::mem::zeroed() };
    loop {
        let message_result = unsafe { GetMessageW(&mut message, null_mut(), 0, 0) };
        if message_result == -1 {
            return Err(anyhow!("GetMessageW failed while running the native desktop shell."));
        }
        if message_result == 0 {
            break;
        }

        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }

    Ok(())
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn native_desktop_shell_window_procedure(
    window_handle: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCCREATE => {
            let create_struct = lparam as *const CREATESTRUCTW;
            if create_struct.is_null() {
                return 0;
            }

            let window_state_pointer = unsafe { (*create_struct).lpCreateParams as *mut NativeDesktopShellWindowState };
            if window_state_pointer.is_null() {
                return 0;
            }

            unsafe {
                SetWindowLongPtrW(window_handle, GWLP_USERDATA, window_state_pointer as isize);
                (*window_state_pointer)
                    .window_handle
                    .store(window_handle as isize, Ordering::Relaxed);
            }
            1
        }
        WM_PAINT => {
            paint_native_desktop_shell_window(window_handle);
            0
        }
        WM_SIZE | NATIVE_REPAINT_MESSAGE => {
            update_native_desktop_shell_state(window_handle);
            unsafe {
                InvalidateRect(window_handle, null(), 0);
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            update_native_shell_key_state(window_handle, wparam as u32, true);
            0
        }
        WM_KEYUP | WM_SYSKEYUP => {
            update_native_shell_key_state(window_handle, wparam as u32, false);
            0
        }
        WM_KILLFOCUS => {
            clear_native_shell_pressed_keys(window_handle);
            0
        }
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        WM_NCDESTROY => {
            let window_state_pointer = unsafe { GetWindowLongPtrW(window_handle, GWLP_USERDATA) } as *mut NativeDesktopShellWindowState;
            if !window_state_pointer.is_null() {
                unsafe {
                    SetWindowLongPtrW(window_handle, GWLP_USERDATA, 0);
                    drop(Box::from_raw(window_state_pointer));
                }
            }

            unsafe { DefWindowProcW(window_handle, message, wparam, lparam) }
        }
        _ => unsafe { DefWindowProcW(window_handle, message, wparam, lparam) },
    }
}

#[cfg(target_os = "windows")]
fn update_native_desktop_shell_state(window_handle: HWND) {
    let Some(window_state) = native_window_state_mut(window_handle) else {
        return;
    };

    if let Ok(mut desktop_app_state) = window_state.desktop_app_state.write() {
        desktop_app_state.advance_gba_session();
    }

    let launched_entry_name = {
        let desktop_app_state = match window_state.desktop_app_state.read() {
            Ok(desktop_app_state) => desktop_app_state,
            Err(_) => return,
        };

        desktop_app_state
            .launched_entry()
            .map(|entry| entry.name.clone())
            .unwrap_or_else(|| "No Game Loaded".to_string())
    };
    let window_title = to_wide_null(&format!("{} [native] - {}", window_state.app_title, launched_entry_name));
    unsafe {
        SetWindowTextW(window_handle, window_title.as_ptr());
    }
}

#[cfg(target_os = "windows")]
fn paint_native_desktop_shell_window(window_handle: HWND) {
    let Some(window_state) = native_window_state_mut(window_handle) else {
        return;
    };

    let mut paint_struct: PAINTSTRUCT = unsafe { std::mem::zeroed() };
    let device_context = unsafe { BeginPaint(window_handle, &mut paint_struct) };
    if device_context.is_null() {
        return;
    }

    let mut client_rect: RECT = unsafe { std::mem::zeroed() };
    unsafe {
        GetClientRect(window_handle, &mut client_rect);
    }
    let client_width = (client_rect.right - client_rect.left).max(1);
    let client_height = (client_rect.bottom - client_rect.top).max(1);

    let (frame_serial, visible_frame, status_text) = {
        let desktop_app_state = match window_state.desktop_app_state.read() {
            Ok(desktop_app_state) => desktop_app_state,
            Err(_) => {
                unsafe {
                    EndPaint(window_handle, &paint_struct);
                }
                return;
            }
        };

        let visible_frame_state = desktop_app_state.with_gba_frame_state(|frame_serial, visible_frame| (frame_serial, Arc::clone(visible_frame)));
        let status_text = if let Some(launched_entry) = desktop_app_state.launched_entry() {
            format!("Launching {}...", launched_entry.name)
        } else {
            "Launch with --boot <rom-path> or use --desktop-shell egui for the full launcher.".to_string()
        };
        match visible_frame_state {
            Some((frame_serial, visible_frame)) => (Some(frame_serial), Some(visible_frame), status_text),
            None => (None, None, status_text),
        }
    };

    if let (Some(frame_serial), Some(visible_frame)) = (frame_serial, visible_frame.as_ref()) {
        if window_state.displayed_frame_serial != Some(frame_serial) {
            sync_packed_client_display_buffer_from_visible_frame(&mut window_state.packed_display_buffer, visible_frame);
            window_state.displayed_frame_serial = Some(frame_serial);
        }
    }

    let viewport_width = 240i32;
    let viewport_height = 160i32;
    let scale = ((client_width as f32) / viewport_width as f32).min((client_height as f32) / viewport_height as f32);
    let scaled_width = ((viewport_width as f32) * scale).max(1.0) as i32;
    let scaled_height = ((viewport_height as f32) * scale).max(1.0) as i32;
    let viewport_left = (client_width - scaled_width) / 2;
    let viewport_top = (client_height - scaled_height) / 2;

    let bitmap_info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: viewport_width,
            biHeight: -viewport_height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..unsafe { std::mem::zeroed() }
        },
        ..unsafe { std::mem::zeroed() }
    };

    unsafe {
        let black_brush = GetStockObject(BLACK_BRUSH) as HBRUSH;
        FillRect(device_context, &client_rect, black_brush);
    }

    if visible_frame.is_some() {
        unsafe {
            StretchDIBits(
                device_context,
                viewport_left,
                viewport_top,
                scaled_width,
                scaled_height,
                0,
                0,
                viewport_width,
                viewport_height,
                window_state.packed_display_buffer.as_ptr().cast::<c_void>(),
                &bitmap_info,
                DIB_RGB_COLORS,
                windows_sys::Win32::Graphics::Gdi::SRCCOPY,
            );
        }
    } else {
        let mut text_rect = client_rect;
        let status_text = to_wide_null(&status_text);
        unsafe {
            SetBkMode(device_context, TRANSPARENT as i32);
            SetTextColor(device_context, 0x00D0D0D0);
            DrawTextW(device_context, status_text.as_ptr(), -1, &mut text_rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
    }

    unsafe {
        EndPaint(window_handle, &paint_struct);
    }
}

#[cfg(target_os = "windows")]
fn update_native_shell_key_state(
    window_handle: HWND,
    virtual_key: u32,
    is_pressed: bool,
) {
    let Some(window_state) = native_window_state_mut(window_handle) else {
        return;
    };
    let Some(gba_key_mask) = gba_key_mask_for_virtual_key(virtual_key) else {
        return;
    };

    if is_pressed {
        window_state.pressed_keys_mask |= gba_key_mask;
    } else {
        window_state.pressed_keys_mask &= !gba_key_mask;
    }

    if let Ok(mut desktop_app_state) = window_state.desktop_app_state.write() {
        desktop_app_state.set_gba_pressed_keys_mask(window_state.pressed_keys_mask);
    }
}

#[cfg(target_os = "windows")]
fn clear_native_shell_pressed_keys(window_handle: HWND) {
    let Some(window_state) = native_window_state_mut(window_handle) else {
        return;
    };
    window_state.pressed_keys_mask = 0;
    if let Ok(mut desktop_app_state) = window_state.desktop_app_state.write() {
        desktop_app_state.set_gba_pressed_keys_mask(0);
    }
}

#[cfg(target_os = "windows")]
fn gba_key_mask_for_virtual_key(virtual_key: u32) -> Option<u16> {
    match virtual_key {
        0x5A => Some(GbaKey::A.bit_mask()),
        0x58 => Some(GbaKey::B.bit_mask()),
        0x41 => Some(GbaKey::L.bit_mask()),
        0x53 => Some(GbaKey::R.bit_mask()),
        value if value == u32::from(VK_BACK) => Some(GbaKey::Select.bit_mask()),
        value if value == u32::from(VK_RETURN) => Some(GbaKey::Start.bit_mask()),
        value if value == u32::from(VK_RIGHT) => Some(GbaKey::Right.bit_mask()),
        value if value == u32::from(VK_LEFT) => Some(GbaKey::Left.bit_mask()),
        value if value == u32::from(VK_UP) => Some(GbaKey::Up.bit_mask()),
        value if value == u32::from(VK_DOWN) => Some(GbaKey::Down.bit_mask()),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
fn native_window_state_mut(window_handle: HWND) -> Option<&'static mut NativeDesktopShellWindowState> {
    let window_state_pointer = unsafe { GetWindowLongPtrW(window_handle, GWLP_USERDATA) } as *mut NativeDesktopShellWindowState;
    unsafe { window_state_pointer.as_mut() }
}

fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
