mod db;
mod mpv_sys;
mod player;
mod scanner;
mod video_host;

use db::{Database, FolderRow, PlaylistRow, TrackRow};
use player::{LoopMode, PlaybackState, PlayerController, QueueItem};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use scanner::Scanner;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{http::Response, Manager, State};
use video_host::{apply_windows_square_dark_frame, VideoHost};

struct AppState {
    player: Arc<PlayerController>,
    db: Arc<Database>,
    scanner: Arc<Scanner>,
    thumbs_dir: PathBuf,
}

#[tauri::command]
fn player_get_state(state: State<AppState>) -> PlaybackState {
    state.player.snapshot()
}

#[tauri::command]
fn player_load_files(
    state: State<AppState>,
    paths: Vec<String>,
    start_index: Option<usize>,
) -> Result<(), String> {
    let items: Vec<QueueItem> = paths.iter().map(|p| QueueItem::from_path(p)).collect();
    state.player.set_queue_and_play(items, start_index.unwrap_or(0))
}

#[tauri::command]
fn player_load_queue(
    state: State<AppState>,
    items: Vec<QueueItem>,
    start_index: Option<usize>,
) -> Result<(), String> {
    state.player.set_queue_and_play(items, start_index.unwrap_or(0))
}

#[tauri::command]
fn player_shuffle_queue(state: State<AppState>, items: Vec<QueueItem>) -> Result<(), String> {
    state.player.set_queue_and_shuffle(items)
}

#[tauri::command]
fn player_load_file(
    state: State<AppState>,
    path: String,
    auto_play: Option<bool>,
) -> Result<(), String> {
    state.player.load_single(&path, auto_play.unwrap_or(true))
}

#[tauri::command]
fn player_play_index(state: State<AppState>, index: usize) -> Result<(), String> {
    state.player.play_index(index)
}

#[tauri::command]
fn player_toggle_pause(state: State<AppState>) -> Result<(), String> {
    state.player.toggle_pause()
}

#[tauri::command]
fn player_set_pause(state: State<AppState>, paused: bool) -> Result<(), String> {
    state.player.set_pause(paused)
}

#[tauri::command]
fn player_stop(state: State<AppState>) -> Result<(), String> {
    state.player.stop()
}

#[tauri::command]
fn player_seek(state: State<AppState>, position: f64) -> Result<(), String> {
    state.player.seek_absolute(position)
}

#[tauri::command]
fn player_seek_relative(state: State<AppState>, delta: f64) -> Result<(), String> {
    state.player.seek_relative(delta)
}

#[tauri::command]
fn player_set_volume(state: State<AppState>, volume: f64) -> Result<(), String> {
    state.player.set_volume(volume)
}

#[tauri::command]
fn player_toggle_mute(state: State<AppState>) -> Result<(), String> {
    state.player.toggle_mute()
}

#[tauri::command]
fn player_set_loop_mode(state: State<AppState>, mode: String) -> Result<(), String> {
    state.player.set_loop_mode(LoopMode::from_str(&mode))
}

#[tauri::command]
fn player_toggle_shuffle(state: State<AppState>) -> Result<(), String> {
    state.player.toggle_shuffle()
}

#[tauri::command]
fn player_next(state: State<AppState>) -> Result<(), String> {
    state.player.next()
}

#[tauri::command]
fn player_prev(state: State<AppState>) -> Result<(), String> {
    state.player.prev()
}

#[tauri::command]
fn player_set_video_rect(
    window: tauri::WebviewWindow,
    state: State<AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    visible: bool,
) {
    let scale = window.scale_factor().unwrap_or(1.0);
    state.player.set_video_rect(
        (x * scale).round() as i32,
        (y * scale).round() as i32,
        (width * scale).round() as i32,
        (height * scale).round() as i32,
        visible,
    );
}

#[tauri::command]
fn library_list_folders(state: State<AppState>) -> Result<Vec<FolderRow>, String> {
    state.db.list_folders()
}

#[tauri::command]
fn library_add_folder(
    app: tauri::AppHandle,
    state: State<AppState>,
    path: String,
    is_default: bool,
) -> Result<FolderRow, String> {
    let row = state.db.add_folder(&path, is_default)?;
    state
        .scanner
        .trigger_scan(Arc::clone(&state.db), state.thumbs_dir.clone(), Some(app));
    Ok(row)
}

#[tauri::command]
fn library_set_default_folder(state: State<AppState>, id: i64) -> Result<(), String> {
    state.db.set_default_folder(id)
}

#[tauri::command]
fn library_remove_folder(state: State<AppState>, id: i64) -> Result<(), String> {
    state.db.remove_folder(id)
}

#[tauri::command]
fn library_scan(app: tauri::AppHandle, state: State<AppState>) {
    state
        .scanner
        .trigger_scan(Arc::clone(&state.db), state.thumbs_dir.clone(), Some(app));
}

#[tauri::command]
fn library_is_scanning(state: State<AppState>) -> bool {
    state.scanner.is_scanning()
}

#[tauri::command]
fn library_query_tracks(
    state: State<AppState>,
    filter: String,
    search: Option<String>,
) -> Result<Vec<TrackRow>, String> {
    state.db.query_tracks(&filter, search.as_deref())
}

#[tauri::command]
fn library_toggle_favorite(state: State<AppState>, track_id: i64) -> Result<bool, String> {
    state.db.toggle_favorite(track_id)
}

