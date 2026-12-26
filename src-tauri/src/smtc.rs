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
