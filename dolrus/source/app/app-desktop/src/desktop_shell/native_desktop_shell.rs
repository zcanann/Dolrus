use crate::desktop_shell::native_gba_viewport_compositor::NativeGbaViewportCompositorCache;
use crate::desktop_shell::native_software_compositor::{NativeSoftwareCompositorRect, NativeSoftwareCompositorTarget};
use crate::models::{
    desktop::{
        desktop_app_state::{DesktopAppState, DesktopLaunchOptions},
        desktop_repaint_signal::DesktopRepaintSignal,
    },
    docking::{
        docking_manager::DockingManager,
        settings::dockable_window_settings::{DockSettingsConfig, DockableWindowSettings},
    },
};
use crate::views::{
    game_library::game_library_view::GameLibraryView, output::output_view::OutputView, settings::settings_view::SettingsView,
    viewport::viewport_view::ViewportView,
};
use anyhow::{Result, anyhow};
use emulation_gba_input::GbaKey;
use runtime_gba_session::RuntimeGbaLinkedSessionPublishedFrame;
use smallvec::SmallVec;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicIsize, Ordering},
};

#[cfg(target_os = "windows")]
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLACK_BRUSH, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateSolidBrush, DIB_RGB_COLORS,
        DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetStockObject, HBITMAP, HBRUSH, HDC, HGDIOBJ,
        InvalidateRect, PAINTSTRUCT, SRCCOPY, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, UpdateWindow,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{VK_BACK, VK_DOWN, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP},
        WindowsAndMessaging::{
            CREATESTRUCTW, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DispatchMessageW, GWLP_USERDATA, GetClientRect,
            GetMessageW, GetWindowLongPtrW, IDC_ARROW, LoadCursorW, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SW_SHOW, SetWindowLongPtrW,
            SetWindowTextW, ShowWindow, TranslateMessage, WM_APP, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDBLCLK,
            WM_LBUTTONDOWN, WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WM_SIZE, WM_SYSKEYDOWN, WM_SYSKEYUP, WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        },
    },
};

const PANEL_BACKGROUND_COLOR: u32 = rgb_color(0x18, 0x1B, 0x22);
const PANEL_HEADER_COLOR: u32 = rgb_color(0x23, 0x28, 0x33);
const PANEL_TAB_ACTIVE_COLOR: u32 = rgb_color(0x2F, 0x81, 0xF7);
const PANEL_TAB_INACTIVE_COLOR: u32 = rgb_color(0x30, 0x35, 0x40);
const PANEL_SELECTION_COLOR: u32 = rgb_color(0x23, 0x44, 0x66);
const PANEL_TEXT_COLOR: u32 = rgb_color(0xD0, 0xD7, 0xDE);
const PANEL_MUTED_TEXT_COLOR: u32 = rgb_color(0x8B, 0x94, 0x9E);
const PANEL_ACCENT_TEXT_COLOR: u32 = rgb_color(0x8A, 0xD9, 0xFF);
const VIEWPORT_BACKGROUND_COLOR: u32 = rgb_color(0x00, 0x00, 0x00);
const TOOLBAR_BACKGROUND_COLOR: u32 = rgb_color(0x11, 0x15, 0x1C);
const TOOLBAR_BUTTON_COLOR: u32 = rgb_color(0x2B, 0x31, 0x3B);
const TOOLBAR_BUTTON_ACTIVE_COLOR: u32 = rgb_color(0x35, 0x6E, 0xA9);
const PANEL_HEADER_HEIGHT: i32 = 30;
const TOOLBAR_HEIGHT: i32 = 38;
const PANEL_PADDING: i32 = 8;
const GAME_LIBRARY_ROW_HEIGHT: i32 = 22;
const OUTPUT_ROW_HEIGHT: i32 = 18;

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
    docking_manager: DockingManager,
    shell_backbuffer: Option<NativeDesktopShellBackbuffer>,
    ui_backbuffer: Option<NativeDesktopShellBackbuffer>,
    last_window_title: String,
    ui_dirty: bool,
    cached_ui_state_serial: Option<u64>,
    viewport_presentation_state: NativeViewportPresentationState,
    viewport_compositor_cache: NativeGbaViewportCompositorCache,
    pressed_keys_mask: u16,
    hit_targets: Vec<NativeDesktopShellHitTarget>,
}

#[cfg(target_os = "windows")]
struct NativeDesktopShellBackbuffer {
    device_context: HDC,
    bitmap_handle: HBITMAP,
    bitmap_pixels: *mut u32,
    previous_bitmap_handle: HGDIOBJ,
    width: i32,
    height: i32,
}

#[cfg(target_os = "windows")]
#[derive(Clone)]
struct NativeDesktopShellHitTarget {
    rect: NativeShellRect,
    action: NativeDesktopShellHitAction,
}

#[cfg(target_os = "windows")]
#[derive(Clone)]
enum NativeDesktopShellHitAction {
    RefreshGameLibrary,
    OpenParentGameLibraryFolder,
    ResetGameLibraryPath,
    ResetDockLayout,
    ToggleWindowVisibility { window_identifier: String },
    SelectDockTab { window_identifier: String },
    SelectLibraryEntry { entry_path: PathBuf },
    ActivateLibraryEntry { entry_path: PathBuf },
}

#[cfg(target_os = "windows")]
#[derive(Clone)]
struct NativeDesktopShellSnapshot {
    current_game_library_path: String,
    live_gba_session_machine_count: usize,
    output_messages: Vec<String>,
    game_library_entries: Vec<NativeDesktopShellLibraryEntrySnapshot>,
    selected_entry_path: Option<PathBuf>,
    launched_entry_name: Option<String>,
}

#[cfg(target_os = "windows")]
#[derive(Clone)]
struct NativeDesktopShellLibraryEntrySnapshot {
    name: String,
    path: PathBuf,
    is_directory: bool,
    is_parent_navigation: bool,
}

#[cfg(target_os = "windows")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NativeShellRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[cfg(target_os = "windows")]
#[derive(Clone, Copy, Default)]
struct NativeViewportPresentationState {
    panel_rect: Option<NativeShellRect>,
    destination_rect: Option<NativeShellRect>,
    has_visible_frame: bool,
}

#[cfg(target_os = "windows")]
impl NativeShellRect {
    const fn width(self) -> i32 {
        self.right - self.left
    }

    const fn height(self) -> i32 {
        self.bottom - self.top
    }

    const fn contains(
        self,
        x: i32,
        y: i32,
    ) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    const fn contains_rect(
        self,
        other: Self,
    ) -> bool {
        other.left >= self.left && other.top >= self.top && other.right <= self.right && other.bottom <= self.bottom
    }

