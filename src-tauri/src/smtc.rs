use std::sync::{Arc, Mutex};
use windows::core::{factory, HSTRING};
use windows::Foundation::TypedEventHandler;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SmtcStatus {
    Closed,
    Stopped,
    Playing,
    Paused,
}

pub struct SmtcController {
    controls: Mutex<SystemMediaTransportControls>,
}

impl SmtcController {
    pub fn new(hwnd: isize, on_action: Arc<dyn Fn(&'static str) + Send + Sync>) -> Result<Self, String> {
        let interop: ISystemMediaTransportControlsInterop =
            factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()
                .map_err(|e| format!("SMTC interop no disponible: {}", e))?;

        let controls: SystemMediaTransportControls = unsafe {
            interop
                .GetForWindow(HWND(hwnd as *mut core::ffi::c_void))
                .map_err(|e| format!("GetForWindow SMTC falló: {}", e))?
        };

        let _ = controls.SetIsEnabled(true);
        let _ = controls.SetIsPlayEnabled(true);
        let _ = controls.SetIsPauseEnabled(true);
        let _ = controls.SetIsStopEnabled(true);
        let _ = controls.SetIsNextEnabled(true);
        let _ = controls.SetIsPreviousEnabled(true);
        let _ = controls.SetIsFastForwardEnabled(true);
        let _ = controls.SetIsRewindEnabled(true);
        let _ = controls.SetPlaybackStatus(MediaPlaybackStatus::Stopped);

        let handler = TypedEventHandler::<
            SystemMediaTransportControls,
            SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_sender, args| {
            if let Some(args) = args.as_ref() {
                if let Ok(btn) = args.Button() {
                    let action = match btn {
                        SystemMediaTransportControlsButton::Play => Some("play"),
                        SystemMediaTransportControlsButton::Pause => Some("pause"),
                        SystemMediaTransportControlsButton::Stop => Some("stop"),
                        SystemMediaTransportControlsButton::Next => Some("next"),
                        SystemMediaTransportControlsButton::Previous => Some("prev"),
                        SystemMediaTransportControlsButton::FastForward => Some("ff"),
                        SystemMediaTransportControlsButton::Rewind => Some("rw"),
                        _ => None,
                    };
                    if let Some(act) = action {
                        on_action(act);
                    }
                }
            }
            Ok(())
        });

        controls
            .ButtonPressed(&handler)
            .map_err(|e| format!("SMTC ButtonPressed falló: {}", e))?;

        Ok(Self {
            controls: Mutex::new(controls),
        })
    }

    pub fn update(&self, status: SmtcStatus, title: &str, artist: &str, album: &str, is_video: bool) {
        let Ok(controls) = self.controls.lock() else {
            return;
        };

        let win_status = match status {
            SmtcStatus::Closed => MediaPlaybackStatus::Closed,
            SmtcStatus::Stopped => MediaPlaybackStatus::Stopped,
            SmtcStatus::Playing => MediaPlaybackStatus::Playing,
            SmtcStatus::Paused => MediaPlaybackStatus::Paused,
        };
        let active = status != SmtcStatus::Closed;
        let _ = controls.SetIsEnabled(active);
        let _ = controls.SetIsPlayEnabled(active);
        let _ = controls.SetIsPauseEnabled(active);
        let _ = controls.SetPlaybackStatus(win_status);

        if let Ok(updater) = controls.DisplayUpdater() {
            if title.is_empty() {
                let _ = updater.ClearAll();
            } else if is_video {
                let _ = updater.SetType(MediaPlaybackType::Video);
                if let Ok(vp) = updater.VideoProperties() {
                    let _ = vp.SetTitle(&HSTRING::from(title));
                    let _ = vp.SetSubtitle(&HSTRING::from(artist));
                }
            } else {
                let _ = updater.SetType(MediaPlaybackType::Music);
                if let Ok(mp) = updater.MusicProperties() {
                    let _ = mp.SetTitle(&HSTRING::from(title));
                    let _ = mp.SetArtist(&HSTRING::from(artist));
                    let _ = mp.SetAlbumTitle(&HSTRING::from(album));
                }
            }
            let _ = updater.Update();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    #[test]
    fn test_smtc_cross_thread_update_from_non_com_thread() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let class_name: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let hwnd_raw = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::CreateWindowExW(
                0,
                class_name.as_ptr(),
                std::ptr::null(),
                windows_sys::Win32::UI::WindowsAndMessaging::WS_OVERLAPPEDWINDOW,
                0,
                0,
                100,
                100,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!hwnd_raw.is_null());
        let hwnd = HWND(hwnd_raw.cast());

        let interop: ISystemMediaTransportControlsInterop =
            factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()
                .unwrap();
        let controls: SystemMediaTransportControls = unsafe { interop.GetForWindow(hwnd).unwrap() };
        let _ = controls.SetIsEnabled(true);
        let _ = controls.SetPlaybackStatus(MediaPlaybackStatus::Stopped);

        let c1 = controls.clone();
        let bg_res = std::thread::spawn(move || {
            let r1 = c1.SetPlaybackStatus(MediaPlaybackStatus::Playing);
            let r2 = c1.DisplayUpdater().map(|_| ());
            (r1.is_ok(), r2.is_ok())
        })
        .join()
        .unwrap();
        assert!(bg_res.0 && bg_res.1);

        let c2 = controls.clone();
        let mta_res = std::thread::spawn(move || {
            let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
            let r1 = c2.SetPlaybackStatus(MediaPlaybackStatus::Playing);
            let r2 = c2.DisplayUpdater().map(|_| ());
            (r1.is_ok(), r2.is_ok())
        })
        .join()
        .unwrap();
        assert!(mta_res.0 && mta_res.1);

        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd_raw);
        }
    }
}
