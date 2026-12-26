use crate::db::Database;
use crate::mpv_sys::{
    mpv_event_end_file, mpv_event_property, mpv_handle, MpvApi, MPV_END_FILE_REASON_EOF,
    MPV_END_FILE_REASON_ERROR, MPV_EVENT_END_FILE, MPV_EVENT_FILE_LOADED, MPV_EVENT_NONE,
    MPV_EVENT_PROPERTY_CHANGE, MPV_EVENT_SHUTDOWN, MPV_EVENT_VIDEO_RECONFIG, MPV_FORMAT_DOUBLE,
    MPV_FORMAT_FLAG, MPV_FORMAT_INT64, MPV_FORMAT_STRING,
};
use crate::smtc::{SmtcController, SmtcStatus};
use crate::video_host::VideoHost;
use serde::{Deserialize, Serialize};
use std::ffi::CStr;
use std::os::raw::c_int;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const PROP_TIME_POS: u64 = 1;
const PROP_DURATION: u64 = 2;
const PROP_PAUSE: u64 = 3;
const PROP_VOLUME: u64 = 4;
const PROP_MUTE: u64 = 5;
const PROP_VIDEO_W: u64 = 6;
const PROP_VIDEO_H: u64 = 7;
const PROP_MEDIA_TITLE: u64 = 8;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LoopMode {
    Off,
    One,
    All,
}

