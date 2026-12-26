use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Once;
use tauri::{AppHandle, Emitter};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::CreateSolidBrush;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetWindowLongPtrW, LoadCursorW,
    RegisterClassExW, SetWindowLongPtrW, SetWindowPos, ShowWindow, CS_DBLCLKS, CS_HREDRAW,
    CS_VREDRAW, GWLP_USERDATA, HWND_TOP, IDC_ARROW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOWNA, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_MOUSEMOVE, WM_PARENTNOTIFY,
    WM_CREATE, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
};

static REGISTER_CLASS: Once = Once::new();

pub struct VideoHost {
    hwnd: AtomicIsize,
    visible: AtomicBool,
}

impl VideoHost {
    pub fn new(parent_hwnd: isize, app: AppHandle) -> Result<Self, String> {
        let class_name: Vec<u16> = "FLAXX_VIDEO_HOST\0".encode_utf16().collect();
        let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };

        REGISTER_CLASS.call_once(|| unsafe {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(video_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: std::ptr::null_mut(),
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hbrBackground: CreateSolidBrush(0x00000000),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: std::ptr::null_mut(),
            };
            RegisterClassExW(&wc);
        });

        let app_ptr = Box::into_raw(Box::new(app)) as isize;

        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                0,
                0,
                1,
                1,
                parent_hwnd as HWND,
                std::ptr::null_mut(),
                hinstance,
                app_ptr as *const core::ffi::c_void,
            )
        };

        if hwnd.is_null() {
            unsafe {
                drop(Box::from_raw(app_ptr as *mut AppHandle));
            }
            return Err("No se pudo crear el contenedor de video Win32".into());
        }

        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }

        Ok(Self {
            hwnd: AtomicIsize::new(hwnd as isize),
            visible: AtomicBool::new(false),
        })
    }

    pub fn hwnd(&self) -> isize {
        self.hwnd.load(Ordering::Relaxed)
    }

    pub fn set_rect(&self, x: i32, y: i32, width: i32, height: i32, visible: bool) {
        let hwnd = self.hwnd.load(Ordering::Relaxed) as HWND;
        if hwnd.is_null() {
            return;
        }
        self.visible.store(visible, Ordering::Relaxed);
        unsafe {
            if !visible || width <= 0 || height <= 0 {
                ShowWindow(hwnd, SW_HIDE);
            } else {
                SetWindowPos(
                    hwnd,
                    HWND_TOP,
                    x,
                    y,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                ShowWindow(hwnd, SW_SHOWNA);
            }
        }
    }

    pub fn bring_to_top_if_visible(&self) {
        if !self.visible.load(Ordering::Relaxed) {
            return;
        }
        let hwnd = self.hwnd.load(Ordering::Relaxed) as HWND;
        if !hwnd.is_null() {
            unsafe {
                SetWindowPos(
                    hwnd,
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | 0x0001 | 0x0002, // SWP_NOSIZE | SWP_NOMOVE
                );
            }
        }
    }
}

unsafe extern "system" fn video_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            0
        }
        WM_PARENTNOTIFY => {
            // If mpv creates an internal child HWND, disable hit-testing on it so mouse
            // clicks, double-clicks, hover, and wheel events route to our VideoHost HWND.
            let event = (wparam & 0xFFFF) as u32;
            if event == WM_CREATE {
                let child = lparam as HWND;
                if !child.is_null() {
                    EnableWindow(child, 0);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONUP => {
            if let Some(app) = get_app(hwnd) {
                let _ = app.emit("video:click", ());
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            if let Some(app) = get_app(hwnd) {
                let _ = app.emit("video:dblclick", ());
            }
            0
        }
        WM_MOUSEMOVE => {
            if let Some(app) = get_app(hwnd) {
                let _ = app.emit("video:mousemove", ());
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) as i16) as i32;
            if let Some(app) = get_app(hwnd) {
                let _ = app.emit("video:wheel", delta);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn get_app<'a>(hwnd: HWND) -> Option<&'a AppHandle> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const AppHandle;
    if ptr.is_null() {
        None
    } else {
        Some(&*ptr)
    }
}

/// Applies Windows 11 dark immersive titlebar + square corners (border-radius: 0).
pub fn apply_windows_square_dark_frame(hwnd: isize) {
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_DONOTROUND: u32 = 1;

    unsafe {
        let dark: u32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let corner: u32 = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd as HWND,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}
