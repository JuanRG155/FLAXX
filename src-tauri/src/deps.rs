//! Gestión de dependencias externas (yt-dlp, ffmpeg y runtime de JavaScript).
//!
//! Valida si las herramientas necesarias están disponibles en el equipo y, si
//! no lo están, las descarga desde sus repositorios oficiales a la carpeta
//! local `%APPDATA%\com.flaxx.player\bin`, que ya forma parte de las rutas de
//! resolución de `downloader::resolve_tool`.
//!
//! Cada descarga se ejecuta en su propio hilo y reporta progreso mediante el
//! evento `deps:progress`.

use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tauri::{AppHandle, Emitter};

const YTDLP_URL: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
const FFMPEG_URL: &str =
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";
const DENO_URL: &str =
    "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip";

/// Progreso de la instalación de una dependencia.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DepProgress {
    /// Identificador: `yt-dlp`, `ffmpeg` o `js-runtime`.
    pub name: String,
    /// Fase: `downloading`, `extracting`, `done` o `error`.
    pub phase: String,
    pub downloaded: u64,
    pub total: u64,
    pub error: Option<String>,
}

/// Carpeta local donde se guardan las herramientas descargadas.
pub fn bin_dir() -> Result<PathBuf, String> {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .map_err(|_| "No se pudo resolver la carpeta %APPDATA%".to_string())?;
    let dir = base.join("com.flaxx.player").join("bin");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn emit_progress(
    app: &AppHandle,
    name: &str,
    phase: &str,
    downloaded: u64,
    total: u64,
    error: Option<String>,
) {
    let _ = app.emit(
        "deps:progress",
        DepProgress {
            name: name.to_string(),
            phase: phase.to_string(),
            downloaded,
            total,
            error,
        },
    );
}

/// Descarga `url` a `dest` reportando el progreso con el nombre `name`.
fn download(app: &AppHandle, name: &str, url: &str, dest: &Path) -> Result<(), String> {
    let resp = ureq::get(url)
        .call()
        .map_err(|e| format!("No se pudo conectar con el servidor: {}", e))?;

    let total: u64 = resp
        .header("Content-Length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    let mut reader = resp.into_reader();
    let tmp = dest.with_extension("part");
    let mut file = File::create(&tmp).map_err(|e| e.to_string())?;

    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now();
    emit_progress(app, name, "downloading", 0, total, None);
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Error al descargar: {}", e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        downloaded += n as u64;
        if last_emit.elapsed().as_millis() >= 200 {
            emit_progress(app, name, "downloading", downloaded, total, None);
            last_emit = Instant::now();
        }
    }
    file.flush().ok();
    drop(file);

    fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
    emit_progress(app, name, "downloading", downloaded, total, None);
    Ok(())
}

/// Extrae el archivo cuyo nombre coincide con `target_name` desde un ZIP.
fn extract_from_zip(zip_path: &Path, target_name: &str, dest: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let entry_name = entry.name().to_string();
        let is_target = Path::new(&entry_name)
            .file_name()
            .and_then(|s| s.to_str())
            .map(|n| n.eq_ignore_ascii_case(target_name))
            .unwrap_or(false);
        if is_target {
            let mut out = File::create(dest).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    Err(format!("No se encontró {} en el archivo descargado", target_name))
}

fn install_ytdlp(app: &AppHandle) -> Result<(), String> {
    let dir = bin_dir()?;
    let dest = dir.join("yt-dlp.exe");
    download(app, "yt-dlp", YTDLP_URL, &dest)?;
    emit_progress(app, "yt-dlp", "done", 0, 0, None);
    Ok(())
}

fn install_ffmpeg(app: &AppHandle) -> Result<(), String> {
    let dir = bin_dir()?;
    let zip_path = dir.join("ffmpeg-download.zip");
    download(app, "ffmpeg", FFMPEG_URL, &zip_path)?;
    emit_progress(app, "ffmpeg", "extracting", 0, 0, None);
    extract_from_zip(&zip_path, "ffmpeg.exe", &dir.join("ffmpeg.exe"))?;
    // ffprobe es opcional; su ausencia no impide el funcionamiento.
    let _ = extract_from_zip(&zip_path, "ffprobe.exe", &dir.join("ffprobe.exe"));
    let _ = fs::remove_file(&zip_path);
    emit_progress(app, "ffmpeg", "done", 0, 0, None);
    Ok(())
}

fn install_js_runtime(app: &AppHandle) -> Result<(), String> {
    let dir = bin_dir()?;
    let zip_path = dir.join("deno-download.zip");
    download(app, "js-runtime", DENO_URL, &zip_path)?;
    emit_progress(app, "js-runtime", "extracting", 0, 0, None);
    extract_from_zip(&zip_path, "deno.exe", &dir.join("deno.exe"))?;
    let _ = fs::remove_file(&zip_path);
    emit_progress(app, "js-runtime", "done", 0, 0, None);
    Ok(())
}

/// Descarga e instala las dependencias indicadas en un hilo aparte.
pub fn install(app: AppHandle, targets: Vec<String>) {
    std::thread::Builder::new()
        .name("flaxx-deps".into())
        .spawn(move || {
            for target in targets {
                let result = match target.as_str() {
                    "yt-dlp" => install_ytdlp(&app),
                    "ffmpeg" => install_ffmpeg(&app),
                    "js-runtime" => install_js_runtime(&app),
                    other => Err(format!("Dependencia desconocida: {}", other)),
                };
                if let Err(e) = result {
                    emit_progress(&app, &target, "error", 0, 0, Some(e));
                }
            }
        })
        .ok();
}
