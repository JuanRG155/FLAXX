#![allow(dead_code)]
use libloading::{Library, Symbol};
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_int, c_void};
use std::path::{Path, PathBuf};

#[repr(C)]
pub struct mpv_handle {
    _private: [u8; 0],
}

pub const MPV_FORMAT_NONE: c_int = 0;
pub const MPV_FORMAT_STRING: c_int = 1;
pub const MPV_FORMAT_OSD_STRING: c_int = 2;
pub const MPV_FORMAT_FLAG: c_int = 3;
pub const MPV_FORMAT_INT64: c_int = 4;
pub const MPV_FORMAT_DOUBLE: c_int = 5;

pub const MPV_EVENT_NONE: c_int = 0;
pub const MPV_EVENT_SHUTDOWN: c_int = 1;
pub const MPV_EVENT_LOG_MESSAGE: c_int = 2;
pub const MPV_EVENT_START_FILE: c_int = 6;
pub const MPV_EVENT_END_FILE: c_int = 7;
pub const MPV_EVENT_FILE_LOADED: c_int = 8;
pub const MPV_EVENT_VIDEO_RECONFIG: c_int = 17;
pub const MPV_EVENT_AUDIO_RECONFIG: c_int = 18;
pub const MPV_EVENT_SEEK: c_int = 20;
pub const MPV_EVENT_PLAYBACK_RESTART: c_int = 21;
pub const MPV_EVENT_PROPERTY_CHANGE: c_int = 22;

pub const MPV_END_FILE_REASON_EOF: c_int = 0;
pub const MPV_END_FILE_REASON_STOP: c_int = 2;
pub const MPV_END_FILE_REASON_QUIT: c_int = 3;
pub const MPV_END_FILE_REASON_ERROR: c_int = 4;

#[repr(C)]
pub struct mpv_event_property {
    pub name: *const c_char,
    pub format: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_event_end_file {
    pub reason: c_int,
    pub error: c_int,
    pub playlist_entry_id: i64,
    pub playlist_insert_id: i64,
    pub playlist_insert_num_entries: c_int,
}

#[repr(C)]
pub struct mpv_event {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

type FnCreate = unsafe extern "C" fn() -> *mut mpv_handle;
type FnInitialize = unsafe extern "C" fn(*mut mpv_handle) -> c_int;
type FnTerminateDestroy = unsafe extern "C" fn(*mut mpv_handle);
type FnSetOption = unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int;
type FnSetOptionString =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type FnCommand = unsafe extern "C" fn(*mut mpv_handle, *const *const c_char) -> c_int;
type FnSetProperty =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int;
type FnSetPropertyString =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type FnGetProperty =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int;
type FnGetPropertyString = unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> *mut c_char;
type FnObserveProperty =
    unsafe extern "C" fn(*mut mpv_handle, u64, *const c_char, c_int) -> c_int;
type FnWaitEvent = unsafe extern "C" fn(*mut mpv_handle, c_double) -> *mut mpv_event;
type FnWakeup = unsafe extern "C" fn(*mut mpv_handle);
type FnFree = unsafe extern "C" fn(*mut c_void);
type FnErrorString = unsafe extern "C" fn(c_int) -> *const c_char;

pub struct MpvApi {
    _lib: Library,
    create: FnCreate,
    initialize: FnInitialize,
    terminate_destroy: FnTerminateDestroy,
    set_option: FnSetOption,
    set_option_string: FnSetOptionString,
    command: FnCommand,
    set_property: FnSetProperty,
    set_property_string: FnSetPropertyString,
    get_property: FnGetProperty,
    get_property_string: FnGetPropertyString,
    observe_property: FnObserveProperty,
    wait_event: FnWaitEvent,
    wakeup: FnWakeup,
    free: FnFree,
    error_string: FnErrorString,
}

unsafe impl Send for MpvApi {}
unsafe impl Sync for MpvApi {}

fn candidate_dll_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join("libmpv-2.dll"));
            paths.push(dir.join("deps").join("libmpv").join("libmpv-2.dll"));
            paths.push(dir.join("resources").join("libmpv-2.dll"));
        }
    }
    let manifest_dll = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("deps")
        .join("libmpv")
        .join("libmpv-2.dll");
    paths.push(manifest_dll);
    paths.push(PathBuf::from("libmpv-2.dll"));
    paths
}

