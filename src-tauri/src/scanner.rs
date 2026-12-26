use crate::db::{Database, FolderRow, ScannedTrack};
use crate::mpv_sys::{mpv_handle, MpvApi, MPV_EVENT_END_FILE, MPV_EVENT_FILE_LOADED};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::BufWriter;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub scanning: bool,
    pub scanned: usize,
    pub added: usize,
    pub folder: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanComplete {
    pub total_tracks: i64,
    pub added_or_updated: usize,
    pub removed: usize,
}

pub struct Scanner {
    scanning: AtomicBool,
    rescan_requested: AtomicBool,
}

impl Scanner {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            scanning: AtomicBool::new(false),
            rescan_requested: AtomicBool::new(false),
        })
    }

    pub fn is_scanning(&self) -> bool {
        self.scanning.load(Ordering::Relaxed)
    }

    pub fn trigger_scan(
        self: &Arc<Self>,
        db: Arc<Database>,
        thumbs_dir: PathBuf,
        app: Option<AppHandle>,
    ) {
        if self.scanning.swap(true, Ordering::SeqCst) {
            self.rescan_requested.store(true, Ordering::SeqCst);
            return;
        }
        let me = Arc::clone(self);
        std::thread::Builder::new()
            .name("flaxx-library-scan".into())
            .spawn(move || {
                loop {
                    me.rescan_requested.store(false, Ordering::SeqCst);
                    let res = run_scan(&db, &thumbs_dir, app.as_ref());
                    if !me.rescan_requested.load(Ordering::SeqCst) {
                        me.scanning.store(false, Ordering::SeqCst);
                        if let (Some(handle), Ok(summary)) = (app.as_ref(), res) {
                            let _ = handle.emit("library:scan-complete", summary);
                        }
                        break;
                    }
                }
            })
            .ok();
    }
}

pub fn is_audio_ext(ext: &str) -> bool {
    matches!(
        ext,
        "mp3" | "flac" | "wav" | "aac" | "ogg" | "opus" | "m4a" | "wma" | "alac" | "aiff" | "ape" | "wv"
    )
}

pub fn is_video_ext(ext: &str) -> bool {
    matches!(
        ext,
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "flv" | "m4v" | "ts" | "mts" | "3gp" | "ogv"
    )
}

fn fnv1a_hex(input: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in input.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}.jpg", hash)
}

fn save_resized_jpeg(bytes: &[u8], dest: &Path) -> bool {
    if dest.exists() {
        return true;
    }
    let Ok(img) = image::load_from_memory(bytes) else {
        return false;
    };
    let thumb = if img.width() > 256 || img.height() > 256 {
        img.resize(256, 256, FilterType::Triangle)
    } else {
        img
    };
    let rgb = thumb.to_rgb8();
    let Ok(file) = File::create(dest) else {
        return false;
    };
    let mut writer = BufWriter::new(file);
    let mut encoder = JpegEncoder::new_with_quality(&mut writer, 82);
    encoder.encode_image(&rgb).is_ok()
}

fn find_folder_cover(
    dir: &Path,
    thumbs_dir: &Path,
    cache: &mut HashMap<PathBuf, Option<String>>,
) -> Option<String> {
    if let Some(cached) = cache.get(dir) {
        return cached.clone();
    }
    let candidates = [
        "cover.jpg",
        "cover.jpeg",
        "cover.png",
        "folder.jpg",
        "folder.png",
        "front.jpg",
        "album.jpg",
    ];
    let mut found: Option<String> = None;
    for name in candidates {
        let p = dir.join(name);
        if p.is_file() {
            if let Ok(bytes) = std::fs::read(&p) {
                let key = fnv1a_hex(&dir.to_string_lossy());
                if save_resized_jpeg(&bytes, &thumbs_dir.join(&key)) {
                    found = Some(key);
                    break;
                }
            }
        }
    }
    cache.insert(dir.to_path_buf(), found.clone());
    found
}

struct MpvProber {
    api: MpvApi,
    ctx: *mut mpv_handle,
}

impl MpvProber {
    fn new() -> Option<Self> {
        let api = MpvApi::load().ok()?;
        let ctx = api.create().ok()?;
        let _ = api.set_option_string(ctx, "vo", "null");
        let _ = api.set_option_string(ctx, "ao", "null");
        let _ = api.set_option_string(ctx, "idle", "yes");
        let _ = api.set_option_string(ctx, "ytdl", "no");
        let _ = api.set_option_string(ctx, "audio-display", "no");
        api.initialize(ctx).ok()?;
        Some(Self { api, ctx })
    }

