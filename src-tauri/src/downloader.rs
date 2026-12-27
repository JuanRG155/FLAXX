//! Sistema de descarga de contenido multimedia de YouTube.
//!
//! Se apoya en `yt-dlp` (extracción y descarga) y `ffmpeg` (conversión a MP3 y
//! mezcla de pistas). Ambos binarios se resuelven por prioridad:
//! 1. Junto al ejecutable de FLAXX (o en `bin/`).
//! 2. En `%APPDATA%\com.flaxx.player\bin` o `%USERPROFILE%\.flaxx\bin`.
//! 3. En el `PATH` del sistema.
//!
//! Cada trabajo se ejecuta en su propio hilo con un proceso independiente, de
//! modo que la interfaz nunca se bloquea y se pueden gestionar varias descargas
//! simultáneas (con un límite de concurrencia configurable).

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Resolución de herramientas externas
// ---------------------------------------------------------------------------

/// Localiza un ejecutable por nombre probando ubicaciones locales y el PATH.
pub fn resolve_tool(name: &str) -> Option<PathBuf> {
    let exe = format!("{}.exe", name);
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            candidates.push(dir.join(&exe));
            candidates.push(dir.join(name));
            candidates.push(dir.join("bin").join(&exe));
            candidates.push(dir.join("bin").join(name));
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        let b = PathBuf::from(&appdata).join("com.flaxx.player").join("bin");
        candidates.push(b.join(&exe));
        candidates.push(b.join(name));
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        let b = PathBuf::from(&home).join(".flaxx").join("bin");
        candidates.push(b.join(&exe));
        candidates.push(b.join(name));
    }
    candidates.push(PathBuf::from(&exe));
    candidates.push(PathBuf::from(name));
    if let Ok(path) = std::env::var("PATH") {
        for p in std::env::split_paths(&path) {
            candidates.push(p.join(&exe));
            candidates.push(p.join(name));
        }
    }

    candidates.into_iter().find(|c| c.is_file())
}

fn tool_version(exe: &PathBuf, arg: &str) -> Option<String> {
    let mut cmd = Command::new(exe);
    cmd.arg(arg)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null());
    no_window(&mut cmd);
    let out = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
}

fn ffmpeg_location() -> Option<String> {
    resolve_tool("ffmpeg")
        .and_then(|p| p.parent().map(|d| d.to_string_lossy().to_string()))
}

/// Argumentos que indican a `yt-dlp` qué runtime de JavaScript usar para
/// resolver los desafíos de YouTube (obligatorio desde finales de 2025; sin él
/// las descargas fallan con `HTTP Error 403: Forbidden`). Se prueban Node, Deno
/// y Bun por orden. Si no hay ninguno disponible se devuelve una lista vacía.
fn js_runtime_args() -> Vec<String> {
    for name in ["node", "deno", "bun"] {
        if let Some(path) = resolve_tool(name) {
            return vec![
                "--js-runtimes".into(),
                format!("{}:{}", name, path.to_string_lossy()),
            ];
        }
    }
    Vec::new()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub yt_dlp_path: Option<String>,
    pub yt_dlp_version: Option<String>,
    pub ffmpeg_path: Option<String>,
    pub js_runtime: Option<String>,
}