impl MpvApi {
    pub fn load() -> Result<Self, String> {
        let mut last_err = String::new();
        for path in candidate_dll_paths() {
            if path.is_absolute() && !path.exists() {
                continue;
            }
            match unsafe { Library::new(&path) } {
                Ok(lib) => {
                    unsafe {
                        let get_sym = |name: &[u8]| -> Result<*const c_void, String> {
                            let sym: Symbol<*const c_void> = lib
                                .get(name)
                                .map_err(|e| format!("Symbol {:?} missing: {}", String::from_utf8_lossy(name), e))?;
                            Ok(*sym)
                        };
                        let create: FnCreate = std::mem::transmute(get_sym(b"mpv_create\0")?);
                        let initialize: FnInitialize = std::mem::transmute(get_sym(b"mpv_initialize\0")?);
                        let terminate_destroy: FnTerminateDestroy =
                            std::mem::transmute(get_sym(b"mpv_terminate_destroy\0")?);
                        let set_option: FnSetOption = std::mem::transmute(get_sym(b"mpv_set_option\0")?);
                        let set_option_string: FnSetOptionString =
                            std::mem::transmute(get_sym(b"mpv_set_option_string\0")?);
                        let command: FnCommand = std::mem::transmute(get_sym(b"mpv_command\0")?);
                        let set_property: FnSetProperty =
                            std::mem::transmute(get_sym(b"mpv_set_property\0")?);
                        let set_property_string: FnSetPropertyString =
                            std::mem::transmute(get_sym(b"mpv_set_property_string\0")?);
                        let get_property: FnGetProperty =
                            std::mem::transmute(get_sym(b"mpv_get_property\0")?);
                        let get_property_string: FnGetPropertyString =
                            std::mem::transmute(get_sym(b"mpv_get_property_string\0")?);
                        let observe_property: FnObserveProperty =
                            std::mem::transmute(get_sym(b"mpv_observe_property\0")?);
                        let wait_event: FnWaitEvent =
                            std::mem::transmute(get_sym(b"mpv_wait_event\0")?);
                        let wakeup: FnWakeup = std::mem::transmute(get_sym(b"mpv_wakeup\0")?);
                        let free: FnFree = std::mem::transmute(get_sym(b"mpv_free\0")?);
                        let error_string: FnErrorString =
                            std::mem::transmute(get_sym(b"mpv_error_string\0")?);

                        return Ok(Self {
                            _lib: lib,
                            create,
                            initialize,
                            terminate_destroy,
                            set_option,
                            set_option_string,
                            command,
                            set_property,
                            set_property_string,
                            get_property,
                            get_property_string,
                            observe_property,
                            wait_event,
                            wakeup,
                            free,
                            error_string,
                        });
                    }
                }
                Err(e) => {
                    last_err = format!("{}: {}", path.display(), e);
                }
            }
        }
        Err(format!("No se pudo cargar libmpv-2.dll ({})", last_err))
    }

    pub fn err_str(&self, code: c_int) -> String {
        unsafe {
            let ptr = (self.error_string)(code);
            if ptr.is_null() {
                format!("error {}", code)
            } else {
                CStr::from_ptr(ptr).to_string_lossy().into_owned()
            }
        }
    }

    pub fn check(&self, code: c_int) -> Result<(), String> {
        if code >= 0 {
            Ok(())
        } else {
            Err(self.err_str(code))
        }
    }

    pub fn create(&self) -> Result<*mut mpv_handle, String> {
        let handle = unsafe { (self.create)() };
        if handle.is_null() {
            Err("mpv_create devolvió NULL".into())
        } else {
            Ok(handle)
        }
    }

    pub fn initialize(&self, ctx: *mut mpv_handle) -> Result<(), String> {
        let rc = unsafe { (self.initialize)(ctx) };
        self.check(rc)
    }