    const fn translate(
        self,
        x_offset: i32,
        y_offset: i32,
    ) -> Self {
        Self {
            left: self.left + x_offset,
            top: self.top + y_offset,
            right: self.right + x_offset,
            bottom: self.bottom + y_offset,
        }
    }

    const fn shrink(
        self,
        amount: i32,
    ) -> Self {
        Self {
            left: self.left + amount,
            top: self.top + amount,
            right: self.right - amount,
            bottom: self.bottom - amount,
        }
    }

    const fn inset(
        self,
        horizontal_amount: i32,
        vertical_amount: i32,
    ) -> Self {
        Self {
            left: self.left + horizontal_amount,
            top: self.top + vertical_amount,
            right: self.right - horizontal_amount,
            bottom: self.bottom - vertical_amount,
        }
    }

    fn split_top(
        self,
        height: i32,
    ) -> (Self, Self) {
        let split_top = Self {
            left: self.left,
            top: self.top,
            right: self.right,
            bottom: self.top + height.min(self.height()),
        };
        let split_bottom = Self {
            left: self.left,
            top: split_top.bottom,
            right: self.right,
            bottom: self.bottom,
        };
        (split_top, split_bottom)
    }

    const fn to_rect(self) -> RECT {
        RECT {
            left: self.left,
            top: self.top,
            right: self.right,
            bottom: self.bottom,
        }
    }

    fn from_layout(window_rect: (f32, f32, f32, f32)) -> Self {
        let (x, y, width, height) = window_rect;
        Self {
            left: x.round() as i32,
            top: y.round() as i32,
            right: (x + width).round() as i32,
            bottom: (y + height).round() as i32,
        }
    }
}