#[tauri::command]
fn playlist_list(state: State<AppState>) -> Result<Vec<PlaylistRow>, String> {
    state.db.list_playlists()
}

#[tauri::command]
fn playlist_create(state: State<AppState>, name: String) -> Result<PlaylistRow, String> {
    state.db.create_playlist(&name)
}

#[tauri::command]
fn playlist_rename(state: State<AppState>, id: i64, name: String) -> Result<(), String> {
    state.db.rename_playlist(id, &name)
}

#[tauri::command]
fn playlist_delete(state: State<AppState>, id: i64) -> Result<(), String> {
    state.db.delete_playlist(id)
}

#[tauri::command]
fn playlist_reorder(state: State<AppState>, ids: Vec<i64>) -> Result<(), String> {
    state.db.reorder_playlists(&ids)
}

#[tauri::command]
fn playlist_get_tracks(
    state: State<AppState>,
    playlist_id: i64,
    search: Option<String>,
) -> Result<Vec<TrackRow>, String> {
    state.db.get_playlist_tracks(playlist_id, search.as_deref())
}

#[tauri::command]
fn playlist_add_track(
    state: State<AppState>,
    playlist_id: i64,
    track_id: i64,
) -> Result<(), String> {
    state.db.add_track_to_playlist(playlist_id, track_id)
}

#[tauri::command]
fn playlist_remove_track(
    state: State<AppState>,
    playlist_id: i64,
    track_id: i64,
) -> Result<(), String> {
    state.db.remove_track_from_playlist(playlist_id, track_id)
}

#[tauri::command]
fn playlist_reorder_tracks(
    state: State<AppState>,
    playlist_id: i64,
    track_ids: Vec<i64>,
) -> Result<(), String> {
    state.db.reorder_playlist_tracks(playlist_id, &track_ids)
}

fn is_safe_thumb_key(key: &str) -> bool {
    !key.is_empty()
        && !key.contains("..")
        && !key.contains('/')
        && !key.contains('\\')
        && key.ends_with(".jpg")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("flaxxthumb", |ctx, req| {
            let thumbs_dir = ctx
                .app_handle()
                .path()
                .app_cache_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("flaxx"))
                .join("thumbs");
            let raw_path = req.uri().path().trim_start_matches('/');
            if is_safe_thumb_key(raw_path) {
                let full = thumbs_dir.join(raw_path);
                if let Ok(bytes) = std::fs::read(&full) {
                    return Response::builder()
                        .status(200)
                        .header("Content-Type", "image/jpeg")
                        .header("Cache-Control", "public, max-age=31536000, immutable")
                        .body(bytes)
                        .unwrap();
                }
            }
            Response::builder().status(404).body(Vec::new()).unwrap()
        })
        .setup(|app| {
            let main_win = app
                .get_webview_window("main")
                .ok_or("No se encontró la ventana principal")?;

            let hwnd = match main_win
                .window_handle()
                .map_err(|e| format!("Error al obtener window_handle: {}", e))?
                .as_raw()
            {
                RawWindowHandle::Win32(h) => h.hwnd.get(),
                _ => return Err("Plataforma no soportada".into()),
            };

            apply_windows_square_dark_frame(hwnd);

            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("No se pudo resolver app_data_dir: {}", e))?;
            let cache_dir = app
                .path()
                .app_cache_dir()
                .map_err(|e| format!("No se pudo resolver app_cache_dir: {}", e))?;
            let thumbs_dir = cache_dir.join("thumbs");
            let _ = std::fs::create_dir_all(&thumbs_dir);

            let db = Arc::new(Database::open(&data_dir.join("flaxx.db"))?);
            if db.list_folders()?.is_empty() {
                if let Ok(profile) = std::env::var("USERPROFILE") {
                    let music_dir = PathBuf::from(profile).join("Music");
                    if music_dir.is_dir() {
                        let _ = db.add_folder(&music_dir.to_string_lossy(), true);
                    }
                }
            }

            let scanner = Scanner::new();
            let video_host = Arc::new(VideoHost::new(hwnd, app.handle().clone())?);
            let player = PlayerController::init(app.handle().clone(), video_host, Arc::clone(&db))?;

            // Initial non-blocking background scan
            scanner.trigger_scan(
                Arc::clone(&db),
                thumbs_dir.clone(),
                Some(app.handle().clone()),
            );

            app.manage(AppState {
                player,
                db,
                scanner,
                thumbs_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            player_get_state,
            player_load_files,
            player_load_queue,
            player_shuffle_queue,
            player_load_file,
            player_play_index,
            player_toggle_pause,
            player_set_pause,
            player_stop,
            player_seek,
            player_seek_relative,
            player_set_volume,
            player_toggle_mute,
            player_set_loop_mode,
            player_toggle_shuffle,
            player_next,
            player_prev,
            player_set_video_rect,
            library_list_folders,
            library_add_folder,
            library_set_default_folder,
            library_remove_folder,
            library_scan,
            library_is_scanning,
            library_query_tracks,
            library_toggle_favorite,
            playlist_list,
            playlist_create,
            playlist_rename,
            playlist_delete,
            playlist_reorder,
            playlist_get_tracks,
            playlist_add_track,
            playlist_remove_track,
            playlist_reorder_tracks,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