impl LoopMode {
    pub fn from_str(s: &str) -> Self {
        match s {
            "one" => Self::One,
            "all" => Self::All,
            _ => Self::Off,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    pub id: Option<i64>,
    pub path: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: Option<f64>,
    pub is_video: bool,
    pub thumb_key: Option<String>,
}

impl QueueItem {
    pub fn from_path(path: &str) -> Self {
        let p = Path::new(path);
        let title = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(path)
            .to_string();
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        let is_video = matches!(
            ext.as_str(),
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "flv" | "m4v" | "ts" | "mts" | "3gp" | "ogv"
        );
        Self {
            id: None,
            path: path.to_string(),
            title,
            artist: None,
            album: None,
            duration: None,
            is_video,
            thumb_key: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackState {
    pub current: Option<QueueItem>,
    pub queue: Vec<QueueItem>,
    pub current_index: Option<usize>,
    pub playing: bool,
    pub paused: bool,
    pub position: f64,
    pub duration: f64,
    pub volume: f64,
    pub muted: bool,
    pub loop_mode: LoopMode,
    pub shuffle: bool,
    pub has_video: bool,
    pub video_width: i64,
    pub video_height: i64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressPayload {
    pub position: f64,
    pub duration: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsUpdatedPayload {
    pub path: String,
    pub play_count: i64,
}

struct MpvCtx(*mut mpv_handle);
unsafe impl Send for MpvCtx {}
unsafe impl Sync for MpvCtx {}

struct MutableState {
    queue: Vec<QueueItem>,
    current_index: Option<usize>,
    history: Vec<usize>,
    rng_seed: u64,
    paused: bool,
    has_active_file: bool,
    scrobbled_current: bool,
    position: f64,
    duration: f64,
    volume: f64,
    muted: bool,
    loop_mode: LoopMode,
    shuffle: bool,
    has_video: bool,
    video_width: i64,
    video_height: i64,
    error: Option<String>,
}

impl MutableState {
    fn pick_next_random(&mut self) -> Option<usize> {
        let cur = self.current_index;
        let len = self.queue.len();
        if let Some(c) = cur {
            self.history.push(c);
            if self.history.len() > 64 {
                self.history.remove(0);
            }
        }
        next_random_index(&mut self.rng_seed, len, cur)
    }
}

pub struct PlayerController {
    api: MpvApi,
    ctx: MpvCtx,
    video_host: Arc<VideoHost>,
    db: Arc<Database>,
    state: Mutex<MutableState>,
    smtc: Mutex<Option<Arc<SmtcController>>>,
    media_hook_active: Arc<AtomicBool>,
    last_media_key: Mutex<Option<(String, Instant)>>,
    shutdown: AtomicBool,
    app: AppHandle,
}

impl PlayerController {
    pub fn init(app: AppHandle, video_host: Arc<VideoHost>, db: Arc<Database>) -> Result<Arc<Self>, String> {
        let api = MpvApi::load()?;
        let ctx = api.create()?;

        api.set_option_i64(ctx, "wid", video_host.hwnd() as i64)?;
        api.set_option_string(ctx, "vo", "gpu")?;
        api.set_option_string(ctx, "hwdec", "auto-safe")?;
        api.set_option_string(ctx, "osc", "no")?;
        api.set_option_string(ctx, "osd-level", "0")?;
        api.set_option_string(ctx, "input-default-bindings", "no")?;
        api.set_option_string(ctx, "input-vo-keyboard", "no")?;
        api.set_option_string(ctx, "input-cursor", "no")?;
        api.set_option_string(ctx, "ytdl", "no")?;
        api.set_option_string(ctx, "audio-display", "no")?;
        api.set_option_string(ctx, "keep-open", "no")?;
        api.set_option_string(ctx, "idle", "yes")?;
        api.set_option_string(ctx, "force-window", "no")?;
        let initial_volume = db
            .get_setting("volume")
            .ok()
            .flatten()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.0, 130.0))
            .unwrap_or(85.0);
        let initial_muted = db
            .get_setting("muted")
            .ok()
            .flatten()
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false);

        api.set_option_string(ctx, "volume-max", "130")?;
        api.set_option_string(ctx, "volume", &format!("{:.1}", initial_volume))?;
        if initial_muted {
            api.set_option_string(ctx, "mute", "yes")?;
        }

        api.initialize(ctx)?;

        api.observe_property(ctx, PROP_TIME_POS, "time-pos", MPV_FORMAT_DOUBLE)?;
        api.observe_property(ctx, PROP_DURATION, "duration", MPV_FORMAT_DOUBLE)?;
        api.observe_property(ctx, PROP_PAUSE, "pause", MPV_FORMAT_FLAG)?;
        api.observe_property(ctx, PROP_VOLUME, "volume", MPV_FORMAT_DOUBLE)?;
        api.observe_property(ctx, PROP_MUTE, "mute", MPV_FORMAT_FLAG)?;
        api.observe_property(ctx, PROP_VIDEO_W, "video-params/w", MPV_FORMAT_INT64)?;
        api.observe_property(ctx, PROP_VIDEO_H, "video-params/h", MPV_FORMAT_INT64)?;
        api.observe_property(ctx, PROP_MEDIA_TITLE, "media-title", MPV_FORMAT_STRING)?;

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e3779b97f4a7c15)
            ^ 0x517cc1b727220a95;

        let controller = Arc::new(Self {
            api,
            ctx: MpvCtx(ctx),
            video_host,
            db,
            state: Mutex::new(MutableState {
                queue: Vec::new(),
                current_index: None,
                history: Vec::new(),
                rng_seed: if seed == 0 { 1 } else { seed },
                paused: true,
                has_active_file: false,
                scrobbled_current: false,
                position: 0.0,
                duration: 0.0,
                volume: initial_volume,
                muted: initial_muted,
                loop_mode: LoopMode::Off,
                shuffle: false,
                has_video: false,
                video_width: 0,
                video_height: 0,
                error: None,
            }),
            smtc: Mutex::new(None),
            media_hook_active: Arc::new(AtomicBool::new(false)),
            last_media_key: Mutex::new(None),
            shutdown: AtomicBool::new(false),
            app,
        });

        let runner = Arc::clone(&controller);
        std::thread::Builder::new()
            .name("flaxx-mpv-events".into())
            .spawn(move || runner.event_loop())
            .map_err(|e| format!("No se pudo iniciar hilo de eventos mpv: {}", e))?;

        Ok(controller)
    }

    pub fn snapshot(&self) -> PlaybackState {
        let s = self.state.lock().unwrap();
        let current = s.current_index.and_then(|i| s.queue.get(i).cloned());
        PlaybackState {
            current,
            queue: s.queue.clone(),
            current_index: s.current_index,
            playing: s.has_active_file && !s.paused,
            paused: s.paused,
            position: s.position,
            duration: s.duration,
            volume: s.volume,
            muted: s.muted,
            loop_mode: s.loop_mode,
            shuffle: s.shuffle,
            has_video: s.has_video,
            video_width: s.video_width,
            video_height: s.video_height,
            error: s.error.clone(),
        }
    }

    pub fn media_hook_active(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.media_hook_active)
    }

    pub fn attach_smtc(&self, smtc: Arc<SmtcController>) {
        *self.smtc.lock().unwrap() = Some(smtc);
        self.sync_smtc(&self.snapshot());
    }

    fn sync_smtc(&self, snap: &PlaybackState) {
        let has_active = self.state.lock().unwrap().has_active_file;
        let guard = self.smtc.lock().unwrap();
        let Some(smtc) = guard.as_ref() else {
            return;
        };
        let status = if !has_active || snap.current.is_none() {
            SmtcStatus::Stopped
        } else if snap.playing {
            SmtcStatus::Playing
        } else {
            SmtcStatus::Paused
        };
        if let Some(ref cur) = snap.current {
            smtc.update(
                status,
                &cur.title,
                cur.artist.as_deref().unwrap_or(""),
                cur.album.as_deref().unwrap_or(""),
                snap.has_video || cur.is_video,
            );
        } else {
            smtc.update(SmtcStatus::Stopped, "", "", "", false);
        }
    }

    pub fn handle_media_key(&self, action: &str, from_smtc: bool) -> Result<(), String> {
        let norm_group = match action {
            "play" | "pause" | "play_pause" => "transport_play_pause",
            other => other,
        };
        {
            let mut last = self.last_media_key.lock().unwrap();
            let now = Instant::now();
            if let Some((ref prev_group, prev_time)) = *last {
                if prev_group == norm_group && now.duration_since(prev_time) < Duration::from_millis(180) {
                    return Ok(());
                }
            }
            *last = Some((norm_group.to_string(), now));
        }

        let _ = from_smtc;
        match action {
            "play_pause" => self.toggle_pause(),
            "play" => {
                let has_file = self.state.lock().unwrap().has_active_file;
                if has_file {
                    self.set_pause(false)
                } else {
                    self.toggle_pause()
                }
            }
            "pause" => {
                let has_file = self.state.lock().unwrap().has_active_file;
                if has_file {
                    self.set_pause(true)
                } else {
                    Ok(())
                }
            }
            "stop" => self.stop(),
            "next" => self.next(),
            "prev" => self.prev(),
            "ff" => self.seek_relative(10.0),
            "rw" => self.seek_relative(-10.0),
            "mute" => self.toggle_mute(),
            "vol_up" => {
                let v = self.state.lock().unwrap().volume;
                self.set_volume((v + 5.0).min(100.0))
            }
            "vol_down" => {
                let v = self.state.lock().unwrap().volume;
                self.set_volume((v - 5.0).max(0.0))
            }
            _ => Ok(()),
        }
    }

    fn emit_state(&self) {
        let has_active = self.state.lock().unwrap().has_active_file;
        self.media_hook_active.store(has_active, Ordering::Relaxed);
        let snap = self.snapshot();
        self.sync_smtc(&snap);
        let _ = self.app.emit("player:state", snap);
    }

    pub fn set_queue_and_play(&self, items: Vec<QueueItem>, start_index: usize) -> Result<(), String> {
        if items.is_empty() {
            return self.stop();
        }
        let idx = start_index.min(items.len() - 1);
        let path = items[idx].path.clone();
        {
            let mut s = self.state.lock().unwrap();
            s.queue = items;
            s.current_index = Some(idx);
            s.history.clear();
            s.error = None;
        }
        self.load_internal(&path, true)
    }

    pub fn open_external_files(&self, items: Vec<QueueItem>) -> Result<(), String> {
        if items.is_empty() {
            return Ok(());
        }
        let mode = determine_external_loop_mode(items.len());
        self.set_loop_mode(mode)?;
        self.set_queue_and_play(items, 0)
    }

    pub fn set_queue_and_shuffle(&self, items: Vec<QueueItem>) -> Result<(), String> {
        if items.is_empty() {
            return self.stop();
        }
        let idx = {
            let mut s = self.state.lock().unwrap();
            s.shuffle = true;
            s.history.clear();
            let pick = next_random_index(&mut s.rng_seed, items.len(), None).unwrap_or(0);
            s.queue = items;
            s.current_index = Some(pick);
            s.error = None;
            pick
        };
        let path = {
            let s = self.state.lock().unwrap();
            s.queue[idx].path.clone()
        };
        self.load_internal(&path, true)
    }

    pub fn play_index(&self, index: usize) -> Result<(), String> {
        let path = {
            let mut s = self.state.lock().unwrap();
            if index >= s.queue.len() {
                return Err("Índice fuera de rango".into());
            }
            s.current_index = Some(index);
            s.error = None;
            s.queue[index].path.clone()
        };
        self.load_internal(&path, true)
    }

    pub fn load_single(&self, path: &str, auto_play: bool) -> Result<(), String> {
        let item = QueueItem::from_path(path);
        self.set_loop_mode(LoopMode::One)?;
        {
            let mut s = self.state.lock().unwrap();
            s.queue = vec![item];
            s.current_index = Some(0);
            s.history.clear();
            s.error = None;
        }
        self.load_internal(path, auto_play)
    }

    fn load_internal(&self, path: &str, auto_play: bool) -> Result<(), String> {
        if !Path::new(path).exists() {
            let msg = format!("Archivo no encontrado: {}", path);
            {
                let mut s = self.state.lock().unwrap();
                s.error = Some(msg.clone());
                s.has_active_file = false;
                s.paused = true;
            }
            self.emit_state();
            return Err(msg);
        }

        {
            let mut s = self.state.lock().unwrap();
            s.position = 0.0;
            s.duration = 0.0;
            s.has_video = false;
            s.video_width = 0;
            s.video_height = 0;
            s.error = None;
            s.has_active_file = true;
            s.scrobbled_current = false;
            s.paused = !auto_play;
        }

        self.api.set_property_flag(self.ctx.0, "pause", !auto_play)?;
        self.api.command(self.ctx.0, &["loadfile", path, "replace"])?;
        self.video_host.bring_to_top_if_visible();
        self.emit_state();
        Ok(())
    }

    pub fn toggle_pause(&self) -> Result<(), String> {
        let (has_file, paused) = {
            let s = self.state.lock().unwrap();
            (s.has_active_file, s.paused)
        };
        if !has_file {
            // If queue has tracks, start playing current or index 0
            let idx = {
                let s = self.state.lock().unwrap();
                s.current_index.or(if s.queue.is_empty() { None } else { Some(0) })
            };
            if let Some(i) = idx {
                return self.play_index(i);
            }
            return Ok(());
        }
        self.set_pause(!paused)
    }

    pub fn set_pause(&self, paused: bool) -> Result<(), String> {
        self.api.set_property_flag(self.ctx.0, "pause", paused)?;
        {
            let mut s = self.state.lock().unwrap();
            s.paused = paused;
        }
        self.emit_state();
        Ok(())
    }

    pub fn stop(&self) -> Result<(), String> {
        let _ = self.api.command(self.ctx.0, &["stop"]);
        {
            let mut s = self.state.lock().unwrap();
            s.has_active_file = false;
            s.paused = true;
            s.position = 0.0;
            s.duration = 0.0;
            s.has_video = false;
            s.video_width = 0;
            s.video_height = 0;
        }
        self.emit_state();
        Ok(())
    }

    pub fn seek_absolute(&self, position_secs: f64) -> Result<(), String> {
        let clamped = position_secs.max(0.0);
        let pos_str = format!("{:.3}", clamped);
        self.api.command(self.ctx.0, &["seek", &pos_str, "absolute"])?;
        {
            let mut s = self.state.lock().unwrap();
            s.position = clamped;
        }
        let _ = self.app.emit(
            "player:progress",
            ProgressPayload {
                position: clamped,
                duration: self.state.lock().unwrap().duration,
            },
        );
        Ok(())
    }

    pub fn seek_relative(&self, delta_secs: f64) -> Result<(), String> {
        let (pos, dur) = {
            let s = self.state.lock().unwrap();
            (s.position, s.duration)
        };
        let target = if dur > 0.0 {
            (pos + delta_secs).clamp(0.0, dur)
        } else {
            (pos + delta_secs).max(0.0)
        };
        self.seek_absolute(target)
    }

    pub fn set_volume(&self, volume: f64) -> Result<(), String> {
        let v = volume.clamp(0.0, 130.0);
        self.api.set_property_f64(self.ctx.0, "volume", v)?;
        let unmuted = {
            let mut s = self.state.lock().unwrap();
            s.volume = v;
            if v > 0.0 && s.muted {
                let _ = self.api.set_property_flag(self.ctx.0, "mute", false);
                s.muted = false;
                true
            } else {
                false
            }
        };
        let _ = self.db.set_setting("volume", &format!("{:.1}", v));
        if unmuted {
            let _ = self.db.set_setting("muted", "0");
        }
        self.emit_state();
        Ok(())
    }

    pub fn toggle_mute(&self) -> Result<(), String> {
        let muted = self.state.lock().unwrap().muted;
        let next = !muted;
        self.api.set_property_flag(self.ctx.0, "mute", next)?;
        {
            let mut s = self.state.lock().unwrap();
            s.muted = next;
        }
        let _ = self.db.set_setting("muted", if next { "1" } else { "0" });
        self.emit_state();
        Ok(())
    }

    pub fn set_loop_mode(&self, mode: LoopMode) -> Result<(), String> {
        let loop_file = match mode {
            LoopMode::One => "inf",
            _ => "no",
        };
        self.api.set_property_string(self.ctx.0, "loop-file", loop_file)?;
        {
            let mut s = self.state.lock().unwrap();
            s.loop_mode = mode;
        }
        self.emit_state();
        Ok(())
    }

    pub fn toggle_shuffle(&self) -> Result<(), String> {
        {
            let mut s = self.state.lock().unwrap();
            s.shuffle = !s.shuffle;
        }
        self.emit_state();
        Ok(())
    }

    pub fn next(&self) -> Result<(), String> {
        let next_idx = {
            let mut s = self.state.lock().unwrap();
            if s.queue.is_empty() {
                None
            } else if s.shuffle {
                s.pick_next_random()
            } else if let Some(idx) = s.current_index {
                if idx + 1 < s.queue.len() {
                    Some(idx + 1)
                } else if s.loop_mode == LoopMode::All {
                    Some(0)
                } else {
                    None
                }
            } else {
                Some(0)
            }
        };
        if let Some(i) = next_idx {
            self.play_index(i)
        } else {
            Ok(())
        }
    }

    pub fn prev(&self) -> Result<(), String> {
        let (pos, prev_idx) = {
            let mut s = self.state.lock().unwrap();
            let pos = s.position;
            let prev = if s.queue.is_empty() {
                None
            } else if pos <= 3.0 && s.shuffle && !s.history.is_empty() {
                s.history.pop().filter(|&i| i < s.queue.len())
            } else if let Some(idx) = s.current_index {
                if idx > 0 {
                    Some(idx - 1)
                } else if s.loop_mode == LoopMode::All {
                    Some(s.queue.len() - 1)
                } else {
                    Some(0)
                }
            } else {
                Some(0)
            };
            (pos, prev)
        };
        if pos > 3.0 {
            return self.seek_absolute(0.0);
        }
        if let Some(i) = prev_idx {
            self.play_index(i)
        } else {
            Ok(())
        }
    }

    pub fn set_video_rect(&self, x: i32, y: i32, width: i32, height: i32, visible: bool) {
        self.video_host.set_rect(x, y, width, height, visible);
    }

    fn handle_eof(&self) {
        let next_idx = {
            let mut s = self.state.lock().unwrap();
            match s.loop_mode {
                LoopMode::One => {
                    // loop-file=inf handles seamless looping; fallback only if needed
                    None
                }
                LoopMode::All => {
                    if s.queue.is_empty() {
                        s.has_active_file = false;
                        s.paused = true;
                        None
                    } else if s.shuffle {
                        s.pick_next_random()
                    } else {
                        let next = s.current_index.map(|i| (i + 1) % s.queue.len()).unwrap_or(0);
                        Some(next)
                    }
                }
                LoopMode::Off => {
                    if s.shuffle && s.queue.len() > 1 {
                        s.pick_next_random()
                    } else if let Some(i) = s.current_index {
                        if i + 1 < s.queue.len() {
                            Some(i + 1)
                        } else {
                            s.has_active_file = false;
                            s.paused = true;
                            s.position = 0.0;
                            None
                        }
                    } else {
                        s.has_active_file = false;
                        s.paused = true;
                        None
                    }
                }
            }
        };

        if let Some(idx) = next_idx {
            let _ = self.play_index(idx);
        } else {
            self.emit_state();
        }
    }

    fn event_loop(self: Arc<Self>) {
        let mut last_progress_emit = Instant::now();
        while !self.shutdown.load(Ordering::Relaxed) {
            let ev = self.api.wait_event(self.ctx.0, 0.25);
            match ev.event_id {
                MPV_EVENT_NONE => {}
                MPV_EVENT_SHUTDOWN => break,
                MPV_EVENT_FILE_LOADED => {
                    let mut changed = false;
                    {
                        let mut s = self.state.lock().unwrap();
                        if let Ok(dur) = self.api.get_property_f64(self.ctx.0, "duration") {
                            s.duration = dur;
                            changed = true;
                        }
                        if let Ok(p) = self.api.get_property_flag(self.ctx.0, "pause") {
                            s.paused = p;
                            changed = true;
                        }
                        if let Some(mt) = self.api.get_property_string(self.ctx.0, "media-title") {
                            if !mt.is_empty() {
                                if let Some(idx) = s.current_index {
                                    if let Some(item) = s.queue.get_mut(idx) {
                                        if item.artist.is_none() && item.title == Path::new(&item.path).file_stem().and_then(|x| x.to_str()).unwrap_or("") {
                                            item.title = mt;
                                            changed = true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    self.video_host.bring_to_top_if_visible();
                    if changed {
                        self.emit_state();
                    }
                }
                MPV_EVENT_VIDEO_RECONFIG => {
                    self.video_host.bring_to_top_if_visible();
                }
                MPV_EVENT_END_FILE => {
                    if !ev.data.is_null() {
                        let end = unsafe { &*(ev.data as *const mpv_event_end_file) };
                        if end.reason == MPV_END_FILE_REASON_EOF {
                            self.handle_eof();
                        } else if end.reason == MPV_END_FILE_REASON_ERROR {
                            let err_msg = self.api.err_str(end.error);
                            {
                                let mut s = self.state.lock().unwrap();
                                s.error = Some(format!("Error al reproducir: {}", err_msg));
                                s.has_active_file = false;
                                s.paused = true;
                            }
                            self.emit_state();
                        }
                    }
                }
                MPV_EVENT_PROPERTY_CHANGE => {
                    if ev.data.is_null() {
                        continue;
                    }
                    let prop = unsafe { &*(ev.data as *const mpv_event_property) };
                    match ev.reply_userdata {
                        PROP_TIME_POS => {
                            if prop.format == MPV_FORMAT_DOUBLE && !prop.data.is_null() {
                                let pos = unsafe { *(prop.data as *const f64) };
                                let (dur, scrobble_path) = {
                                    let mut s = self.state.lock().unwrap();
                                    let prev_pos = s.position;
                                    s.position = pos;
                                    if s.loop_mode == LoopMode::One
                                        && s.scrobbled_current
                                        && s.duration > 2.0
                                        && prev_pos > s.duration * 0.5
                                        && pos < 1.5
                                    {
                                        s.scrobbled_current = false;
                                    }
                                    let path_to_record = if !s.scrobbled_current
                                        && s.has_active_file
                                        && should_count_play(pos, s.duration)
                                    {
                                        s.scrobbled_current = true;
                                        s.current_index
                                            .and_then(|i| s.queue.get(i))
                                            .map(|item| item.path.clone())
                                    } else {
                                        None
                                    };
                                    (s.duration, path_to_record)
                                };
                                if let Some(path) = scrobble_path {
                                    if let Ok(Some(play_count)) = self.db.record_play_by_path(&path) {
                                        let _ = self.app.emit(
                                            "library:stats-updated",
                                            StatsUpdatedPayload { path, play_count },
                                        );
                                    }
                                }
                                if last_progress_emit.elapsed() >= Duration::from_millis(120) {
                                    last_progress_emit = Instant::now();
                                    let _ = self.app.emit(
                                        "player:progress",
                                        ProgressPayload {
                                            position: pos,
                                            duration: dur,
                                        },
                                    );
                                }
                            }
                        }
                        PROP_DURATION => {
                            if prop.format == MPV_FORMAT_DOUBLE && !prop.data.is_null() {
                                let dur = unsafe { *(prop.data as *const f64) };
                                let pos = {
                                    let mut s = self.state.lock().unwrap();
                                    s.duration = dur;
                                    if let Some(idx) = s.current_index {
                                        if let Some(item) = s.queue.get_mut(idx) {
                                            item.duration = Some(dur);
                                        }
                                    }
                                    s.position
                                };
                                let _ = self.app.emit(
                                    "player:progress",
                                    ProgressPayload {
                                        position: pos,
                                        duration: dur,
                                    },
                                );
                                self.emit_state();
                            }
                        }
                        PROP_PAUSE => {
                            if prop.format == MPV_FORMAT_FLAG && !prop.data.is_null() {
                                let paused = unsafe { *(prop.data as *const c_int) } != 0;
                                let changed = {
                                    let mut s = self.state.lock().unwrap();
                                    if s.paused != paused {
                                        s.paused = paused;
                                        true
                                    } else {
                                        false
                                    }
                                };
                                if changed {
                                    self.emit_state();
                                }
                            }
                        }
                        PROP_VOLUME => {
                            if prop.format == MPV_FORMAT_DOUBLE && !prop.data.is_null() {
                                let vol = unsafe { *(prop.data as *const f64) };
                                let changed = {
                                    let mut s = self.state.lock().unwrap();
                                    if (s.volume - vol).abs() > 0.1 {
                                        s.volume = vol;
                                        true
                                    } else {
                                        false
                                    }
                                };
                                if changed {
                                    self.emit_state();
                                }
                            }
                        }
                        PROP_MUTE => {
                            if prop.format == MPV_FORMAT_FLAG && !prop.data.is_null() {
                                let muted = unsafe { *(prop.data as *const c_int) } != 0;
                                let changed = {
                                    let mut s = self.state.lock().unwrap();
                                    if s.muted != muted {
                                        s.muted = muted;
                                        true
                                    } else {
                                        false
                                    }
                                };
                                if changed {
                                    self.emit_state();
                                }
                            }
                        }
                        PROP_VIDEO_W => {
                            let w = if prop.format == MPV_FORMAT_INT64 && !prop.data.is_null() {
                                unsafe { *(prop.data as *const i64) }
                            } else {
                                0
                            };
                            let changed = {
                                let mut s = self.state.lock().unwrap();
                                let has_v = w > 0;
                                if s.video_width != w || s.has_video != has_v {
                                    s.video_width = w;
                                    s.has_video = has_v;
                                    if let Some(idx) = s.current_index {
                                        if let Some(item) = s.queue.get_mut(idx) {
                                            item.is_video = has_v;
                                        }
                                    }
                                    true
                                } else {
                                    false
                                }
                            };
                            if changed {
                                self.emit_state();
                            }
                        }
                        PROP_VIDEO_H => {
                            let h = if prop.format == MPV_FORMAT_INT64 && !prop.data.is_null() {
                                unsafe { *(prop.data as *const i64) }
                            } else {
                                0
                            };
                            let changed = {
                                let mut s = self.state.lock().unwrap();
                                if s.video_height != h {
                                    s.video_height = h;
                                    true
                                } else {
                                    false
                                }
                            };
                            if changed {
                                self.emit_state();
                            }
                        }
                        PROP_MEDIA_TITLE => {
                            if prop.format == MPV_FORMAT_STRING && !prop.data.is_null() {
                                let cptr = unsafe { *(prop.data as *const *const std::os::raw::c_char) };
                                if !cptr.is_null() {
                                    let title = unsafe { CStr::from_ptr(cptr).to_string_lossy().into_owned() };
                                    if !title.is_empty() {
                                        let mut s = self.state.lock().unwrap();
                                        if let Some(idx) = s.current_index {
                                            if let Some(item) = s.queue.get_mut(idx) {
                                                if item.artist.is_none() {
                                                    item.title = title;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

impl Drop for PlayerController {
    fn drop(&mut self) {
        if let Some(smtc) = self.smtc.lock().unwrap().as_ref() {
            smtc.update(SmtcStatus::Closed, "", "", "", false);
        }
        self.shutdown.store(true, Ordering::Relaxed);
        self.api.wakeup(self.ctx.0);
        self.api.terminate_destroy(self.ctx.0);
    }
}

pub fn determine_external_loop_mode(count: usize) -> LoopMode {
    if count <= 1 {
        LoopMode::One
    } else {
        LoopMode::All
    }
}

pub fn should_count_play(position: f64, duration: f64) -> bool {
    duration > 0.5 && position > duration * 0.5
}

pub fn next_random_index(seed: &mut u64, len: usize, current: Option<usize>) -> Option<usize> {
    if len == 0 {
        return None;
    }
    if len == 1 {
        return Some(0);
    }
    let mut x = if *seed == 0 { 0x9e3779b97f4a7c15 } else { *seed };
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *seed = x;
    match current {
        Some(cur) => {
            let pick = (x as usize) % (len - 1);
            Some(if pick >= cur { pick + 1 } else { pick })
        }
        None => Some((x as usize) % len),
    }
}

#[cfg(test)]
mod tests {
    use super::{determine_external_loop_mode, next_random_index, should_count_play, LoopMode};

    #[test]
    fn test_external_open_auto_loop_mode() {
        assert_eq!(determine_external_loop_mode(1), LoopMode::One);
        assert_eq!(determine_external_loop_mode(2), LoopMode::All);
        assert_eq!(determine_external_loop_mode(5), LoopMode::All);
    }

    #[test]
    fn test_fifty_percent_play_threshold() {
        assert!(!should_count_play(0.0, 200.0));
        assert!(!should_count_play(100.0, 200.0)); // exactly 50% -> not yet > 50%
        assert!(should_count_play(100.1, 200.0));  // > 50% -> counts!
        assert!(!should_count_play(0.3, 0.4));     // ignores invalid/tiny duration
    }

    #[test]
    fn test_shuffle_avoids_repeating_current_track() {
        let mut seed = 123456789u64;
        for cur in 0..5 {
            for _ in 0..20 {
                let next = next_random_index(&mut seed, 5, Some(cur)).unwrap();
                assert_ne!(next, cur);
                assert!(next < 5);
            }
        }
        assert_eq!(next_random_index(&mut seed, 1, Some(0)), Some(0));
        assert_eq!(next_random_index(&mut seed, 0, None), None);
    }
}