#[cfg(target_os = "windows")]
impl NativeViewportPresentationState {
    const fn steady_playback_rect(self) -> Option<NativeShellRect> {
        if let Some(destination_rect) = self.destination_rect {
            Some(destination_rect)
        } else {
            self.panel_rect
        }
    }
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
        docking_manager: DockingManager::new(DockableWindowSettings::get_dock_layout_settings()),
        shell_backbuffer: None,
        ui_backbuffer: None,
        last_window_title: String::new(),
        ui_dirty: true,
        cached_ui_state_serial: None,
        viewport_presentation_state: NativeViewportPresentationState::default(),
        viewport_compositor_cache: NativeGbaViewportCompositorCache::default(),
        pressed_keys_mask: 0,
        hit_targets: Vec::new(),
    });

    let class_name = to_wide_null("DolrusNativeDesktopShellWindow");
    let window_title = to_wide_null(app_title);
    let hinstance = unsafe { GetModuleHandleW(null()) };
    if hinstance.is_null() {
        return Err(anyhow!("GetModuleHandleW failed while starting the native desktop shell."));
    }

    let window_class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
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
        WM_ERASEBKGND => 1,
        WM_SIZE => {
            update_native_desktop_shell_state(window_handle);
            if let Some(window_state) = native_window_state_mut(window_handle) {
                mark_native_shell_ui_dirty(window_state);
            }
            unsafe {
                InvalidateRect(window_handle, null(), 0);
            }
            0
        }
        NATIVE_REPAINT_MESSAGE => {
            update_native_desktop_shell_state(window_handle);
            invalidate_native_desktop_shell_window(window_handle);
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
        WM_LBUTTONDOWN => {
            handle_native_shell_mouse_click(window_handle, lparam, false);
            0
        }
        WM_LBUTTONDBLCLK => {
            handle_native_shell_mouse_click(window_handle, lparam, true);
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
                    destroy_native_desktop_shell_backbuffer(&mut (*window_state_pointer).shell_backbuffer);
                    destroy_native_desktop_shell_backbuffer(&mut (*window_state_pointer).ui_backbuffer);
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

    let mut client_rect: RECT = unsafe { std::mem::zeroed() };
    unsafe {
        GetClientRect(window_handle, &mut client_rect);
    }
    let client_rect_native = NativeShellRect {
        left: client_rect.left,
        top: client_rect.top,
        right: client_rect.right,
        bottom: client_rect.bottom,
    };
    let (_, _panel_rect) = client_rect_native.split_top(TOOLBAR_HEIGHT);
    window_state
        .docking_manager
        .get_main_window_layout_mut()
        .set_available_size(
            (client_rect.right - client_rect.left).max(0) as f32,
            (client_rect.bottom - client_rect.top - TOOLBAR_HEIGHT).max(0) as f32,
        );
    window_state.docking_manager.prepare_for_presentation();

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
    let window_title = format!("{} [native] - {}", window_state.app_title, launched_entry_name);
    if window_state.last_window_title != window_title {
        let wide_window_title = to_wide_null(&window_title);
        unsafe {
            SetWindowTextW(window_handle, wide_window_title.as_ptr());
        }
        window_state.last_window_title = window_title;
    }
}

#[cfg(target_os = "windows")]
fn mark_native_shell_ui_dirty(window_state: &mut NativeDesktopShellWindowState) {
    window_state.ui_dirty = true;
    window_state.cached_ui_state_serial = None;
}

#[cfg(target_os = "windows")]
fn invalidate_native_desktop_shell_window(window_handle: HWND) {
    let repaint_rect = native_window_state_mut(window_handle).and_then(|window_state| {
        let ui_state_changed = window_state
            .desktop_app_state
            .read()
            .ok()
            .map(|desktop_app_state| desktop_app_state.ui_state_serial())
            != window_state.cached_ui_state_serial;
        let viewport_has_visible_frame_changed = window_state
            .desktop_app_state
            .read()
            .ok()
            .map(|desktop_app_state| desktop_app_state.with_gba_frame_states(|_, _| true).is_some())
            != Some(window_state.viewport_presentation_state.has_visible_frame);
        if window_state.ui_dirty || ui_state_changed || viewport_has_visible_frame_changed {
            None
        } else {
            window_state
                .viewport_presentation_state
                .steady_playback_rect()
                .map(NativeShellRect::to_rect)
        }
    });

    unsafe {
        match repaint_rect {
            Some(repaint_rect) => InvalidateRect(window_handle, &repaint_rect, 0),
            None => InvalidateRect(window_handle, null(), 0),
        };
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
    let client_rect_native = NativeShellRect {
        left: client_rect.left,
        top: client_rect.top,
        right: client_rect.right,
        bottom: client_rect.bottom,
    };
    let paint_rect = native_shell_rect_from_rect(paint_struct.rcPaint)
        .and_then(|paint_rect| paint_rect.intersect(client_rect_native))
        .unwrap_or(client_rect_native);
    if client_rect_native.width() <= 0 || client_rect_native.height() <= 0 {
        unsafe {
            EndPaint(window_handle, &paint_struct);
        }
        return;
    }

    let (published_frames, ui_state_serial, shell_snapshot) = {
        let desktop_app_state = match window_state.desktop_app_state.read() {
            Ok(desktop_app_state) => desktop_app_state,
            Err(_) => {
                unsafe {
                    EndPaint(window_handle, &paint_struct);
                }
                return;
            }
        };

        let published_frames = desktop_app_state.with_gba_frame_states(|frame_serial, published_frames| {
            let mut cloned_published_frames = SmallVec::<[Arc<RuntimeGbaLinkedSessionPublishedFrame>; 4]>::new();
            cloned_published_frames.extend(published_frames.iter().cloned());
            (frame_serial, cloned_published_frames)
        });
        let ui_state_serial = desktop_app_state.ui_state_serial();
        let has_visible_frame = published_frames.is_some();
        let viewport_has_visible_frame_changed = window_state.viewport_presentation_state.has_visible_frame != has_visible_frame;
        let should_refresh_ui_snapshot =
            window_state.ui_dirty || window_state.cached_ui_state_serial != Some(ui_state_serial) || viewport_has_visible_frame_changed;
        let shell_snapshot = should_refresh_ui_snapshot.then(|| NativeDesktopShellSnapshot {
            current_game_library_path: desktop_app_state.game_library_path().to_string(),
            live_gba_session_machine_count: desktop_app_state.live_gba_session_machine_count(),
            output_messages: desktop_app_state
                .output_entries()
                .iter()
                .map(|entry| entry.message.clone())
                .collect(),
            game_library_entries: desktop_app_state
                .game_library_entries()
                .iter()
                .map(|entry| NativeDesktopShellLibraryEntrySnapshot {
                    name: entry.name.clone(),
                    path: entry.path.clone(),
                    is_directory: entry.is_directory,
                    is_parent_navigation: entry.is_parent_navigation,
                })
                .collect(),
            selected_entry_path: desktop_app_state
                .selected_entry()
                .map(|entry| entry.path.clone()),
            launched_entry_name: desktop_app_state
                .launched_entry()
                .map(|entry| entry.name.clone()),
        });
        (published_frames, ui_state_serial, shell_snapshot)
    };

    let Some(backbuffer_device_context) =
        ensure_native_desktop_shell_backbuffer(window_state, device_context, client_rect_native.width(), client_rect_native.height(), false)
    else {
        unsafe {
            EndPaint(window_handle, &paint_struct);
        }
        return;
    };
    let Some(ui_backbuffer_device_context) =
        ensure_native_desktop_shell_backbuffer(window_state, device_context, client_rect_native.width(), client_rect_native.height(), true)
    else {
        unsafe {
            EndPaint(window_handle, &paint_struct);
        }
        return;
    };

    if let Some(shell_snapshot) = shell_snapshot.as_ref() {
        unsafe {
            let black_brush = GetStockObject(BLACK_BRUSH) as HBRUSH;
            FillRect(ui_backbuffer_device_context, &client_rect, black_brush);
        }

        window_state.hit_targets.clear();
        let (toolbar_rect, panel_rect) = client_rect_native.split_top(TOOLBAR_HEIGHT);
        fill_rect(ui_backbuffer_device_context, toolbar_rect, TOOLBAR_BACKGROUND_COLOR);
        render_native_toolbar(window_state, ui_backbuffer_device_context, toolbar_rect);
        let mut viewport_panel_rect = None;
        let mut viewport_destination_rect = None;
        render_native_desktop_shell_panels(
            window_state,
            ui_backbuffer_device_context,
            panel_rect,
            shell_snapshot,
            published_frames.is_some(),
            &mut viewport_panel_rect,
            &mut viewport_destination_rect,
        );
        window_state.viewport_presentation_state = NativeViewportPresentationState {
            panel_rect: viewport_panel_rect,
            destination_rect: viewport_destination_rect,
            has_visible_frame: published_frames.is_some(),
        };
        window_state.cached_ui_state_serial = Some(ui_state_serial);
        window_state.ui_dirty = false;
    }

    composite_native_desktop_shell_surfaces(
        window_state,
        published_frames
            .as_ref()
            .map(|(_, published_frames)| published_frames.as_slice()),
        shell_snapshot.is_some(),
        paint_rect,
    );

    present_native_desktop_shell_backbuffer(window_state, device_context, paint_rect, backbuffer_device_context);

    unsafe {
        EndPaint(window_handle, &paint_struct);
    }
}

#[cfg(target_os = "windows")]
fn ensure_native_desktop_shell_backbuffer(
    window_state: &mut NativeDesktopShellWindowState,
    target_device_context: HDC,
    width: i32,
    height: i32,
    use_ui_backbuffer: bool,
) -> Option<HDC> {
    let shell_backbuffer = if use_ui_backbuffer {
        &mut window_state.ui_backbuffer
    } else {
        &mut window_state.shell_backbuffer
    };
    if width <= 0 || height <= 0 {
        return None;
    }

    if let Some(shell_backbuffer) = shell_backbuffer.as_ref() {
        if shell_backbuffer.width == width && shell_backbuffer.height == height {
            return Some(shell_backbuffer.device_context);
        }
    }

    destroy_native_desktop_shell_backbuffer(shell_backbuffer);

    let memory_device_context = unsafe { CreateCompatibleDC(target_device_context) };
    if memory_device_context.is_null() {
        return None;
    }

    let bitmap_info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..unsafe { std::mem::zeroed() }
        },
        ..unsafe { std::mem::zeroed() }
    };
    let mut bitmap_bits: *mut c_void = null_mut();
    let bitmap_handle = unsafe { CreateDIBSection(target_device_context, &bitmap_info, DIB_RGB_COLORS, &mut bitmap_bits, null_mut(), 0) };
    if bitmap_handle.is_null() {
        unsafe {
            DeleteDC(memory_device_context);
        }
        return None;
    }

    let previous_bitmap_handle = unsafe { SelectObject(memory_device_context, bitmap_handle as HGDIOBJ) };
    if previous_bitmap_handle.is_null() {
        unsafe {
            DeleteObject(bitmap_handle as _);
            DeleteDC(memory_device_context);
        }
        return None;
    }

    *shell_backbuffer = Some(NativeDesktopShellBackbuffer {
        device_context: memory_device_context,
        bitmap_handle,
        bitmap_pixels: bitmap_bits.cast::<u32>(),
        previous_bitmap_handle,
        width,
        height,
    });

    Some(memory_device_context)
}