    fn probe_duration(&self, path: &str) -> f64 {
        if self.api.command(self.ctx, &["loadfile", path, "replace"]).is_err() {
            return 0.0;
        }
        for _ in 0..50 {
            let ev = self.api.wait_event(self.ctx, 0.04);
            if ev.event_id == MPV_EVENT_FILE_LOADED {
                return self.api.get_property_f64(self.ctx, "duration").unwrap_or(0.0);
            }
            if ev.event_id == MPV_EVENT_END_FILE {
                // Drain stop from previous file or error
                if let Ok(d) = self.api.get_property_f64(self.ctx, "duration") {
                    if d > 0.0 {
                        return d;
                    }
                }
            }
        }
        0.0
    }
}

impl Drop for MpvProber {
    fn drop(&mut self) {
        self.api.terminate_destroy(self.ctx);
    }
}

fn ffprobe_duration(path: &str) -> Option<f64> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            path,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim().parse::<f64>().ok().filter(|d| d.is_finite() && *d > 0.0)
}

fn extract_video_thumb(path: &str, dest: &Path) -> bool {
    if dest.exists() {
        return true;
    }
    let dest_str = dest.to_string_lossy();
    for seek in ["1.5", "0"] {
        let ok = Command::new("ffmpeg")
            .args([
                "-y",
                "-ss",
                seek,
                "-i",
                path,
                "-frames:v",
                "1",
                "-vf",
                "scale=256:-2",
                "-q:v",
                "5",
                &dest_str,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success() && dest.exists())
            .unwrap_or(false);
        if ok {
            return true;
        }
    }
    false
}

pub fn run_scan(
    db: &Database,
    thumbs_dir: &Path,
    app: Option<&AppHandle>,
) -> Result<ScanComplete, String> {
    let _ = std::fs::create_dir_all(thumbs_dir);
    let folders: Vec<FolderRow> = db.list_folders()?;
    let mut total_added_or_updated = 0usize;
    let mut total_removed = 0usize;
    let mut scanned = 0usize;
    let mut last_emit = Instant::now();
    let mut folder_cover_cache: HashMap<PathBuf, Option<String>> = HashMap::new();
    let mut mpv_prober: Option<MpvProber> = None;

    for folder in folders {
        let root = Path::new(&folder.path);
        if !root.exists() {
            continue;
        }

        let existing = db.existing_folder_files(folder.id)?;
        let mut present_paths = HashSet::new();
        let mut batch: Vec<ScannedTrack> = Vec::with_capacity(100);

        for entry in WalkDir::new(root).follow_links(false).into_iter().filter_map(Result::ok) {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();

            let is_audio = is_audio_ext(&ext);
            let is_video = is_video_ext(&ext);
            if !is_audio && !is_video {
                continue;
            }

            let path_str = path.to_string_lossy().into_owned();
            present_paths.insert(path_str.clone());
            scanned += 1;

            let meta = entry.metadata().ok();
            let file_size = meta.as_ref().map(|m| m.len() as i64).unwrap_or(0);
            let mtime = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            if let Some((prev_sz, prev_mt, prev_thumb)) = existing.get(&path_str) {
                let thumb_ok = prev_thumb
                    .as_ref()
                    .map(|k| thumbs_dir.join(k).exists())
                    .unwrap_or(!is_video);
                if *prev_sz == file_size && *prev_mt == mtime && thumb_ok {
                    continue;
                }
            }

            let fallback_title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Sin título")
                .to_string();

            let mut title = fallback_title;
            let mut artist = String::new();
            let mut album = String::new();
            let mut duration = 0.0f64;
            let mut thumb_key: Option<String> = None;

            if let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) {
                duration = tagged.properties().duration().as_secs_f64();
                if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                    if let Some(t) = tag.title() {
                        let ts = t.trim();
                        if !ts.is_empty() {
                            title = ts.to_string();
                        }
                    }
                    if let Some(a) = tag.artist() {
                        artist = a.trim().to_string();
                    }
                    if let Some(al) = tag.album() {
                        album = al.trim().to_string();
                    }
                    if let Some(pic) = tag.pictures().first() {
                        let key_seed = if !album.is_empty() && !artist.is_empty() {
                            format!("{}::{}", artist.to_lowercase(), album.to_lowercase())
                        } else {
                            path_str.clone()
                        };
                        let key = fnv1a_hex(&key_seed);
                        if save_resized_jpeg(pic.data(), &thumbs_dir.join(&key)) {
                            thumb_key = Some(key);
                        }
                    }
                }
            }

            if thumb_key.is_none() && !is_video {
                if let Some(dir) = path.parent() {
                    thumb_key = find_folder_cover(dir, thumbs_dir, &mut folder_cover_cache);
                }
            }

            if is_video {
                if duration <= 0.0 {
                    duration = ffprobe_duration(&path_str).unwrap_or_else(|| {
                        if mpv_prober.is_none() {
                            mpv_prober = MpvProber::new();
                        }
                        mpv_prober
                            .as_ref()
                            .map(|p| p.probe_duration(&path_str))
                            .unwrap_or(0.0)
                    });
                }
                let key = fnv1a_hex(&format!("video::{}", path_str));
                if extract_video_thumb(&path_str, &thumbs_dir.join(&key)) {
                    thumb_key = Some(key);
                }
            } else if duration <= 0.0 {
                if mpv_prober.is_none() {
                    mpv_prober = MpvProber::new();
                }
                if let Some(p) = mpv_prober.as_ref() {
                    duration = p.probe_duration(&path_str);
                }
            }

            batch.push(ScannedTrack {
                path: path_str,
                folder_id: folder.id,
                title,
                artist,
                album,
                duration,
                is_video,
                thumb_key,
                file_size,
                mtime,
            });

            if batch.len() >= 100 {
                total_added_or_updated += db.upsert_tracks_batch(&batch)?;
                batch.clear();
            }

            if let Some(handle) = app {
                if last_emit.elapsed().as_millis() >= 150 {
                    last_emit = Instant::now();
                    let _ = handle.emit(
                        "library:scan-progress",
                        ScanProgress {
                            scanning: true,
                            scanned,
                            added: total_added_or_updated,
                            folder: folder.path.clone(),
                        },
                    );
                }
            }
        }

        if !batch.is_empty() {
            total_added_or_updated += db.upsert_tracks_batch(&batch)?;
        }
        total_removed += db.remove_missing_in_folder(folder.id, &present_paths)?;
    }

    let total_tracks = db.count_tracks()?;
    Ok(ScanComplete {
        total_tracks,
        added_or_updated: total_added_or_updated,
        removed: total_removed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_background_scan_real_media_and_thumbnail_cache() {
        let scratch = Path::new(
            "C:/Users/juanr/.gemini/antigravity/brain/20343a71-f1fc-4091-bc57-8c799dad0ad8/scratch",
        );
        if !scratch.exists() {
            return;
        }
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp_root = std::env::temp_dir().join(format!("flaxx_scan_test_{}", ts));
        let media_dir = tmp_root.join("media");
        let sub_dir = media_dir.join("sub");
        let thumbs_dir = tmp_root.join("thumbs");
        std::fs::create_dir_all(&sub_dir).unwrap();

        if scratch.join("test.mp3").exists() {
            std::fs::copy(scratch.join("test.mp3"), media_dir.join("test.mp3")).unwrap();
        }
        if scratch.join("test.flac").exists() {
            std::fs::copy(scratch.join("test.flac"), sub_dir.join("test.flac")).unwrap();
        }
        if scratch.join("test.mp4").exists() {
            std::fs::copy(scratch.join("test.mp4"), sub_dir.join("test.mp4")).unwrap();
        }

        let db = Database::open(&tmp_root.join("test.db")).unwrap();
        db.add_folder(&media_dir.to_string_lossy(), true).unwrap();

        let summary = run_scan(&db, &thumbs_dir, None).unwrap();
        assert_eq!(summary.total_tracks, 3);
        assert_eq!(summary.added_or_updated, 3);

        let tracks = db.query_tracks("all", None).unwrap();
        assert_eq!(tracks.len(), 3);
        assert!(tracks.iter().all(|t| t.duration > 1.0));

        // Verify cached video thumbnail was created
        let vid = tracks.iter().find(|t| t.is_video).unwrap();
        assert!(vid.thumb_key.is_some());
        assert!(thumbs_dir.join(vid.thumb_key.as_ref().unwrap()).exists());

        // Incremental rescan should skip unchanged files
        let second = run_scan(&db, &thumbs_dir, None).unwrap();
        assert_eq!(second.added_or_updated, 0);

        drop(db);
        let _ = std::fs::remove_dir_all(&tmp_root);
    }
}
