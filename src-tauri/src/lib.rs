mod db;
mod deps;
mod downloader;
mod media_keys;
mod mpv_sys;
mod player;
mod scanner;
mod smtc;
mod video_host;

use db::{Database, FolderRow, PlaylistRow, TrackRow};
use downloader::{DownloadManager, Job, JobSpec, MediaInfo, ToolStatus};
use media_keys::GlobalMediaKeyHook;
use player::{LoopMode, PlaybackState, PlayerController, QueueItem};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use scanner::Scanner;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{http::Response, Manager, State};
use video_host::{apply_windows_square_dark_frame, VideoHost};

struct AppState {
    player: Arc<PlayerController>,
    db: Arc<Database>,
    scanner: Arc<Scanner>,
    downloader: Arc<DownloadManager>,
    thumbs_dir: PathBuf,
    _media_hook: Option<GlobalMediaKeyHook>,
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
    if start_index.unwrap_or(0) == 0 {
        state.player.open_external_files(items)
    } else {
        state.player.set_queue_and_play(items, start_index.unwrap_or(0))
    }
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
fn player_media_key(state: State<AppState>, action: String) -> Result<(), String> {
    state.player.handle_media_key(&action, false)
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
fn library_set_favorites(
    state: State<AppState>,
    track_ids: Vec<i64>,
    favorite: bool,
) -> Result<(), String> {
    state.db.set_favorites(&track_ids, favorite)
}

#[tauri::command]
fn library_delete_tracks(state: State<AppState>, track_ids: Vec<i64>) -> Result<(), String> {
    // Obtener las rutas reales y las miniaturas antes de borrar los registros,
    // para eliminar también los archivos del dispositivo.
    let refs = state.db.track_file_refs(&track_ids)?;
    for (path, thumb_key) in &refs {
        // Elimina el archivo multimedia del disco.
        let _ = std::fs::remove_file(path);
        // Elimina la miniatura asociada en la caché.
        if let Some(key) = thumb_key {
            if !key.is_empty() {
                let _ = std::fs::remove_file(state.thumbs_dir.join(key));
            }
        }
    }
    state.db.delete_tracks(&track_ids)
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
fn playlist_add_tracks(
    state: State<AppState>,
    playlist_id: i64,
    track_ids: Vec<i64>,
) -> Result<(), String> {
    state.db.add_tracks_to_playlist(playlist_id, &track_ids)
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

#[tauri::command]
fn download_check_tools(state: State<AppState>) -> ToolStatus {
    state.downloader.check_tools()
}

#[tauri::command]
fn deps_install(app: tauri::AppHandle, targets: Vec<String>) {
    deps::install(app, targets);
}

#[tauri::command]
fn download_probe(state: State<AppState>, url: String) -> Result<MediaInfo, String> {
    state.downloader.probe(&url)
}

#[tauri::command]
fn download_start(
    app: tauri::AppHandle,
    state: State<AppState>,
    items: Vec<JobSpec>,
) -> Result<(), String> {
    state.downloader.start(app, items);
    Ok(())
}

#[tauri::command]
fn download_pause(app: tauri::AppHandle, state: State<AppState>, id: String) {
    state.downloader.pause(&app, &id);
}

#[tauri::command]
fn download_resume(app: tauri::AppHandle, state: State<AppState>, id: String) {
    state.downloader.resume(&app, &id);
}

#[tauri::command]
fn download_cancel(app: tauri::AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    state.downloader.cancel(&app, &id)
}

#[tauri::command]
fn download_list(state: State<AppState>) -> Vec<Job> {
    state.downloader.snapshot()
}

#[tauri::command]
fn download_remove(state: State<AppState>, id: String) {
    state.downloader.remove(&id);
}

#[tauri::command]
fn download_clear_finished(state: State<AppState>) {
    state.downloader.clear_finished();
}

#[tauri::command]
fn app_get_setting(state: State<AppState>, key: String) -> Result<Option<String>, String> {
    state.db.get_setting(&key)
}

#[tauri::command]
fn app_set_setting(state: State<AppState>, key: String, value: String) -> Result<(), String> {
    state.db.set_setting(&key, &value)
}

#[tauri::command]
fn app_open_url(url: String) -> Result<(), String> {
    // Solo se permiten enlaces web: evita abrir rutas locales o esquemas arbitrarios.
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Enlace no permitido".to_string());
    }
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1, // SW_SHOWNORMAL
        )
    };
    if (res as isize) <= 32 {
        return Err("No se pudo abrir el enlace".to_string());
    }
    Ok(())
}

fn is_safe_thumb_key(key: &str) -> bool {
    !key.is_empty()
        && !key.contains("..")
        && !key.contains('/')
        && !key.contains('\\')
        && key.ends_with(".jpg")
}

fn collect_cli_media_items<I>(args: I) -> Vec<QueueItem>
where
    I: IntoIterator<Item = OsString>,
{
    args.into_iter()
        .filter_map(|os| {
            let s = os.to_string_lossy().into_owned();
            if s.starts_with('-') || s.starts_with('/') {
                return None;
            }
            let p = Path::new(&s);
            if p.is_file() {
                Some(QueueItem::from_path(&s))
            } else {
                None
            }
        })
        .collect()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            let os_args: Vec<OsString> = args.into_iter().skip(1).map(OsString::from).collect();
            let items = collect_cli_media_items(os_args);
            if !items.is_empty() {
                if let Some(state) = app.try_state::<AppState>() {
                    let _ = state.player.open_external_files(items);
                }
            }
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
        }))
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

            let player_for_smtc = Arc::clone(&player);
            if let Ok(smtc) = smtc::SmtcController::new(
                hwnd,
                Arc::new(move |action| {
                    let _ = player_for_smtc.handle_media_key(action, true);
                }),
            ) {
                player.attach_smtc(Arc::new(smtc));
            }

            let player_for_hook = Arc::clone(&player);
            let media_hook = GlobalMediaKeyHook::install(
                hwnd,
                player.media_hook_active(),
                Arc::new(move |action| {
                    let _ = player_for_hook.handle_media_key(action, false);
                }),
            )
            .ok();

            let cli_items = collect_cli_media_items(std::env::args_os().skip(1));
            if !cli_items.is_empty() {
                let _ = player.open_external_files(cli_items);
            }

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
                downloader: Arc::new(DownloadManager::new(3)),
                thumbs_dir,
                _media_hook: media_hook,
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
            player_media_key,
            player_set_video_rect,
            library_list_folders,
            library_add_folder,
            library_set_default_folder,
            library_remove_folder,
            library_scan,
            library_is_scanning,
            library_query_tracks,
            library_toggle_favorite,
            library_set_favorites,
            library_delete_tracks,
            playlist_list,
            playlist_create,
            playlist_rename,
            playlist_delete,
            playlist_reorder,
            playlist_get_tracks,
            playlist_add_track,
            playlist_add_tracks,
            playlist_remove_track,
            playlist_reorder_tracks,
            download_check_tools,
            deps_install,
            download_probe,
            download_start,
            download_pause,
            download_resume,
            download_cancel,
            download_list,
            download_remove,
            download_clear_finished,
            app_get_setting,
            app_set_setting,
            app_open_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::collect_cli_media_items;
    use std::ffi::OsString;
    use std::path::PathBuf;

    #[test]
    fn test_collect_cli_media_items_filters_flags_and_accepts_real_files() {
        let scratch = PathBuf::from(
            "C:/Users/juanr/.gemini/antigravity/brain/20343a71-f1fc-4091-bc57-8c799dad0ad8/scratch",
        );
        if !scratch.join("test.mp4").exists() {
            return;
        }
        let args = vec![
            OsString::from("--some-flag"),
            OsString::from("/dde"),
            scratch.join("test.mp4").into_os_string(),
            OsString::from("C:\\nonexistent_file_12345.mp3"),
        ];
        let items = collect_cli_media_items(args);
        assert_eq!(items.len(), 1);
        assert!(items[0].is_video);
        assert_eq!(items[0].title, "test");
    }
}
