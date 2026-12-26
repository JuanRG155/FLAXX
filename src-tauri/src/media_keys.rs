use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, PostThreadMessageW,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, MSG,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

struct HookRuntime {
    tx: SyncSender<&'static str>,
    active: Arc<AtomicBool>,
    main_hwnd: isize,
}

static HOOK_RUNTIME: OnceLock<HookRuntime> = OnceLock::new();

pub struct GlobalMediaKeyHook {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl GlobalMediaKeyHook {
    pub fn install(
        main_hwnd: isize,
        active: Arc<AtomicBool>,
        on_action: Arc<dyn Fn(&'static str) + Send + Sync>,
    ) -> Result<Self, String> {
        let (tx, rx) = mpsc::sync_channel::<&'static str>(32);

        let _ = HOOK_RUNTIME.set(HookRuntime {
            tx,
            active,
            main_hwnd,
        });

        std::thread::Builder::new()
            .name("flaxx-media-dispatch".into())
            .spawn(move || {
                while let Ok(action) = rx.recv() {
                    on_action(action);
                }
            })
            .map_err(|e| format!("No se pudo iniciar hilo de teclas multimedia: {}", e))?;

        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<u32, String>>(1);

        let join = std::thread::Builder::new()
            .name("flaxx-media-hook".into())
            .spawn(move || unsafe {
                let tid = GetCurrentThreadId();
                let hmod = GetModuleHandleW(std::ptr::null());
                let hhook: HHOOK = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hmod, 0);
                if hhook.is_null() {
                    let _ = ready_tx.send(Err("SetWindowsHookExW(WH_KEYBOARD_LL) falló".into()));
                    return;
                }
                let _ = ready_tx.send(Ok(tid));

                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let _ = UnhookWindowsHookEx(hhook);
            })
            .map_err(|e| format!("No se pudo iniciar hilo hook multimedia: {}", e))?;

        let thread_id = ready_rx
            .recv()
            .map_err(|e| format!("Error esperando hook multimedia: {}", e))??;

        Ok(Self {
            thread_id,
            join: Some(join),
        })
    }
}

impl Drop for GlobalMediaKeyHook {
    fn drop(&mut self) {
        if self.thread_id != 0 {
            unsafe {
                PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
            }
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

pub fn map_vk_media(vk: u16) -> Option<&'static str> {
    if vk == VK_MEDIA_PLAY_PAUSE {
        Some("play_pause")
    } else if vk == VK_MEDIA_NEXT_TRACK {
        Some("next")
    } else if vk == VK_MEDIA_PREV_TRACK {
        Some("prev")
    } else if vk == VK_MEDIA_STOP {
        Some("stop")
    } else {
        None
    }
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && (wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN) {
        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        if let Some(action) = map_vk_media(kb.vkCode as u16) {
            if let Some(rt) = HOOK_RUNTIME.get() {
                let is_active = rt.active.load(Ordering::Relaxed);
                let is_fg = GetForegroundWindow() == (rt.main_hwnd as HWND);
                if is_active || is_fg {
                    let _ = rt.tx.try_send(action);
                    return 1;
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::map_vk_media;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP, VK_SPACE,
    };

    #[test]
    fn test_media_vk_mapping() {
        assert_eq!(map_vk_media(VK_MEDIA_PLAY_PAUSE), Some("play_pause"));
        assert_eq!(map_vk_media(VK_MEDIA_NEXT_TRACK), Some("next"));
        assert_eq!(map_vk_media(VK_MEDIA_PREV_TRACK), Some("prev"));
        assert_eq!(map_vk_media(VK_MEDIA_STOP), Some("stop"));
        assert_eq!(map_vk_media(VK_SPACE), None);
    }
}