    pub fn terminate_destroy(&self, ctx: *mut mpv_handle) {
        if !ctx.is_null() {
            unsafe { (self.terminate_destroy)(ctx) };
        }
    }

    pub fn set_option_string(&self, ctx: *mut mpv_handle, name: &str, val: &str) -> Result<(), String> {
        let c_name = CString::new(name).map_err(|e| e.to_string())?;
        let c_val = CString::new(val).map_err(|e| e.to_string())?;
        let rc = unsafe { (self.set_option_string)(ctx, c_name.as_ptr(), c_val.as_ptr()) };
        self.check(rc)
    }

    pub fn set_option_i64(&self, ctx: *mut mpv_handle, name: &str, mut val: i64) -> Result<(), String> {
        let c_name = CString::new(name).map_err(|e| e.to_string())?;
        let rc = unsafe {
            (self.set_option)(
                ctx,
                c_name.as_ptr(),
                MPV_FORMAT_INT64,
                (&mut val as *mut i64).cast(),
            )
        };
        self.check(rc)
    }

    pub fn command(&self, ctx: *mut mpv_handle, args: &[&str]) -> Result<(), String> {
        let c_args: Vec<CString> = args
            .iter()
            .map(|s| CString::new(*s).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        let mut ptrs: Vec<*const c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        let rc = unsafe { (self.command)(ctx, ptrs.as_ptr()) };
        self.check(rc)
    }

    pub fn set_property_string(&self, ctx: *mut mpv_handle, name: &str, val: &str) -> Result<(), String> {
        let c_name = CString::new(name).map_err(|e| e.to_string())?;
        let c_val = CString::new(val).map_err(|e| e.to_string())?;
        let rc = unsafe { (self.set_property_string)(ctx, c_name.as_ptr(), c_val.as_ptr()) };
        self.check(rc)
    }

    pub fn set_property_flag(&self, ctx: *mut mpv_handle, name: &str, val: bool) -> Result<(), String> {
        let c_name = CString::new(name).map_err(|e| e.to_string())?;
        let mut v: c_int = if val { 1 } else { 0 };
        let rc = unsafe {
            (self.set_property)(ctx, c_name.as_ptr(), MPV_FORMAT_FLAG, (&mut v as *mut c_int).cast())
        };
        self.check(rc)
    }

    pub fn set_property_f64(&self, ctx: *mut mpv_handle, name: &str, mut val: f64) -> Result<(), String> {
        let c_name = CString::new(name).map_err(|e| e.to_string())?;
        let rc = unsafe {
            (self.set_property)(ctx, c_name.as_ptr(), MPV_FORMAT_DOUBLE, (&mut val as *mut f64).cast())
        };
        self.check(rc)
    }

    pub fn get_property_f64(&self, ctx: *mut mpv_handle, name: &str) -> Result<f64, String> {
        let c_name = CString::new(name).map_err(|e| e.to_string())?;
        let mut val: f64 = 0.0;
        let rc = unsafe {
            (self.get_property)(ctx, c_name.as_ptr(), MPV_FORMAT_DOUBLE, (&mut val as *mut f64).cast())
        };
        self.check(rc)?;
        Ok(val)
    }

    pub fn get_property_flag(&self, ctx: *mut mpv_handle, name: &str) -> Result<bool, String> {
        let c_name = CString::new(name).map_err(|e| e.to_string())?;
        let mut val: c_int = 0;
        let rc = unsafe {
            (self.get_property)(ctx, c_name.as_ptr(), MPV_FORMAT_FLAG, (&mut val as *mut c_int).cast())
        };
        self.check(rc)?;
        Ok(val != 0)
    }

    pub fn get_property_string(&self, ctx: *mut mpv_handle, name: &str) -> Option<String> {
        let c_name = CString::new(name).ok()?;
        let ptr = unsafe { (self.get_property_string)(ctx, c_name.as_ptr()) };
        if ptr.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() };
        unsafe { (self.free)(ptr.cast()) };
        Some(s)
    }