#[cfg(target_os = "windows")]
fn destroy_native_desktop_shell_backbuffer(shell_backbuffer: &mut Option<NativeDesktopShellBackbuffer>) {
    let Some(shell_backbuffer) = shell_backbuffer.take() else {
        return;
    };

    if !shell_backbuffer.previous_bitmap_handle.is_null() {
        unsafe {
            SelectObject(shell_backbuffer.device_context, shell_backbuffer.previous_bitmap_handle);
        }
    }
    if !shell_backbuffer.bitmap_handle.is_null() {
        unsafe {
            DeleteObject(shell_backbuffer.bitmap_handle as _);
        }
    }
    if !shell_backbuffer.device_context.is_null() {
        unsafe {
            DeleteDC(shell_backbuffer.device_context);
        }
    }
}

#[cfg(target_os = "windows")]
fn present_native_desktop_shell_backbuffer(
    window_state: &NativeDesktopShellWindowState,
    device_context: HDC,
    paint_rect: NativeShellRect,
    backbuffer_device_context: HDC,
) {
    if window_state.shell_backbuffer.is_none() {
        return;
    }

    unsafe {
        BitBlt(
            device_context,
            paint_rect.left,
            paint_rect.top,
            paint_rect.width(),
            paint_rect.height(),
            backbuffer_device_context,
            paint_rect.left,
            paint_rect.top,
            SRCCOPY,
        );
    }
}

#[cfg(target_os = "windows")]
fn composite_native_desktop_shell_surfaces(
    window_state: &mut NativeDesktopShellWindowState,
    published_frames: Option<&[Arc<RuntimeGbaLinkedSessionPublishedFrame>]>,
    copy_full_ui_surface: bool,
    paint_rect: NativeShellRect,
) {
    let (Some(shell_backbuffer), Some(ui_backbuffer)) = (window_state.shell_backbuffer.as_mut(), window_state.ui_backbuffer.as_ref()) else {
        return;
    };
    if let Some(cached_ui_copy_rect) = resolve_cached_ui_copy_rect(
        paint_rect,
        window_state.viewport_presentation_state,
        published_frames.is_some(),
        copy_full_ui_surface,
        NativeShellRect {
            left: 0,
            top: 0,
            right: shell_backbuffer.width,
            bottom: shell_backbuffer.height,
        },
    ) {
        unsafe {
            BitBlt(
                shell_backbuffer.device_context,
                cached_ui_copy_rect.left,
                cached_ui_copy_rect.top,
                cached_ui_copy_rect.width(),
                cached_ui_copy_rect.height(),
                ui_backbuffer.device_context,
                cached_ui_copy_rect.left,
                cached_ui_copy_rect.top,
                SRCCOPY,
            );
        }
    }

    if let Some(published_frames) = published_frames {
        render_native_viewport_frame(window_state, published_frames, paint_rect);
    }
}

#[cfg(target_os = "windows")]
fn resolve_cached_ui_copy_rect(
    paint_rect: NativeShellRect,
    viewport_presentation_state: NativeViewportPresentationState,
    has_published_frame: bool,
    copy_full_ui_surface: bool,
    shell_bounds: NativeShellRect,
) -> Option<NativeShellRect> {
    if copy_full_ui_surface {
        return paint_rect.intersect(shell_bounds);
    }

    if has_published_frame
        && viewport_presentation_state
            .destination_rect
            .is_some_and(|destination_rect| destination_rect.contains_rect(paint_rect))
    {
        return None;
    }

    viewport_presentation_state
        .steady_playback_rect()
        .unwrap_or(shell_bounds)
        .intersect(paint_rect)
}

#[cfg(target_os = "windows")]
fn native_compositor_target_for_backbuffer(backbuffer: &mut NativeDesktopShellBackbuffer) -> NativeSoftwareCompositorTarget<'_> {
    NativeSoftwareCompositorTarget {
        pixels: unsafe { std::slice::from_raw_parts_mut(backbuffer.bitmap_pixels, backbuffer.width as usize * backbuffer.height as usize) },
        width: backbuffer.width as usize,
        height: backbuffer.height as usize,
        stride: backbuffer.width as usize,
    }
}