// ---------------------------------------------------------------------------
// Modelos serializables
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaEntry {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel: String,
    pub duration: f64,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaFormat {
    pub format_id: String,
    pub ext: String,
    pub resolution: String,
    pub vcodec: String,
    pub acodec: String,
    pub filesize: i64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub kind: String,
    pub title: String,
    pub channel: String,
    pub duration: f64,
    pub thumbnail: Option<String>,
    pub entries: Vec<MediaEntry>,
    pub formats: Vec<MediaFormat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel: String,
    pub thumbnail: Option<String>,
    pub duration: f64,
    pub mode: String,
    pub quality_label: String,
    pub status: String,
    pub progress: f64,
    pub speed: String,
    pub eta: String,
    pub total_bytes: i64,
    pub downloaded_bytes: i64,
    pub file_path: Option<String>,
    pub error: Option<String>,
    pub out_dir: String,
    pub playlist: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSpec {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub duration: f64,
    pub mode: String,
    #[serde(default)]
    pub audio_quality: Option<String>,
    #[serde(default)]
    pub video_format: Option<String>,
    #[serde(default)]
    pub max_height: Option<i64>,
    #[serde(default)]
    pub format_id: Option<String>,
    pub out_dir: String,
    #[serde(default)]
    pub playlist: Option<String>,
}

struct Runtime {
    args: Vec<String>,
    pid: Option<u32>,
    paused: bool,
    cancelled: bool,
    destinations: Vec<String>,
}

struct Inner {
    jobs: Vec<Job>,
    runtime: HashMap<String, Runtime>,
    running: HashSet<String>,
    seq: u64,
}

pub struct DownloadManager {
    inner: Mutex<Inner>,
    max_concurrent: usize,
}

impl DownloadManager {
    pub fn new(max_concurrent: usize) -> Self {
        Self {
            inner: Mutex::new(Inner {
                jobs: Vec::new(),
                runtime: HashMap::new(),
                running: HashSet::new(),
                seq: 0,
            }),
            max_concurrent: max_concurrent.max(1),
        }
    }

    pub fn check_tools(&self) -> ToolStatus {
        let yt = resolve_tool("yt-dlp");
        let ff = resolve_tool("ffmpeg");
        ToolStatus {
            yt_dlp_version: yt.as_ref().and_then(|p| tool_version(p, "--version")),
            yt_dlp_path: yt.map(|p| p.to_string_lossy().to_string()),
            ffmpeg_path: ff.map(|p| p.to_string_lossy().to_string()),
            js_runtime: ["node", "deno", "bun"]
                .into_iter()
                .find(|n| resolve_tool(n).is_some())
                .map(|n| n.to_string()),
        }
    }

    pub fn snapshot(&self) -> Vec<Job> {
        let inner = self.inner.lock().unwrap();
        inner.jobs.clone()
    }

    fn get_job(&self, id: &str) -> Option<Job> {
        let inner = self.inner.lock().unwrap();
        inner.jobs.iter().find(|j| j.id == id).cloned()
    }

    fn emit_job(&self, app: &AppHandle, id: &str) {
        if let Some(job) = self.get_job(id) {
            let _ = app.emit("download:update", job);
        }
    }

    // -----------------------------------------------------------------------
    // Análisis de enlaces
    // -----------------------------------------------------------------------

    pub fn probe(&self, url: &str) -> Result<MediaInfo, String> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return Err("Ingresa un enlace de YouTube válido".into());
        }
        if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
            return Err("El enlace debe comenzar con http:// o https://".into());
        }
        let ytdlp = resolve_tool("yt-dlp")
            .ok_or("yt-dlp no está disponible. Instálalo para habilitar las descargas.")?;

        let mut info = self.run_json(&ytdlp, trimmed, true)?;
        // Un video individual puede requerir una segunda pasada para exponer los
        // formatos disponibles cuando la primera fue "plana".
        let is_playlist = info.get("entries").and_then(|e| e.as_array()).is_some()
            || info.get("_type").and_then(|t| t.as_str()) == Some("playlist");
        if !is_playlist
            && info
                .get("formats")
                .and_then(|f| f.as_array())
                .map(|a| a.is_empty())
                .unwrap_or(true)
        {
            if let Ok(full) = self.run_json(&ytdlp, trimmed, false) {
                info = full;
            }
        }
        Ok(build_media_info(&info, trimmed))
    }

    fn run_json(
        &self,
        ytdlp: &PathBuf,
        url: &str,
        flat: bool,
    ) -> Result<serde_json::Value, String> {
        let mut args: Vec<String> = vec![
            "-J".into(),
            "--no-warnings".into(),
            "--ignore-config".into(),
            "--ignore-errors".into(),
        ];
        args.extend(js_runtime_args());
        if flat {
            args.push("--flat-playlist".into());
        }
        args.push("--".into());
        args.push(url.to_string());

        let mut cmd = Command::new(ytdlp);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null());
        no_window(&mut cmd);
        let out = cmd
            .output()
            .map_err(|e| format!("No se pudo ejecutar yt-dlp: {}", e))?;

        if out.stdout.is_empty() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("No se pudo analizar el enlace: {}", first_error(&err)));
        }
        serde_json::from_slice(&out.stdout).map_err(|e| format!("Respuesta inválida: {}", e))
    }

    // -----------------------------------------------------------------------
    // Gestión de la cola
    // -----------------------------------------------------------------------

    pub fn start(self: &Arc<Self>, app: AppHandle, specs: Vec<JobSpec>) {
        if specs.is_empty() {
            return;
        }
        {
            let mut inner = self.inner.lock().unwrap();
            for spec in specs {
                inner.seq += 1;
                let id = format!("dl-{}-{}", now_millis(), inner.seq);
                let (args, label) = build_args(&spec);
                let _ = std::fs::create_dir_all(&spec.out_dir);
                let job = Job {
                    id: id.clone(),
                    url: spec.url.clone(),
                    title: spec.title.clone(),
                    channel: spec.channel.clone(),
                    thumbnail: spec.thumbnail.clone(),
                    duration: spec.duration,
                    mode: spec.mode.clone(),
                    quality_label: label,
                    status: "queued".into(),
                    progress: 0.0,
                    speed: String::new(),
                    eta: String::new(),
                    total_bytes: 0,
                    downloaded_bytes: 0,
                    file_path: None,
                    error: None,
                    out_dir: spec.out_dir.clone(),
                    playlist: spec.playlist.clone(),
                };
                inner.runtime.insert(
                    id.clone(),
                    Runtime {
                        args,
                        pid: None,
                        paused: false,
                        cancelled: false,
                        destinations: Vec::new(),
                    },
                );
                inner.jobs.push(job);
            }
        }
        self.pump(&app);
    }

    fn pump(self: &Arc<Self>, app: &AppHandle) {
        let to_start: Vec<(Job, Vec<String>)> = {
            let mut inner = self.inner.lock().unwrap();
            let mut started = Vec::new();
            while inner.running.len() < self.max_concurrent {
                let idx = match inner.jobs.iter().position(|j| j.status == "queued") {
                    Some(i) => i,
                    None => break,
                };
                let id = inner.jobs[idx].id.clone();
                let args = match inner.runtime.get(&id) {
                    Some(r) => r.args.clone(),
                    None => {
                        inner.jobs[idx].status = "error".into();
                        inner.jobs[idx].error = Some("Trabajo sin argumentos".into());
                        continue;
                    }
                };
                inner.running.insert(id.clone());
                inner.jobs[idx].status = "downloading".into();
                inner.jobs[idx].error = None;
                started.push((inner.jobs[idx].clone(), args));
            }
            started
        };

        for (job, args) in to_start {
            let _ = app.emit("download:update", job.clone());
            let mgr = Arc::clone(self);
            let app2 = app.clone();
            std::thread::spawn(move || mgr.run_job(app2, job, args));
        }
    }

    fn run_job(self: Arc<Self>, app: AppHandle, job: Job, base_args: Vec<String>) {
        let id = job.id.clone();
        let ytdlp = match resolve_tool("yt-dlp") {
            Some(p) => p,
            None => {
                self.finish(&app, &id, "error", None, Some("yt-dlp no está disponible".into()));
                return;
            }
        };

        // YouTube devuelve "403 Forbidden" de forma esporádica al descargar
        // contenidos (limitación temporal / anti-bot). Cada reintento vuelve a
        // extraer URLs frescas y, a partir del segundo, fuerza un cliente
        // alternativo. Como yt-dlp agota sus propios reintentos internos sin
        // éxito, aquí se relanza el proceso completo.
        const MAX_ATTEMPTS: u32 = 3;
        for attempt in 0..MAX_ATTEMPTS {
            let mut args = base_args.clone();
            if attempt == 1 {
                self.retry_note(&app, &id, "Reintentando…");
                if !self.wait_cancelable(&id, 3000) {
                    return;
                }
            } else if attempt >= 2 {
                self.retry_note(&app, &id, "Reintentando con cliente alternativo…");
                // Debe insertarse antes del separador "--": todo lo que va
                // después se interpreta como URL posicional.
                insert_before_separator(
                    &mut args,
                    &[
                        "--extractor-args".into(),
                        "youtube:player_client=web_safari,default".into(),
                    ],
                );
                if !self.wait_cancelable(&id, 5000) {
                    return;
                }
            }

            match self.run_attempt(&app, &id, &ytdlp, args) {
                AttemptResult::Success(path) => {
                    self.finish(&app, &id, "completed", path, None);
                    return;
                }
                AttemptResult::Stopped => return,
                AttemptResult::Failed(msg) => {
                    if attempt + 1 >= MAX_ATTEMPTS || !is_retryable(&msg) {
                        self.finish(&app, &id, "error", None, Some(msg));
                        return;
                    }
                }
            }
        }
    }

    /// Ejecuta una única pasada de yt-dlp y devuelve su resultado.
    fn run_attempt(
        self: &Arc<Self>,
        app: &AppHandle,
        id: &str,
        ytdlp: &PathBuf,
        args: Vec<String>,
    ) -> AttemptResult {
        let mut cmd = Command::new(ytdlp);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null());
        no_window(&mut cmd);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => return AttemptResult::Failed(format!("No se pudo iniciar yt-dlp: {}", e)),
        };

        let pid = child.id();
        {
            let mut inner = self.inner.lock().unwrap();
            if let Some(rt) = inner.runtime.get_mut(id) {
                rt.pid = Some(pid);
            }
        }

        let stdout = match child.stdout.take() {
            Some(s) => s,
            None => return AttemptResult::Failed("Salida de yt-dlp no disponible".into()),
        };
        let stderr = child.stderr.take();

        // Hilo lector de errores.
        let err_buf = Arc::new(Mutex::new(Vec::<String>::new()));
        let err_handle = stderr.map(|se| {
            let buf = Arc::clone(&err_buf);
            std::thread::spawn(move || {
                let reader = BufReader::new(se);
                for line in reader.lines().map_while(Result::ok) {
                    let t = line.trim().to_string();
                    if !t.is_empty() {
                        buf.lock().unwrap().push(t);
                    }
                }
            })
        });

        let reader = BufReader::new(stdout);
        let mut last_emit = Instant::now();
        let mut final_path: Option<String> = None;

        for line in reader.lines().map_while(Result::ok) {
            let line = line.trim().to_string();
            if line.is_empty() {
                continue;
            }
            if let Some(path) = self.consume_line(id, &line) {
                final_path = Some(path);
            }
            if last_emit.elapsed().as_millis() >= 180 {
                last_emit = Instant::now();
                self.emit_job(app, id);
            }
        }

        let exit_ok = child.wait().map(|s| s.success()).unwrap_or(false);
        if let Some(h) = err_handle {
            let _ = h.join();
        }

        let (cancelled, paused) = {
            let inner = self.inner.lock().unwrap();
            match inner.runtime.get(id) {
                Some(rt) => (rt.cancelled, rt.paused),
                None => (false, false),
            }
        };

        if cancelled {
            self.cleanup(id);
            self.finish(app, id, "cancelled", None, None);
            AttemptResult::Stopped
        } else if paused {
            self.finish(app, id, "paused", None, None);
            AttemptResult::Stopped
        } else if exit_ok {
            AttemptResult::Success(final_path)
        } else {
            let errs = err_buf.lock().unwrap();
            let msg = errs
                .iter()
                .rev()
                .find(|l| l.contains("ERROR") || l.contains("error"))
                .cloned()
                .or_else(|| errs.last().cloned())
                .unwrap_or_else(|| "La descarga falló".into());
            drop(errs);
            AttemptResult::Failed(first_error(&msg))
        }
    }

    /// Marca visualmente el trabajo como "reintentando" antes de un nuevo intento.
    fn retry_note(self: &Arc<Self>, app: &AppHandle, id: &str, note: &str) {
        {
            let mut inner = self.inner.lock().unwrap();
            if let Some(j) = inner.jobs.iter_mut().find(|j| j.id == id) {
                j.status = "downloading".into();
                j.error = None;
                j.progress = 0.0;
                j.downloaded_bytes = 0;
                j.speed = note.to_string();
                j.eta.clear();
            }
            if let Some(rt) = inner.runtime.get_mut(id) {
                rt.pid = None;
            }
        }
        self.emit_job(app, id);
    }

    /// Espera `ms` milisegundos en tramos cortos, abandonando si el trabajo se
    /// cancela o pausa durante la espera. Devuelve `false` si debe detenerse.
    fn wait_cancelable(&self, id: &str, ms: u64) -> bool {
        let step = 100u64;
        let mut left = ms;
        while left > 0 {
            std::thread::sleep(std::time::Duration::from_millis(step.min(left)));
            left = left.saturating_sub(step);
            let inner = self.inner.lock().unwrap();
            match inner.runtime.get(id) {
                Some(rt) => {
                    if rt.cancelled || rt.paused {
                        return false;
                    }
                }
                None => return false,
            }
        }
        true
    }


    /// Procesa una línea de stdout de yt-dlp. Devuelve la ruta final cuando
    /// yt-dlp la imprime (opción `--print after_move:filepath`).
    fn consume_line(&self, id: &str, line: &str) -> Option<String> {
        if let Some(rest) = line.strip_prefix("[download] Destination: ") {
            let path = rest.trim().to_string();
            let mut inner = self.inner.lock().unwrap();
            if let Some(rt) = inner.runtime.get_mut(id) {
                rt.destinations.push(path);
            }
            return None;
        }

        if let Some(u) = parse_progress_line(line) {
            let mut inner = self.inner.lock().unwrap();
            if let Some(j) = inner.jobs.iter_mut().find(|j| j.id == id) {
                if let Some(p) = u.percent {
                    j.progress = p.clamp(0.0, 100.0);
                }
                if let Some(s) = u.speed {
                    j.speed = s;
                }
                if let Some(e) = u.eta {
                    j.eta = e;
                }
                if let Some(t) = u.total {
                    j.total_bytes = t;
                }
                if let Some(d) = u.downloaded {
                    j.downloaded_bytes = d;
                }
            }
            return None;
        }

        // Postprocesado (mezcla / conversión a MP3).
        if line.starts_with("[Merger]")
            || line.starts_with("[ExtractAudio]")
            || line.starts_with("[ffmpeg]")
            || line.starts_with("[FixupM3u8]")
            || line.starts_with("[Metadata]")
        {
            let mut inner = self.inner.lock().unwrap();
            if let Some(j) = inner.jobs.iter_mut().find(|j| j.id == id) {
                if j.status == "downloading" {
                    j.status = "processing".into();
                    j.speed.clear();
                    j.eta.clear();
                }
            }
            return None;
        }

        // Ruta final impresa por --print after_move:filepath (línea sin corchetes).
        if !line.starts_with('[') && looks_like_path(line) {
            return Some(line.to_string());
        }
        None
    }

    fn cleanup(&self, id: &str) {
        let dests = {
            let inner = self.inner.lock().unwrap();
            inner
                .runtime
                .get(id)
                .map(|r| r.destinations.clone())
                .unwrap_or_default()
        };
        for d in dests {
            let path = PathBuf::from(&d);
            let dir = match path.parent() {
                Some(p) => p.to_path_buf(),
                None => continue,
            };
            let name = match path.file_name() {
                Some(n) => n.to_string_lossy().to_string(),
                None => continue,
            };
            for suffix in [".part", ".ytdl", ".temp"] {
                let _ = std::fs::remove_file(dir.join(format!("{}{}", name, suffix)));
            }
            if let Ok(entries) = std::fs::read_dir(&dir) {
                let prefix = format!("{}.part", name);
                for e in entries.flatten() {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.starts_with(&prefix) {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
        }
    }

    fn finish(
        self: &Arc<Self>,
        app: &AppHandle,
        id: &str,
        status: &str,
        file_path: Option<String>,
        error: Option<String>,
    ) {
        {
            let mut inner = self.inner.lock().unwrap();
            inner.running.remove(id);
            if let Some(j) = inner.jobs.iter_mut().find(|j| j.id == id) {
                j.status = status.to_string();
                if let Some(fp) = file_path {
                    j.file_path = Some(fp);
                }
                if let Some(e) = error {
                    j.error = Some(e);
                }
                if status == "completed" {
                    j.progress = 100.0;
                    j.speed.clear();
                    j.eta.clear();
                }
                if status == "error" || status == "cancelled" {
                    j.speed.clear();
                    j.eta.clear();
                }
            }
        }
        self.emit_job(app, id);
        match status {
            "completed" => {
                if let Some(job) = self.get_job(id) {
                    let _ = app.emit("download:complete", job);
                }
            }
            "error" => {
                if let Some(job) = self.get_job(id) {
                    let _ = app.emit("download:error", job);
                }
            }
            _ => {}
        }
        self.pump(app);
    }

    // -----------------------------------------------------------------------
    // Control desde la interfaz
    // -----------------------------------------------------------------------

    pub fn pause(&self, app: &AppHandle, id: &str) {
        let pid = {
            let mut inner = self.inner.lock().unwrap();
            match inner.runtime.get_mut(id) {
                Some(rt) => {
                    rt.paused = true;
                    rt.pid
                }
                None => None,
            }
        };
        if let Some(pid) = pid {
            kill_tree(pid);
        }
        {
            let mut inner = self.inner.lock().unwrap();
            if let Some(j) = inner.jobs.iter_mut().find(|j| j.id == id) {
                if j.status == "queued" || j.status == "downloading" || j.status == "processing" {
                    j.status = "paused".into();
                    j.speed.clear();
                    j.eta.clear();
                }
            }
        }
        self.emit_job(app, id);
    }

    pub fn resume(self: &Arc<Self>, app: &AppHandle, id: &str) {
        {
            let mut inner = self.inner.lock().unwrap();
            if let Some(rt) = inner.runtime.get_mut(id) {
                rt.paused = false;
                rt.cancelled = false;
                rt.pid = None;
            }
            if let Some(j) = inner.jobs.iter_mut().find(|j| j.id == id) {
                j.status = "queued".into();
                j.error = None;
            }
        }
        self.emit_job(app, id);
        self.pump(app);
    }

    pub fn cancel(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let (pid, status) = {
            let mut inner = self.inner.lock().unwrap();
            let pid = match inner.runtime.get_mut(id) {
                Some(rt) => {
                    rt.cancelled = true;
                    rt.paused = false;
                    rt.pid
                }
                None => None,
            };
            let status = inner
                .jobs
                .iter()
                .find(|j| j.id == id)
                .map(|j| j.status.clone())
                .unwrap_or_default();
            (pid, status)
        };

        if status == "paused" {
            // No hay proceso vivo; solo hay que limpiar restos.
            self.cleanup(id);
        } else if let Some(pid) = pid {
            kill_tree(pid);
            // Pequeña espera para que yt-dlp cierre los archivos antes de limpiar.
            std::thread::sleep(std::time::Duration::from_millis(250));
            self.cleanup(id);
        }

        {
            let mut inner = self.inner.lock().unwrap();
            inner.running.remove(id);
            if let Some(j) = inner.jobs.iter_mut().find(|j| j.id == id) {
                j.status = "cancelled".into();
                j.speed.clear();
                j.eta.clear();
            }
        }
        self.emit_job(app, id);
        Ok(())
    }

    pub fn remove(&self, id: &str) {
        let mut inner = self.inner.lock().unwrap();
        if inner.running.contains(id) {
            return;
        }
        inner.jobs.retain(|j| j.id != id);
        inner.runtime.remove(id);
    }

    pub fn clear_finished(&self) {
        let mut inner = self.inner.lock().unwrap();
        let keep: Vec<Job> = inner
            .jobs
            .iter()
            .filter(|j| !matches!(j.status.as_str(), "completed" | "error" | "cancelled"))
            .cloned()
            .collect();
        inner.jobs = keep;
        let active: HashSet<String> = inner.jobs.iter().map(|j| j.id.clone()).collect();
        inner.runtime.retain(|k, _| active.contains(k));
    }
}

// ---------------------------------------------------------------------------
// Construcción de argumentos de yt-dlp
// ---------------------------------------------------------------------------

fn build_args(spec: &JobSpec) -> (Vec<String>, String) {
    let mut a: Vec<String> = vec![
        "--newline".into(),
        "--no-warnings".into(),
        "--ignore-config".into(),
        "--no-playlist".into(),
        "--retries".into(),
        "5".into(),
        "--fragment-retries".into(),
        "5".into(),
        "--progress".into(),
        "--print".into(),
        "after_move:filepath".into(),
        "--no-simulate".into(),
        "--output".into(),
        "%(title)s.%(ext)s".into(),
        "--paths".into(),
        spec.out_dir.clone(),
    ];

    if let Some(dir) = ffmpeg_location() {
        a.push("--ffmpeg-location".into());
        a.push(dir);
    }

    a.extend(js_runtime_args());

    let label;
    if spec.mode == "audio" {
        let high = spec.audio_quality.as_deref() == Some("high");
        a.push("-f".into());
        a.push("bestaudio/best".into());
        a.push("--extract-audio".into());
        a.push("--audio-format".into());
        a.push("mp3".into());
        a.push("--audio-quality".into());
        a.push(if high { "320K".into() } else { "128K".into() });
        a.push("--embed-metadata".into());
        a.push("--embed-thumbnail".into());
        label = if high { "MP3 320 kbps".into() } else { "MP3 128 kbps".into() };
    } else {
        let fmt = spec
            .video_format
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "mp4".into());
        let selector = if let Some(fid) = spec.format_id.as_deref().filter(|s| !s.is_empty()) {
            format!("{0}+bestaudio/{0}/best", fid)
        } else if let Some(h) = spec.max_height.filter(|h| *h > 0) {
            format!(
                "bestvideo[height<=?{h}]+bestaudio/best[height<=?{h}]/best",
                h = h
            )
        } else {
            "bestvideo+bestaudio/best".to_string()
        };
        a.push("-f".into());
        a.push(selector);
        a.push("--merge-output-format".into());
        a.push(fmt.clone());
        a.push("--embed-metadata".into());
        label = match spec.max_height.filter(|h| *h > 0) {
            Some(h) => format!("{}p {}", h, fmt.to_uppercase()),
            None => format!("Mejor calidad {}", fmt.to_uppercase()),
        };
    }

    a.push("--".into());
    a.push(spec.url.clone());
    (a, label)
}

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

fn first_error(text: &str) -> String {
    text.lines()
        .map(|l| l.trim().trim_start_matches("ERROR:").trim())
        .find(|l| !l.is_empty())
        .unwrap_or("Error desconocido")
        .to_string()
}

/// Resultado de una única pasada de descarga con yt-dlp.
enum AttemptResult {
    /// Terminó correctamente (puede no traer ruta si el archivo ya existía).
    Success(Option<String>),
    /// El trabajo se canceló o pausó; ya se actualizó su estado.
    Stopped,
    /// Falló con el mensaje indicado (posible reintento).
    Failed(String),
}

/// Inserta argumentos extra justo antes del separador `--` (si existe). Los
/// argumentos situados después de `--` se tratan como rutas/URLs posicionales,
/// por lo que las opciones deben ir siempre antes.
fn insert_before_separator(args: &mut Vec<String>, extra: &[String]) {
    let pos = args.iter().rposition(|a| a == "--").unwrap_or(args.len());
    for (i, e) in extra.iter().enumerate() {
        args.insert(pos + i, e.clone());
    }
}

/// Determina si un fallo merece un reintento automático (problemas transitorios
/// como el 403 de YouTube, timeouts o cortes de conexión).
fn is_retryable(msg: &str) -> bool {
    let m = msg.to_lowercase();
    m.contains("403")
        || m.contains("forbidden")
        || m.contains("timed out")
        || m.contains("timeout")
        || m.contains("connection")
        || m.contains("unable to download")
        || m.contains("read error")
        || m.contains("temporarily")
        || m.contains("temporary failure")
}

fn looks_like_path(line: &str) -> bool {
    (line.contains(":\\") || line.contains(":/") || line.starts_with("\\\\"))
        && line.len() > 3
}

fn kill_tree(pid: u32) {
    let mut cmd = Command::new("taskkill");
    cmd.args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .stdin(Stdio::null());
    no_window(&mut cmd);
    let _ = cmd.status();
}

fn pick_thumb(value: &serde_json::Value, id: &str) -> Option<String> {
    if let Some(arr) = value.get("thumbnails").and_then(|t| t.as_array()) {
        if let Some(last) = arr.last() {
            if let Some(u) = last.get("url").and_then(|x| x.as_str()) {
                if u.starts_with("http") {
                    return Some(u.to_string());
                }
            }
        }
    }
    if let Some(u) = value.get("thumbnail").and_then(|x| x.as_str()) {
        if u.starts_with("http") {
            return Some(u.to_string());
        }
    }
    if id.is_empty() {
        None
    } else {
        Some(format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", id))
    }
}

fn entry_from_value(value: &serde_json::Value, fallback_channel: &str) -> Option<MediaEntry> {
    let id = value
        .get("id")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    if id.is_empty() {
        return None;
    }
    let title = value
        .get("title")
        .and_then(|x| x.as_str())
        .filter(|t| !t.is_empty())
        .unwrap_or("Sin título")
        .to_string();
    let url = value
        .get("url")
        .and_then(|x| x.as_str())
        .filter(|u| u.starts_with("http"))
        .map(|u| u.to_string())
        .unwrap_or_else(|| format!("https://www.youtube.com/watch?v={}", id));
    let duration = value.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0);
    let channel = value
        .get("channel")
        .or_else(|| value.get("uploader"))
        .and_then(|x| x.as_str())
        .filter(|c| !c.is_empty())
        .unwrap_or(fallback_channel)
        .to_string();
    Some(MediaEntry {
        id: id.clone(),
        url,
        title,
        channel,
        duration,
        thumbnail: pick_thumb(value, &id),
    })
}

fn formats_from_value(value: &serde_json::Value) -> Vec<MediaFormat> {
    let mut out = Vec::new();
    if let Some(arr) = value.get("formats").and_then(|x| x.as_array()) {
        for f in arr {
            let vcodec = f
                .get("vcodec")
                .and_then(|x| x.as_str())
                .unwrap_or("none")
                .to_string();
            let acodec = f
                .get("acodec")
                .and_then(|x| x.as_str())
                .unwrap_or("none")
                .to_string();
            if vcodec == "none" && acodec == "none" {
                continue;
            }
            let ext = f.get("ext").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let height = f.get("height").and_then(|x| x.as_i64()).unwrap_or(0);
            let abr = f.get("abr").and_then(|x| x.as_f64()).unwrap_or(0.0);
            let resolution = if height > 0 {
                format!("{}p", height)
            } else if vcodec == "none" && abr > 0.0 {
                format!("{} kbps", abr.round() as i64)
            } else {
                String::new()
            };
            let note = f
                .get("format_note")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let format_id = f
                .get("format_id")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let filesize = f
                .get("filesize")
                .or_else(|| f.get("filesize_approx"))
                .and_then(|x| x.as_i64())
                .unwrap_or(0);
            out.push(MediaFormat {
                format_id,
                ext,
                resolution,
                vcodec,
                acodec,
                filesize,
                note,
            });
        }
    }
    out
}

fn build_media_info(value: &serde_json::Value, original_url: &str) -> MediaInfo {
    let kind_is_playlist = value.get("entries").and_then(|e| e.as_array()).is_some()
        || value.get("_type").and_then(|t| t.as_str()) == Some("playlist");

    let title = value
        .get("title")
        .and_then(|x| x.as_str())
        .filter(|t| !t.is_empty())
        .unwrap_or("Sin título")
        .to_string();
    let channel = value
        .get("channel")
        .or_else(|| value.get("uploader"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    if kind_is_playlist {
        let mut entries = Vec::new();
        if let Some(arr) = value.get("entries").and_then(|x| x.as_array()) {
            for e in arr {
                if e.is_null() {
                    continue;
                }
                if let Some(entry) = entry_from_value(e, &channel) {
                    entries.push(entry);
                }
            }
        }
        let id = value.get("id").and_then(|x| x.as_str()).unwrap_or("");
        MediaInfo {
            kind: "playlist".into(),
            title,
            channel,
            duration: 0.0,
            thumbnail: pick_thumb(value, id).or_else(|| {
                entries.first().and_then(|e| e.thumbnail.clone())
            }),
            entries,
            formats: Vec::new(),
        }
    } else {
        let id = value.get("id").and_then(|x| x.as_str()).unwrap_or("");
        let duration = value.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let entry = entry_from_value(value, &channel).unwrap_or_else(|| MediaEntry {
            id: id.to_string(),
            url: original_url.to_string(),
            title: title.clone(),
            channel: channel.clone(),
            duration,
            thumbnail: pick_thumb(value, id),
        });
        MediaInfo {
            kind: "video".into(),
            title,
            channel,
            duration,
            thumbnail: entry.thumbnail.clone(),
            entries: vec![entry],
            formats: formats_from_value(value),
        }
    }
}

struct ProgressUpdate {
    percent: Option<f64>,
    speed: Option<String>,
    eta: Option<String>,
    total: Option<i64>,
    downloaded: Option<i64>,
}

/// Analiza una línea de progreso de yt-dlp del estilo:
/// `[download]  45.2% of  10.50MiB at  1.23MiB/s ETA 00:05`
fn parse_progress_line(line: &str) -> Option<ProgressUpdate> {
    if !line.starts_with("[download]") {
        return None;
    }
    let pct_idx = line.find('%')?;
    let percent = line[..pct_idx].split_whitespace().last()?.parse::<f64>().ok()?;

    let mut update = ProgressUpdate {
        percent: Some(percent),
        speed: None,
        eta: None,
        total: None,
        downloaded: None,
    };

    if let Some(rest) = line.split(" at ").nth(1) {
        if let Some(token) = rest.split_whitespace().next() {
            if !token.is_empty() {
                update.speed = Some(token.to_string());
            }
        }
    }
    if let Some(idx) = line.find("ETA ") {
        if let Some(token) = line[idx + 4..].split_whitespace().next() {
            if !token.is_empty() {
                update.eta = Some(token.to_string());
            }
        }
    }
    if let Some(idx) = line.find(" of ") {
        let after = line[idx + 4..].trim_start_matches('~').trim();
        if let Some(token) = after.split_whitespace().next() {
            update.total = parse_size(token);
        }
    }
    if let Some(idx) = line.find(" of ") {
        let before = line["[download]".len()..idx].trim();
        if let Some(token) = before.split_whitespace().next() {
            update.downloaded = parse_size(token);
        }
    }
    Some(update)
}

/// Convierte cadenas como `10.50MiB` o `820.3KiB` a bytes.
fn parse_size(token: &str) -> Option<i64> {
    let token = token.trim();
    let idx = token.find(|c: char| c.is_alphabetic())?;
    let (num_part, unit_part) = token.split_at(idx);
    let num = num_part.trim().parse::<f64>().ok()?;
    let mult = match unit_part.trim().to_ascii_lowercase().as_str() {
        "b" => 1.0,
        "kib" => 1024.0,
        "mib" => 1024.0 * 1024.0,
        "gib" => 1024.0 * 1024.0 * 1024.0,
        "kb" => 1000.0,
        "mb" => 1_000_000.0,
        "gb" => 1_000_000_000.0,
        _ => return None,
    };
    Some((num * mult) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_line() {
        let line = "[download]  45.2% of  10.50MiB at  1.23MiB/s ETA 00:05";
        let u = parse_progress_line(line).expect("debe parsear");
        assert!((u.percent.unwrap() - 45.2).abs() < 0.001);
        assert_eq!(u.speed.as_deref(), Some("1.23MiB/s"));
        assert_eq!(u.eta.as_deref(), Some("00:05"));
        assert_eq!(u.total, Some((10.5 * 1024.0 * 1024.0) as i64));
    }

    #[test]
    fn ignores_non_progress_lines() {
        assert!(parse_progress_line("[download] Destination: C:\\x\\a.webm").is_none());
        assert!(parse_progress_line("[Merger] Merging formats").is_none());
    }

    #[test]
    fn detects_playlist_kind() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"_type":"playlist","id":"PL1","title":"Mi lista","uploader":"Canal",
                "entries":[{"id":"abc","title":"Uno","duration":12.0,"url":"https://www.youtube.com/watch?v=abc"}]}"#,
        )
        .unwrap();
        let info = build_media_info(&v, "https://www.youtube.com/playlist?list=PL1");
        assert_eq!(info.kind, "playlist");
        assert_eq!(info.entries.len(), 1);
        assert_eq!(info.entries[0].channel, "Canal");
    }

    #[test]
    fn size_parsing() {
        assert_eq!(parse_size("1KiB"), Some(1024));
        assert_eq!(parse_size("2MiB"), Some(2 * 1024 * 1024));
        assert_eq!(parse_size("Unknown"), None);
    }
}