    pub fn observe_property(&self, ctx: *mut mpv_handle, userdata: u64, name: &str, format: c_int) -> Result<(), String> {
        let c_name = CString::new(name).map_err(|e| e.to_string())?;
        let rc = unsafe { (self.observe_property)(ctx, userdata, c_name.as_ptr(), format) };
        self.check(rc)
    }

    pub fn wait_event(&self, ctx: *mut mpv_handle, timeout: f64) -> &mpv_event {
        unsafe { &*(self.wait_event)(ctx, timeout) }
    }

    pub fn wakeup(&self, ctx: *mut mpv_handle) {
        if !ctx.is_null() {
            unsafe { (self.wakeup)(ctx) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn test_media(name: &str) -> Option<String> {
        let p = PathBuf::from(
            "C:/Users/juanr/.gemini/antigravity/brain/20343a71-f1fc-4091-bc57-8c799dad0ad8/scratch",
        )
        .join(name);
        if p.exists() {
            Some(p.to_string_lossy().into_owned())
        } else {
            None
        }
    }

    fn wait_for_file_loaded(api: &MpvApi, ctx: *mut mpv_handle) -> bool {
        for _ in 0..80 {
            let ev = api.wait_event(ctx, 0.05);
            if ev.event_id == MPV_EVENT_FILE_LOADED {
                return true;
            }
            if ev.event_id == MPV_EVENT_END_FILE && !ev.data.is_null() {
                let end = unsafe { &*(ev.data as *const mpv_event_end_file) };
                if end.reason == MPV_END_FILE_REASON_ERROR {
                    return false;
                }
            }
        }
        false
    }

    #[test]
    fn test_libmpv_loads_and_decodes_audio_and_video() {
        let api = MpvApi::load().expect("libmpv-2.dll debe cargar correctamente");
        let ctx = api.create().expect("mpv_create");
        api.set_option_string(ctx, "vo", "null").unwrap();
        api.set_option_string(ctx, "ao", "null").unwrap();
        api.set_option_string(ctx, "idle", "yes").unwrap();
        api.set_option_string(ctx, "audio-display", "no").unwrap();
        api.initialize(ctx).expect("mpv_initialize");

        // Test MP3
        if let Some(mp3) = test_media("test.mp3") {
            api.command(ctx, &["loadfile", &mp3, "replace"]).unwrap();
            assert!(wait_for_file_loaded(&api, ctx), "MP3 debe cargar");
            let dur = api.get_property_f64(ctx, "duration").unwrap();
            assert!(dur > 1.5 && dur < 2.5, "duración MP3 esperada ~2s, fue {}", dur);
        }

        // Test FLAC
        if let Some(flac) = test_media("test.flac") {
            api.command(ctx, &["loadfile", &flac, "replace"]).unwrap();
            assert!(wait_for_file_loaded(&api, ctx), "FLAC debe cargar");
            let dur = api.get_property_f64(ctx, "duration").unwrap();
            assert!(dur > 1.5 && dur < 2.5, "duración FLAC esperada ~2s, fue {}", dur);
        }

        // Test MP4 (video + audio + seek + pause + volume + loop)
        if let Some(mp4) = test_media("test.mp4") {
            api.command(ctx, &["loadfile", &mp4, "replace"]).unwrap();
            assert!(wait_for_file_loaded(&api, ctx), "MP4 debe cargar");
            let dur = api.get_property_f64(ctx, "duration").unwrap();
            assert!(dur > 1.5 && dur < 2.5, "duración MP4 esperada ~2s, fue {}", dur);

            // Pause, seek, volume, mute, loop
            api.set_property_flag(ctx, "pause", true).unwrap();
            assert!(api.get_property_flag(ctx, "pause").unwrap());

            api.command(ctx, &["seek", "1.0", "absolute"]).unwrap();
            api.set_property_f64(ctx, "volume", 42.0).unwrap();
            assert!((api.get_property_f64(ctx, "volume").unwrap() - 42.0).abs() < 0.5);

            api.set_property_flag(ctx, "mute", true).unwrap();
            assert!(api.get_property_flag(ctx, "mute").unwrap());

            api.set_property_string(ctx, "loop-file", "inf").unwrap();
        }

        api.terminate_destroy(ctx);
    }
}