#[cfg(target_os = "windows")]
fn native_compositor_rect_from_shell_rect(rect: NativeShellRect) -> NativeSoftwareCompositorRect {
    NativeSoftwareCompositorRect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

#[cfg(target_os = "windows")]
fn render_native_desktop_shell_panels(
    window_state: &mut NativeDesktopShellWindowState,
    device_context: windows_sys::Win32::Graphics::Gdi::HDC,
    client_rect: NativeShellRect,
    shell_snapshot: &NativeDesktopShellSnapshot,
    has_visible_frame: bool,
    viewport_panel_rect: &mut Option<NativeShellRect>,
    viewport_destination_rect: &mut Option<NativeShellRect>,
) {
    let mut active_window_identifiers = window_state.docking_manager.get_all_child_window_ids();
    active_window_identifiers.retain(|window_identifier| {
        window_state
            .docking_manager
            .get_node_by_id(window_identifier)
            .is_some_and(|dock_node| dock_node.is_visible())
            && window_state.docking_manager.get_active_tab(window_identifier) == *window_identifier
    });

    for window_identifier in active_window_identifiers {
        let Some(window_rect) = window_state
            .docking_manager
            .find_window_rect(&window_identifier)
        else {
            continue;
        };
        let panel_rect = NativeShellRect::from_layout(window_rect)
            .translate(client_rect.left, client_rect.top)
            .shrink(3);
        if panel_rect.width() <= 0 || panel_rect.height() <= 0 {
            continue;
        }

        fill_rect(device_context, panel_rect, PANEL_BACKGROUND_COLOR);
        let (header_rect, content_rect) = panel_rect.split_top(PANEL_HEADER_HEIGHT);
        fill_rect(device_context, header_rect, PANEL_HEADER_COLOR);
        render_native_panel_tabs(window_state, device_context, header_rect, &window_identifier);

        let content_rect = content_rect.shrink(PANEL_PADDING);
        if content_rect.width() <= 0 || content_rect.height() <= 0 {
            continue;
        }

        match window_identifier.as_str() {
            GameLibraryView::WINDOW_ID => {
                render_native_game_library_panel(window_state, device_context, content_rect, shell_snapshot);
            }
            OutputView::WINDOW_ID => {
                render_native_output_panel(device_context, content_rect, shell_snapshot);
            }
            SettingsView::WINDOW_ID => {
                render_native_settings_panel(device_context, content_rect, shell_snapshot);
            }
            ViewportView::WINDOW_ID => {
                render_native_viewport_panel(
                    device_context,
                    content_rect,
                    has_visible_frame,
                    shell_snapshot,
                    viewport_panel_rect,
                    viewport_destination_rect,
                );
            }
            _ => {
                draw_text_line(
                    device_context,
                    content_rect,
                    &window_identifier,
                    PANEL_MUTED_TEXT_COLOR,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn render_native_toolbar(
    window_state: &mut NativeDesktopShellWindowState,
    device_context: windows_sys::Win32::Graphics::Gdi::HDC,
    toolbar_rect: NativeShellRect,
) {
    let mut button_left = toolbar_rect.left + 8;
    for (label, hit_action, is_active) in [
        ("Refresh Library", NativeDesktopShellHitAction::RefreshGameLibrary, false),
        ("Up Folder", NativeDesktopShellHitAction::OpenParentGameLibraryFolder, false),
        ("Reset Path", NativeDesktopShellHitAction::ResetGameLibraryPath, false),
        ("Reset Layout", NativeDesktopShellHitAction::ResetDockLayout, false),
        (
            "Game Library",
            NativeDesktopShellHitAction::ToggleWindowVisibility {
                window_identifier: GameLibraryView::WINDOW_ID.to_string(),
            },
            window_is_visible(window_state, GameLibraryView::WINDOW_ID),
        ),
        (
            "Output",
            NativeDesktopShellHitAction::ToggleWindowVisibility {
                window_identifier: OutputView::WINDOW_ID.to_string(),
            },
            window_is_visible(window_state, OutputView::WINDOW_ID),
        ),
        (
            "Viewport",
            NativeDesktopShellHitAction::ToggleWindowVisibility {
                window_identifier: ViewportView::WINDOW_ID.to_string(),
            },
            window_is_visible(window_state, ViewportView::WINDOW_ID),
        ),
        (
            "Settings",
            NativeDesktopShellHitAction::ToggleWindowVisibility {
                window_identifier: SettingsView::WINDOW_ID.to_string(),
            },
            window_is_visible(window_state, SettingsView::WINDOW_ID),
        ),
    ] {
        let button_width = 12 + ((label.len() as i32) * 8);
        let button_rect = NativeShellRect {
            left: button_left,
            top: toolbar_rect.top + 6,
            right: (button_left + button_width).min(toolbar_rect.right - 8),
            bottom: toolbar_rect.bottom - 6,
        };
        if button_rect.width() <= 0 {
            break;
        }

        fill_rect(
            device_context,
            button_rect,
            if is_active { TOOLBAR_BUTTON_ACTIVE_COLOR } else { TOOLBAR_BUTTON_COLOR },
        );
        draw_text_line(
            device_context,
            button_rect.inset(8, 0),
            label,
            PANEL_TEXT_COLOR,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        window_state.hit_targets.push(NativeDesktopShellHitTarget {
            rect: button_rect,
            action: hit_action,
        });
        button_left = button_rect.right + 8;
    }
}

#[cfg(target_os = "windows")]
fn render_native_panel_tabs(
    window_state: &mut NativeDesktopShellWindowState,
    device_context: windows_sys::Win32::Graphics::Gdi::HDC,
    header_rect: NativeShellRect,
    active_window_identifier: &str,
) {
    let sibling_tabs = window_state
        .docking_manager
        .get_sibling_tab_ids(active_window_identifier, true);
    if sibling_tabs.is_empty() {
        draw_text_line(
            device_context,
            header_rect.inset(10, 0),
            native_window_display_name(active_window_identifier),
            PANEL_TEXT_COLOR,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        return;
    }

    let mut next_tab_left = header_rect.left + 8;
    for sibling_tab_identifier in sibling_tabs {
        let tab_rect = NativeShellRect {
            left: next_tab_left,
            top: header_rect.top + 4,
            right: (next_tab_left + 110).min(header_rect.right - 8),
            bottom: header_rect.bottom - 4,
        };
        if tab_rect.width() <= 0 {
            break;
        }

        let is_active_tab = sibling_tab_identifier == active_window_identifier;
        fill_rect(
            device_context,
            tab_rect,
            if is_active_tab { PANEL_TAB_ACTIVE_COLOR } else { PANEL_TAB_INACTIVE_COLOR },
        );
        draw_text_line(
            device_context,
            tab_rect.inset(8, 0),
            native_window_display_name(&sibling_tab_identifier),
            PANEL_TEXT_COLOR,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        if !is_active_tab {
            window_state.hit_targets.push(NativeDesktopShellHitTarget {
                rect: tab_rect,
                action: NativeDesktopShellHitAction::SelectDockTab {
                    window_identifier: sibling_tab_identifier.clone(),
                },
            });
        }

        next_tab_left = tab_rect.right + 6;
    }
}

#[cfg(target_os = "windows")]
fn render_native_settings_panel(
    device_context: windows_sys::Win32::Graphics::Gdi::HDC,
    content_rect: NativeShellRect,
    shell_snapshot: &NativeDesktopShellSnapshot,
) {
    let line_height = 22;
    let title_rect = NativeShellRect {
        left: content_rect.left,
        top: content_rect.top,
        right: content_rect.right,
        bottom: (content_rect.top + line_height).min(content_rect.bottom),
    };
    draw_text_line(
        device_context,
        title_rect,
        "Native shell settings",
        PANEL_TEXT_COLOR,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let path_label_rect = NativeShellRect {
        left: content_rect.left,
        top: title_rect.bottom + 8,
        right: content_rect.right,
        bottom: (title_rect.bottom + 8 + line_height).min(content_rect.bottom),
    };
    draw_text_line(
        device_context,
        path_label_rect,
        "Game library path:",
        PANEL_MUTED_TEXT_COLOR,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let path_value_rect = NativeShellRect {
        left: content_rect.left,
        top: path_label_rect.bottom + 2,
        right: content_rect.right,
        bottom: (path_label_rect.bottom + 2 + line_height).min(content_rect.bottom),
    };
    draw_text_line(
        device_context,
        path_value_rect,
        &shell_snapshot.current_game_library_path,
        PANEL_ACCENT_TEXT_COLOR,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let gba_count_label_rect = NativeShellRect {
        left: content_rect.left,
        top: path_value_rect.bottom + 10,
        right: content_rect.right,
        bottom: (path_value_rect.bottom + 10 + line_height).min(content_rect.bottom),
    };
    draw_text_line(
        device_context,
        gba_count_label_rect,
        "Live GBA consoles:",
        PANEL_MUTED_TEXT_COLOR,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let gba_count_value_rect = NativeShellRect {
        left: content_rect.left,
        top: gba_count_label_rect.bottom + 2,
        right: content_rect.right,
        bottom: (gba_count_label_rect.bottom + 2 + line_height).min(content_rect.bottom),
    };
    draw_text_line(
        device_context,
        gba_count_value_rect,
        &shell_snapshot.live_gba_session_machine_count.to_string(),
        PANEL_ACCENT_TEXT_COLOR,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let help_rect = NativeShellRect {
        left: content_rect.left,
        top: gba_count_value_rect.bottom + 12,
        right: content_rect.right,
        bottom: (gba_count_value_rect.bottom + 12 + line_height).min(content_rect.bottom),
    };
    draw_text_line(
        device_context,
        help_rect,
        "Use the toolbar to refresh, move up, reset the path, or reset the dock layout.",
        PANEL_MUTED_TEXT_COLOR,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
}

#[cfg(target_os = "windows")]
fn render_native_game_library_panel(
    window_state: &mut NativeDesktopShellWindowState,
    device_context: windows_sys::Win32::Graphics::Gdi::HDC,
    content_rect: NativeShellRect,
    shell_snapshot: &NativeDesktopShellSnapshot,
) {
    let path_rect = NativeShellRect {
        left: content_rect.left,
        top: content_rect.top,
        right: content_rect.right,
        bottom: (content_rect.top + GAME_LIBRARY_ROW_HEIGHT).min(content_rect.bottom),
    };
    draw_text_line(
        device_context,
        path_rect,
        &shell_snapshot.current_game_library_path,
        PANEL_MUTED_TEXT_COLOR,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let content_rect = NativeShellRect {
        left: content_rect.left,
        top: (path_rect.bottom + 6).min(content_rect.bottom),
        right: content_rect.right,
        bottom: content_rect.bottom,
    };
    if content_rect.height() <= 0 {
        return;
    }

    if shell_snapshot.game_library_entries.is_empty() {
        draw_text_line(
            device_context,
            content_rect,
            "No files found in the configured game library path.",
            PANEL_MUTED_TEXT_COLOR,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        return;
    }

    let visible_row_capacity = (content_rect.height() / GAME_LIBRARY_ROW_HEIGHT).max(1) as usize;
    for (entry_index, game_library_entry) in shell_snapshot
        .game_library_entries
        .iter()
        .take(visible_row_capacity)
        .enumerate()
    {
        let row_top = content_rect.top + (entry_index as i32 * GAME_LIBRARY_ROW_HEIGHT);
        let row_rect = NativeShellRect {
            left: content_rect.left,
            top: row_top,
            right: content_rect.right,
            bottom: (row_top + GAME_LIBRARY_ROW_HEIGHT).min(content_rect.bottom),
        };

        let is_selected = shell_snapshot
            .selected_entry_path
            .as_ref()
            .is_some_and(|selected_entry_path| selected_entry_path == &game_library_entry.path);
        if is_selected {
            fill_rect(device_context, row_rect, PANEL_SELECTION_COLOR);
        }

        let label = if game_library_entry.is_parent_navigation {
            game_library_entry.name.clone()
        } else if game_library_entry.is_directory {
            format!("[Dir] {}", game_library_entry.name)
        } else {
            game_library_entry.name.clone()
        };
        draw_text_line(
            device_context,
            row_rect.inset(6, 0),
            &label,
            if is_selected { PANEL_ACCENT_TEXT_COLOR } else { PANEL_TEXT_COLOR },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        window_state.hit_targets.push(NativeDesktopShellHitTarget {
            rect: row_rect,
            action: NativeDesktopShellHitAction::SelectLibraryEntry {
                entry_path: game_library_entry.path.clone(),
            },
        });
        window_state.hit_targets.push(NativeDesktopShellHitTarget {
            rect: row_rect,
            action: NativeDesktopShellHitAction::ActivateLibraryEntry {
                entry_path: game_library_entry.path.clone(),
            },
        });
    }
}

#[cfg(target_os = "windows")]
fn render_native_output_panel(
    device_context: windows_sys::Win32::Graphics::Gdi::HDC,
    content_rect: NativeShellRect,
    shell_snapshot: &NativeDesktopShellSnapshot,
) {
    if shell_snapshot.output_messages.is_empty() {
        draw_text_line(
            device_context,
            content_rect,
            "No output yet.",
            PANEL_MUTED_TEXT_COLOR,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        return;
    }

    let visible_row_capacity = (content_rect.height() / OUTPUT_ROW_HEIGHT).max(1) as usize;
    let first_visible_message_index = shell_snapshot
        .output_messages
        .len()
        .saturating_sub(visible_row_capacity);
    for (visible_row_index, output_message) in shell_snapshot
        .output_messages
        .iter()
        .skip(first_visible_message_index)
        .enumerate()
    {
        let row_top = content_rect.top + (visible_row_index as i32 * OUTPUT_ROW_HEIGHT);
        let row_rect = NativeShellRect {
            left: content_rect.left,
            top: row_top,
            right: content_rect.right,
            bottom: (row_top + OUTPUT_ROW_HEIGHT).min(content_rect.bottom),
        };
        draw_text_line(
            device_context,
            row_rect.inset(4, 0),
            output_message,
            PANEL_TEXT_COLOR,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    }
}

#[cfg(target_os = "windows")]
fn render_native_viewport_panel(
    device_context: windows_sys::Win32::Graphics::Gdi::HDC,
    content_rect: NativeShellRect,
    has_visible_frame: bool,
    shell_snapshot: &NativeDesktopShellSnapshot,
    viewport_panel_rect: &mut Option<NativeShellRect>,
    viewport_destination_rect: &mut Option<NativeShellRect>,
) {
    fill_rect(device_context, content_rect, VIEWPORT_BACKGROUND_COLOR);

    *viewport_panel_rect = Some(content_rect);
    *viewport_destination_rect = Some(if has_visible_frame {
        native_viewport_destination_rect(content_rect)
    } else {
        content_rect
    });

    if has_visible_frame {
        return;
    }

    let placeholder_text = shell_snapshot
        .launched_entry_name
        .as_ref()
        .map(|launched_entry_name| format!("Launching {}...", launched_entry_name))
        .unwrap_or_else(|| "Launch with --boot <rom-path> or use --desktop-shell egui for the full launcher.".to_string());
    draw_text_line(
        device_context,
        content_rect,
        &placeholder_text,
        PANEL_MUTED_TEXT_COLOR,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

#[cfg(target_os = "windows")]
fn native_viewport_destination_rect(content_rect: NativeShellRect) -> NativeShellRect {
    let scale = ((content_rect.width() as f32) / 240.0).min((content_rect.height() as f32) / 160.0);
    let scaled_width = (240.0 * scale).max(1.0) as i32;
    let scaled_height = (160.0 * scale).max(1.0) as i32;
    let viewport_left = content_rect.left + ((content_rect.width() - scaled_width) / 2);
    let viewport_top = content_rect.top + ((content_rect.height() - scaled_height) / 2);
    NativeShellRect {
        left: viewport_left,
        top: viewport_top,
        right: viewport_left + scaled_width,
        bottom: viewport_top + scaled_height,
    }
}

#[cfg(target_os = "windows")]
fn render_native_viewport_frame(
    window_state: &mut NativeDesktopShellWindowState,
    published_frames: &[Arc<RuntimeGbaLinkedSessionPublishedFrame>],
    paint_rect: NativeShellRect,
) {
    let Some(viewport_destination_rect) = window_state.viewport_presentation_state.destination_rect else {
        return;
    };
    let Some(shell_backbuffer) = window_state.shell_backbuffer.as_mut() else {
        return;
    };

    let mut compositor_target = native_compositor_target_for_backbuffer(shell_backbuffer);
    for (published_frame_index, published_frame) in published_frames.iter().take(4).enumerate() {
        window_state
            .viewport_compositor_cache
            .render_visible_frame_nearest(
                &mut compositor_target,
                published_frame.visible_frame(),
                native_compositor_rect_from_shell_rect(native_gba_viewport_quadrant_rect(viewport_destination_rect, published_frame_index)),
                native_compositor_rect_from_shell_rect(paint_rect),
            );
    }
}

#[cfg(target_os = "windows")]
fn native_gba_viewport_quadrant_rect(
    viewport_destination_rect: NativeShellRect,
    viewport_quadrant_index: usize,
) -> NativeShellRect {
    let mid_x = viewport_destination_rect.left + (viewport_destination_rect.width() / 2);
    let mid_y = viewport_destination_rect.top + (viewport_destination_rect.height() / 2);

    match viewport_quadrant_index {
        0 => NativeShellRect {
            left: viewport_destination_rect.left,
            top: viewport_destination_rect.top,
            right: mid_x,
            bottom: mid_y,
        },
        1 => NativeShellRect {
            left: mid_x,
            top: viewport_destination_rect.top,
            right: viewport_destination_rect.right,
            bottom: mid_y,
        },
        2 => NativeShellRect {
            left: viewport_destination_rect.left,
            top: mid_y,
            right: mid_x,
            bottom: viewport_destination_rect.bottom,
        },
        _ => NativeShellRect {
            left: mid_x,
            top: mid_y,
            right: viewport_destination_rect.right,
            bottom: viewport_destination_rect.bottom,
        },
    }
}

#[cfg(target_os = "windows")]
impl NativeShellRect {
    fn intersect(
        self,
        other: Self,
    ) -> Option<Self> {
        let intersection = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (intersection.width() > 0 && intersection.height() > 0).then_some(intersection)
    }
}

#[cfg(target_os = "windows")]
fn native_shell_rect_from_rect(rect: RECT) -> Option<NativeShellRect> {
    let native_rect = NativeShellRect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    };
    (native_rect.width() > 0 && native_rect.height() > 0).then_some(native_rect)
}

#[cfg(target_os = "windows")]
fn handle_native_shell_mouse_click(
    window_handle: HWND,
    lparam: LPARAM,
    is_double_click: bool,
) {
    let Some(window_state) = native_window_state_mut(window_handle) else {
        return;
    };

    let mouse_x = ((lparam as u32) & 0xFFFF) as i16 as i32;
    let mouse_y = (((lparam as u32) >> 16) & 0xFFFF) as i16 as i32;
    let hit_target_action = window_state
        .hit_targets
        .iter()
        .find(|hit_target| {
            hit_target.rect.contains(mouse_x, mouse_y)
                && matches!(
                    (&hit_target.action, is_double_click),
                    (NativeDesktopShellHitAction::ActivateLibraryEntry { .. }, true)
                        | (NativeDesktopShellHitAction::SelectLibraryEntry { .. }, false)
                        | (NativeDesktopShellHitAction::SelectDockTab { .. }, false)
                )
        })
        .map(|hit_target| hit_target.action.clone());
    let Some(hit_target_action) = hit_target_action else {
        return;
    };

    match hit_target_action {
        NativeDesktopShellHitAction::RefreshGameLibrary => {
            if let Ok(mut desktop_app_state) = window_state.desktop_app_state.write() {
                desktop_app_state.refresh_game_library();
            }
        }
        NativeDesktopShellHitAction::OpenParentGameLibraryFolder => {
            if let Ok(mut desktop_app_state) = window_state.desktop_app_state.write() {
                desktop_app_state.open_parent_game_library_folder();
            }
        }
        NativeDesktopShellHitAction::ResetGameLibraryPath => {
            if let Ok(mut desktop_app_state) = window_state.desktop_app_state.write() {
                desktop_app_state.reset_game_library_path_to_default();
                desktop_app_state.save_settings_and_refresh();
            }
        }
        NativeDesktopShellHitAction::ResetDockLayout => {
            window_state
                .docking_manager
                .set_root(DockSettingsConfig::get_default_layout());
            mark_native_shell_ui_dirty(window_state);
        }
        NativeDesktopShellHitAction::ToggleWindowVisibility { window_identifier } => {
            window_state
                .docking_manager
                .toggle_window_visibility(&window_identifier);
            mark_native_shell_ui_dirty(window_state);
        }
        NativeDesktopShellHitAction::SelectDockTab { window_identifier } => {
            window_state
                .docking_manager
                .select_tab_by_window_id(&window_identifier);
            mark_native_shell_ui_dirty(window_state);
        }
        NativeDesktopShellHitAction::SelectLibraryEntry { entry_path } => {
            if let Ok(mut desktop_app_state) = window_state.desktop_app_state.write() {
                desktop_app_state.select_entry(Some(entry_path));
            }
        }
        NativeDesktopShellHitAction::ActivateLibraryEntry { entry_path } => {
            if let Ok(mut desktop_app_state) = window_state.desktop_app_state.write() {
                desktop_app_state.activate_entry(entry_path);
            }
        }
    }

    update_native_desktop_shell_state(window_handle);
    invalidate_native_desktop_shell_window(window_handle);
}

#[cfg(target_os = "windows")]
fn window_is_visible(
    window_state: &NativeDesktopShellWindowState,
    window_identifier: &str,
) -> bool {
    window_state
        .docking_manager
        .get_node_by_id(window_identifier)
        .is_some_and(|dock_node| dock_node.is_visible())
}

#[cfg(target_os = "windows")]
fn fill_rect(
    device_context: windows_sys::Win32::Graphics::Gdi::HDC,
    rect: NativeShellRect,
    color: u32,
) {
    let brush = unsafe { CreateSolidBrush(color) };
    if brush.is_null() {
        return;
    }

    let win32_rect = rect.to_rect();
    unsafe {
        FillRect(device_context, &win32_rect, brush);
        DeleteObject(brush as _);
    }
}

#[cfg(target_os = "windows")]
fn draw_text_line(
    device_context: windows_sys::Win32::Graphics::Gdi::HDC,
    rect: NativeShellRect,
    text: &str,
    color: u32,
    format: u32,
) {
    let mut text_rect = rect.to_rect();
    let wide_text = to_wide_null(text);
    unsafe {
        SetBkMode(device_context, TRANSPARENT as i32);
        SetTextColor(device_context, color);
        DrawTextW(device_context, wide_text.as_ptr(), -1, &mut text_rect, format);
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

#[cfg(target_os = "windows")]
fn native_window_display_name(window_identifier: &str) -> &'static str {
    match window_identifier {
        GameLibraryView::WINDOW_ID => "Game Library",
        SettingsView::WINDOW_ID => "Settings",
        OutputView::WINDOW_ID => "Output",
        ViewportView::WINDOW_ID => "Viewport",
        _ => "Window",
    }
}

const fn rgb_color(
    red: u8,
    green: u8,
    blue: u8,
) -> u32 {
    red as u32 | ((green as u32) << 8) | ((blue as u32) << 16)
}

fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::{NativeShellRect, NativeViewportPresentationState, native_viewport_destination_rect, resolve_cached_ui_copy_rect};

    #[test]
    fn viewport_presentation_state_defaults_to_no_visible_frame_and_no_cached_rects() {
        let viewport_presentation_state = NativeViewportPresentationState::default();

        assert!(!viewport_presentation_state.has_visible_frame);
        assert!(viewport_presentation_state.panel_rect.is_none());
        assert!(viewport_presentation_state.destination_rect.is_none());
    }

    #[test]
    fn viewport_presentation_state_prefers_destination_rect_for_steady_playback() {
        let panel_rect = NativeShellRect {
            left: 10,
            top: 20,
            right: 210,
            bottom: 180,
        };
        let destination_rect = NativeShellRect {
            left: 40,
            top: 30,
            right: 180,
            bottom: 170,
        };
        let viewport_presentation_state = NativeViewportPresentationState {
            panel_rect: Some(panel_rect),
            destination_rect: Some(destination_rect),
            has_visible_frame: true,
        };

        assert_eq!(viewport_presentation_state.steady_playback_rect(), Some(destination_rect));
    }

    #[test]
    fn viewport_presentation_state_falls_back_to_panel_rect_without_destination_rect() {
        let panel_rect = NativeShellRect {
            left: 10,
            top: 20,
            right: 210,
            bottom: 180,
        };
        let viewport_presentation_state = NativeViewportPresentationState {
            panel_rect: Some(panel_rect),
            destination_rect: None,
            has_visible_frame: false,
        };

        assert_eq!(viewport_presentation_state.steady_playback_rect(), Some(panel_rect));
    }

    #[test]
    fn steady_playback_skips_cached_ui_copy_when_paint_is_fully_inside_live_viewport() {
        let paint_rect = NativeShellRect {
            left: 40,
            top: 30,
            right: 180,
            bottom: 170,
        };
        let viewport_presentation_state = NativeViewportPresentationState {
            panel_rect: Some(NativeShellRect {
                left: 10,
                top: 20,
                right: 210,
                bottom: 180,
            }),
            destination_rect: Some(paint_rect),
            has_visible_frame: true,
        };

        let cached_ui_copy_rect = resolve_cached_ui_copy_rect(
            paint_rect,
            viewport_presentation_state,
            true,
            false,
            NativeShellRect {
                left: 0,
                top: 0,
                right: 300,
                bottom: 200,
            },
        );

        assert_eq!(cached_ui_copy_rect, None);
    }

    #[test]
    fn steady_playback_restores_cached_ui_when_no_live_viewport_frame_is_available() {
        let panel_rect = NativeShellRect {
            left: 10,
            top: 20,
            right: 210,
            bottom: 180,
        };
        let paint_rect = NativeShellRect {
            left: 50,
            top: 60,
            right: 140,
            bottom: 120,
        };
        let viewport_presentation_state = NativeViewportPresentationState {
            panel_rect: Some(panel_rect),
            destination_rect: None,
            has_visible_frame: false,
        };

        let cached_ui_copy_rect = resolve_cached_ui_copy_rect(
            paint_rect,
            viewport_presentation_state,
            false,
            false,
            NativeShellRect {
                left: 0,
                top: 0,
                right: 300,
                bottom: 200,
            },
        );

        assert_eq!(cached_ui_copy_rect, Some(paint_rect));
    }

    #[test]
    fn full_ui_refresh_still_copies_the_whole_requested_paint_rect() {
        let paint_rect = NativeShellRect {
            left: 25,
            top: 35,
            right: 225,
            bottom: 185,
        };

        let cached_ui_copy_rect = resolve_cached_ui_copy_rect(
            paint_rect,
            NativeViewportPresentationState::default(),
            true,
            true,
            NativeShellRect {
                left: 0,
                top: 0,
                right: 300,
                bottom: 200,
            },
        );

        assert_eq!(cached_ui_copy_rect, Some(paint_rect));
    }

    #[test]
    fn native_viewport_destination_rect_preserves_gba_aspect_ratio_inside_wide_panel() {
        let content_rect = NativeShellRect {
            left: 0,
            top: 0,
            right: 400,
            bottom: 400,
        };

        let viewport_rect = native_viewport_destination_rect(content_rect);

        assert_eq!(viewport_rect.width(), 400);
        assert_eq!(viewport_rect.height(), 266);
        assert_eq!(viewport_rect.left, 0);
        assert_eq!(viewport_rect.top, 67);
    }

    #[test]
    fn native_viewport_destination_rect_preserves_gba_aspect_ratio_inside_tall_panel() {
        let content_rect = NativeShellRect {
            left: 10,
            top: 20,
            right: 250,
            bottom: 420,
        };

        let viewport_rect = native_viewport_destination_rect(content_rect);

        assert_eq!(viewport_rect.width(), 240);
        assert_eq!(viewport_rect.height(), 160);
        assert_eq!(viewport_rect.left, 10);
        assert_eq!(viewport_rect.top, 140);
    }
}
