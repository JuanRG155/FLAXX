<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { open } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import { downloadApi } from '../lib/downloadApi';
  import { formatTime } from '../lib/format';
  import type {
    AudioQuality,
    DepsProgress,
    DownloadJob,
    DownloadMode,
    DownloadSpec,
    MediaEntry,
    MediaInfo,
    ToolStatus,
  } from '../lib/types';

  const SETTING_DIR = 'download.lastDir';
  const SETTING_ORGANIZE = 'download.organize';

  let url = $state('');
  let probing = $state(false);
  let probeError = $state('');
  let info = $state<MediaInfo | null>(null);
  let selected = $state<Set<string>>(new Set());

  let mode = $state<DownloadMode>('audio');
  let audioQuality = $state<AudioQuality>('high');
  let videoFormat = $state('mp4');
  let maxHeight = $state<number | null>(null);

  let outDir = $state('');
  let organize = $state(true);
  let dirReady = $state(false);

  let tools = $state<ToolStatus | null>(null);
  let depProgress = $state<Record<string, DepsProgress>>({});
  let installingDeps = $state(false);
  let jobs = $state<DownloadJob[]>([]);
  let toasts = $state<{ id: number; type: 'success' | 'error'; text: string }[]>([]);
  let toastSeq = 0;

  const entries = $derived(info?.entries ?? []);
  const allSelected = $derived(entries.length > 0 && selected.size === entries.length);
  const activeCount = $derived(
    jobs.filter((j) => ['queued', 'downloading', 'processing', 'paused'].includes(j.status)).length
  );
  const finishedCount = $derived(
    jobs.filter((j) => ['completed', 'error', 'cancelled'].includes(j.status)).length
  );

  const missingDeps = $derived.by(() => {
    const list: { key: string; label: string }[] = [];
    if (tools && !tools.ytDlpPath) list.push({ key: 'yt-dlp', label: 'yt-dlp' });
    if (tools && !tools.ffmpegPath) list.push({ key: 'ffmpeg', label: 'ffmpeg' });
    if (tools && !tools.jsRuntime)
      list.push({ key: 'js-runtime', label: 'runtime de JavaScript (Deno)' });
    return list;
  });

  // Combina cada dependencia faltante con su progreso para la vista de descarga.
  const depItems = $derived(missingDeps.map((d) => ({ ...d, p: depProgress[d.key] })));

  function depLabel(key: string): string {
    if (key === 'yt-dlp') return 'yt-dlp';
    if (key === 'ffmpeg') return 'ffmpeg';
    if (key === 'js-runtime') return 'runtime de JavaScript';
    return key;
  }

  const availableHeights = $derived.by(() => {
    if (!info) return [] as number[];
    const set = new Set<number>();
    for (const f of info.formats) {
      const m = /^(\d+)p$/.exec(f.resolution);
      if (m) set.add(Number(m[1]));
    }
    return [...set].sort((a, b) => b - a);
  });

  function toast(type: 'success' | 'error', text: string) {
    const id = ++toastSeq;
    toasts = [...toasts, { id, type, text }];
    setTimeout(() => {
      toasts = toasts.filter((t) => t.id !== id);
    }, 4500);
  }

  async function refreshTools() {
    tools = await downloadApi.checkTools();
  }

  async function installDeps() {
    if (missingDeps.length === 0) return;
    installingDeps = true;
    depProgress = {};
    try {
      await downloadApi.installDeps(missingDeps.map((d) => d.key));
    } catch (err) {
      installingDeps = false;
      toast('error', `No se pudo iniciar la descarga: ${err}`);
    }
  }

  function formatBytes(bytes: number): string {
    if (!bytes || bytes <= 0) return '—';
    const units = ['B', 'KB', 'MB', 'GB'];
    let value = bytes;
    let i = 0;
    while (value >= 1024 && i < units.length - 1) {
      value /= 1024;
      i++;
    }
    return `${value.toFixed(value >= 100 || i === 0 ? 0 : 1)} ${units[i]}`;
  }

  function joinPath(base: string, child: string): string {
    const sep = base.includes('\\') ? '\\' : '/';
    return base.replace(/[\\/]+$/, '') + sep + child;
  }

  function sanitize(name: string): string {
    const cleaned = name.replace(/[<>:"/\\|?*\u0000-\u001f]/g, '_').replace(/[. ]+$/, '').trim();
    return cleaned || 'Sin titulo';
  }

  function jobOutDir(): string {
    let dir = outDir;
    if (!dir) return dir;
    if (organize) {
      dir = joinPath(dir, mode === 'audio' ? 'Musica' : 'Videos');
      if (info?.kind === 'playlist') {
        dir = joinPath(dir, sanitize(info.title));
      }
    }
    return dir;
  }

  async function analyze() {
    probeError = '';
    info = null;
    selected = new Set();
    const value = url.trim();
    if (!value) {
      probeError = 'Pega un enlace de YouTube para comenzar.';
      return;
    }
    probing = true;
    try {
      const result = await downloadApi.probe(value);
      if (result.entries.length === 0) {
        probeError = 'No se encontró contenido descargable en el enlace.';
        return;
      }
      info = result;
      selected = new Set(result.entries.map((e) => e.id));
      if (result.kind === 'video') {
        mode = 'video';
      }
      const heights = new Set<number>();
      for (const f of result.formats) {
        const m = /^(\d+)p$/.exec(f.resolution);
        if (m) heights.add(Number(m[1]));
      }
      const sorted = [...heights].sort((a, b) => b - a);
      maxHeight = sorted.length ? sorted[0] : null;
    } catch (err) {
      probeError = String(err);
    } finally {
      probing = false;
    }
  }

  function toggleEntry(id: string) {
    const next = new Set(selected);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    selected = next;
  }

  function toggleAll() {
    selected = allSelected ? new Set() : new Set(entries.map((e) => e.id));
  }

  function buildSpecs(list: MediaEntry[]): DownloadSpec[] {
    const dir = jobOutDir();
    const playlist = info?.kind === 'playlist' ? info.title : null;
    return list.map((e) => ({
      url: e.url,
      title: e.title,
      channel: e.channel,
      thumbnail: e.thumbnail,
      duration: e.duration,
      mode,
      audioQuality: mode === 'audio' ? audioQuality : undefined,
      videoFormat: mode === 'video' ? videoFormat : undefined,
      maxHeight: mode === 'video' ? maxHeight : null,
      formatId: null,
      outDir: dir,
      playlist,
    }));
  }

  async function startDownload(list: MediaEntry[]) {
    if (!list.length) return;
    if (!outDir) {
      probeError = 'Selecciona una carpeta de destino antes de descargar.';
      return;
    }
    probeError = '';
    await downloadApi.start(buildSpecs(list));
    jobs = await downloadApi.list();
    toast('success', `Encoladas ${list.length} descarga(s).`);
  }

  function downloadSelected() {
    startDownload(entries.filter((e) => selected.has(e.id)));
  }

  function downloadAll() {
    startDownload(entries);
  }

  async function pickFolder() {
    const picked = await open({
      directory: true,
      multiple: false,
      title: 'Elegir carpeta de destino para las descargas',
      defaultPath: outDir || undefined,
    });
    if (!picked || Array.isArray(picked)) return;
    outDir = picked;
    dirReady = true;
    await downloadApi.setSetting(SETTING_DIR, picked);
  }

  function upsert(job: DownloadJob) {
    const idx = jobs.findIndex((j) => j.id === job.id);
    if (idx >= 0) {
      const copy = [...jobs];
      copy[idx] = job;
      jobs = copy;
    } else {
      jobs = [...jobs, job];
    }
  }

  function statusLabel(status: DownloadJob['status']): string {
    switch (status) {
      case 'queued':
        return 'En cola';
      case 'downloading':
        return 'Descargando';
      case 'processing':
        return 'Procesando';
      case 'paused':
        return 'En pausa';
      case 'completed':
        return 'Completado';
      case 'error':
        return 'Error';
      case 'cancelled':
        return 'Cancelado';
      default:
        return status;
    }
  }

  async function pause(id: string) {
    await downloadApi.pause(id);
  }
  async function resume(id: string) {
    await downloadApi.resume(id);
  }
  async function cancel(id: string) {
    await downloadApi.cancel(id);
  }
  async function remove(id: string) {
    await downloadApi.remove(id);
    jobs = jobs.filter((j) => j.id !== id);
  }
  async function clearFinished() {
    await downloadApi.clearFinished();
    jobs = jobs.filter((j) => !['completed', 'error', 'cancelled'].includes(j.status));
  }

  onMount(() => {
    let mounted = true;
    const unlisteners: Array<() => void> = [];

    downloadApi.checkTools().then((t) => {
      if (mounted) tools = t;
    });
    downloadApi.list().then((list) => {
      if (mounted) jobs = list;
    });
    Promise.all([downloadApi.getSetting(SETTING_DIR), downloadApi.getSetting(SETTING_ORGANIZE)]).then(
      ([dir, org]) => {
        if (!mounted) return;
        if (dir) outDir = dir;
        if (org !== null) organize = org === 'true';
        dirReady = true;
      }
    );

    listen<DownloadJob>('download:update', (e) => upsert(e.payload)).then((u) =>
      unlisteners.push(u)
    );
    listen<DownloadJob>('download:complete', (e) => {
      upsert(e.payload);
      toast('success', `Descarga completada: ${e.payload.title}`);
    }).then((u) => unlisteners.push(u));
    listen<DownloadJob>('download:error', (e) => {
      upsert(e.payload);
      toast('error', `Error al descargar: ${e.payload.title}`);
    }).then((u) => unlisteners.push(u));

    listen<DepsProgress>('deps:progress', async (e) => {
      const p = e.payload;
      depProgress = { ...depProgress, [p.name]: p };
      if (p.phase === 'done') {
        await refreshTools();
        if (tools && tools.ytDlpPath && tools.ffmpegPath && tools.jsRuntime) {
          installingDeps = false;
          toast('success', 'Dependencias instaladas correctamente.');
        }
      } else if (p.phase === 'error') {
        installingDeps = false;
        toast('error', `No se pudo instalar ${depLabel(p.name)}: ${p.error ?? ''}`);
      }
    }).then((u) => unlisteners.push(u));

    return () => {
      mounted = false;
      unlisteners.forEach((u) => u());
    };
  });

  $effect(() => {
    if (dirReady) {
      downloadApi.setSetting(SETTING_ORGANIZE, organize ? 'true' : 'false');
    }
  });
</script>

<div class="content-view">
  <div class="view-header">
    <div>
      <h1>Descargas de YouTube</h1>
      <p class="subtitle">
        Música en MP3 y videos con selección de calidad
        {#if activeCount > 0}· {activeCount} activa(s){/if}
        {#if finishedCount > 0}· {finishedCount} finalizada(s){/if}
      </p>
    </div>
    {#if finishedCount > 0}
      <div class="header-actions">
        <button class="btn-secondary" onclick={clearFinished}>Limpiar finalizadas</button>
      </div>
    {/if}
  </div>

  {#if tools && missingDeps.length > 0}
    <div class="dep-panel">
      <div class="dep-head">
        <div class="dep-text">
          <span class="dep-title">Faltan dependencias para descargar</span>
          <span class="dep-desc">
            No se encontró {missingDeps.map((d) => d.label).join(', ')}. FLAXX puede descargarla(s)
            automáticamente desde su fuente oficial.
          </span>
        </div>
        {#if !installingDeps}
          <button class="btn-primary" onclick={installDeps}>Descargar dependencias</button>
        {/if}
      </div>

      {#if installingDeps}
        <div class="dep-list">
          {#each depItems as dep (dep.key)}
            <div class="dep-item">
              <span class="dep-name">{dep.label}</span>
              <div class="dep-track">
                <div
                  class={['dep-fill', dep.p?.phase]}
                  style="width: {dep.p?.phase === 'done'
                    ? 100
                    : dep.p?.total
                      ? Math.min(100, (dep.p.downloaded / dep.p.total) * 100)
                      : 0}%"
                ></div>
              </div>
              <span class="dep-status">
                {#if !dep.p}
                  En espera
                {:else if dep.p.phase === 'downloading'}
                  {dep.p.total > 0
                    ? `${Math.round((dep.p.downloaded / dep.p.total) * 100)}%`
                    : 'Descargando...'}
                {:else if dep.p.phase === 'extracting'}
                  Extrayendo...
                {:else if dep.p.phase === 'done'}
                  Listo
                {:else}
                  Error
                {/if}
              </span>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  <div class="dl-scroll">
    <section class="card">
      <div class="url-row">
        <div class="url-box">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
            <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
            <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
          </svg>
          <input
            type="text"
            placeholder="Pega el enlace de un video o playlist de YouTube..."
            bind:value={url}
            onkeydown={(e) => e.key === 'Enter' && analyze()}
          />
        </div>
        <button class="btn-primary" disabled={probing} onclick={analyze}>
          {probing ? 'Analizando...' : 'Analizar'}
        </button>
      </div>

      {#if probeError}
        <div class="probe-error">{probeError}</div>
      {/if}

      {#if info}
        <div class="media-head">
          {#if info.thumbnail}
            <img class="media-thumb" src={info.thumbnail} alt="" loading="lazy" />
          {/if}
          <div class="media-meta">
            <span class="media-kind">{info.kind === 'playlist' ? 'PLAYLIST' : 'VIDEO'}</span>
            <div class="media-title" title={info.title}>{info.title}</div>
            <div class="media-sub">
              {info.channel || 'Canal desconocido'}
              {#if info.kind === 'playlist'}· {entries.length} elementos{/if}
            </div>
          </div>
        </div>
      {/if}
    </section>

    {#if info}
      <section class="card">
        <div class="card-title">Opciones de descarga</div>

        <div class="options-grid">
          <div class="opt-block">
            <span class="opt-label">TIPO</span>
            <div class="segmented">
              <button class={['seg', mode === 'audio' && 'active']} onclick={() => (mode = 'audio')}>
                Música (MP3)
              </button>
              <button class={['seg', mode === 'video' && 'active']} onclick={() => (mode = 'video')}>
                Video
              </button>
            </div>
          </div>

          {#if mode === 'audio'}
            <div class="opt-block">
              <span class="opt-label">CALIDAD DE AUDIO</span>
              <div class="segmented">
                <button
                  class={['seg', audioQuality === 'normal' && 'active']}
                  onclick={() => (audioQuality = 'normal')}
                >
                  Normal · 128 kbps
                </button>
                <button
                  class={['seg', audioQuality === 'high' && 'active']}
                  onclick={() => (audioQuality = 'high')}
                >
                  Alta · 320 kbps
                </button>
              </div>
            </div>
          {:else}
            <div class="opt-block">
              <span class="opt-label">FORMATO DE VIDEO</span>
              <select bind:value={videoFormat}>
                <option value="mp4">MP4</option>
                <option value="mkv">MKV</option>
                <option value="webm">WEBM</option>
              </select>
            </div>
            <div class="opt-block">
              <span class="opt-label">CALIDAD MÁXIMA</span>
              <select
                value={maxHeight ?? 'best'}
                onchange={(e) => {
                  const v = (e.currentTarget as HTMLSelectElement).value;
                  maxHeight = v === 'best' ? null : Number(v);
                }}
              >
                <option value="best">Mejor disponible</option>
                {#each availableHeights as h (h)}
                  <option value={String(h)}>{h}p</option>
                {/each}
              </select>
            </div>
          {/if}
        </div>

        <div class="dest-row">
          <div class="dest-info">
            <span class="opt-label">CARPETA DE DESTINO</span>
            <span class="dest-path" title={outDir || 'Sin seleccionar'}>
              {outDir || 'Sin seleccionar'}
            </span>
          </div>
          <button class="btn-secondary" onclick={pickFolder}>Cambiar carpeta</button>
        </div>

        <label class="check-row">
          <input type="checkbox" bind:checked={organize} />
          <span>Organizar en subcarpetas (Música / Videos / nombre de playlist)</span>
        </label>
      </section>

      <section class="card">
        <div class="list-head">
          <label class="check-row compact">
            <input type="checkbox" checked={allSelected} onchange={toggleAll} />
            <span>{selected.size} de {entries.length} seleccionados</span>
          </label>
          <div class="header-actions">
            <button class="btn-secondary" disabled={selected.size === 0} onclick={downloadSelected}>
              Descargar seleccionados
            </button>
            <button class="btn-primary" onclick={downloadAll}>Descargar todo</button>
          </div>
        </div>

        <div class="entries">
          {#each entries as entry (entry.id)}
            <label class={['entry-row', selected.has(entry.id) && 'picked']}>
              <input
                type="checkbox"
                checked={selected.has(entry.id)}
                onchange={() => toggleEntry(entry.id)}
              />
              <span class="entry-thumb">
                {#if entry.thumbnail}
                  <img src={entry.thumbnail} alt="" loading="lazy" />
                {/if}
              </span>
              <span class="entry-text">
                <span class="entry-title" title={entry.title}>{entry.title}</span>
                <span class="entry-sub">{entry.channel || info.channel}</span>
              </span>
              <span class="entry-dur">{entry.duration > 0 ? formatTime(entry.duration) : '--:--'}</span>
            </label>
          {/each}
        </div>
      </section>
    {/if}

    <section class="card">
      <div class="list-head">
        <div class="card-title">Descargas</div>
        {#if jobs.length > 0}
          <span class="jobs-count">{activeCount} activas · {finishedCount} finalizadas</span>
        {/if}
      </div>

      {#if jobs.length === 0}
        <div class="jobs-empty">Aún no hay descargas. Analiza un enlace y comienza una.</div>
      {:else}
        <div class="jobs">
          {#each jobs as job (job.id)}
            <div class="job-row">
              <span class="entry-thumb">
                {#if job.thumbnail}
                  <img src={job.thumbnail} alt="" loading="lazy" />
                {/if}
              </span>
              <div class="job-body">
                <div class="job-top">
                  <span class="job-title" title={job.title}>{job.title}</span>
                  <span class={['job-badge', job.status]}>{statusLabel(job.status)}</span>
                </div>
                <div class="job-sub">
                  <span>{job.qualityLabel}</span>
                  {#if job.status === 'downloading' || job.status === 'processing'}
                    <span>{job.progress.toFixed(1)}%</span>
                    {#if job.speed}<span>{job.speed}</span>{/if}
                    {#if job.totalBytes > 0}
                      <span>
                        {formatBytes(job.downloadedBytes)} / {formatBytes(job.totalBytes)}
                      </span>
                    {:else if job.downloadedBytes > 0}
                      <span>{formatBytes(job.downloadedBytes)}</span>
                    {/if}
                    {#if job.eta}<span>ETA {job.eta}</span>{/if}
                  {:else if job.status === 'completed'}
                    <span>{formatBytes(job.totalBytes)}</span>
                  {:else if job.status === 'error' && job.error}
                    <span class="job-error">{job.error}</span>
                  {/if}
                </div>
                <div class="progress-track">
                  <div
                    class={['progress-fill', job.status]}
                    style="width: {Math.max(0, Math.min(100, job.progress))}%"
                  ></div>
                </div>
              </div>
              <div class="job-actions">
                {#if job.status === 'downloading' || job.status === 'processing' || job.status === 'queued'}
                  <button class="mini-btn" title="Pausar" onclick={() => pause(job.id)}>❚❚</button>
                  <button class="mini-btn danger" title="Cancelar" onclick={() => cancel(job.id)}>✕</button>
                {:else if job.status === 'paused'}
                  <button class="mini-btn" title="Reanudar" onclick={() => resume(job.id)}>▶</button>
                  <button class="mini-btn danger" title="Cancelar" onclick={() => cancel(job.id)}>✕</button>
                {:else}
                  <button class="mini-btn" title="Quitar de la lista" onclick={() => remove(job.id)}>🗑</button>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  </div>
</div>

<div class="toast-stack">
  {#each toasts as t (t.id)}
    <div class={['toast', t.type]}>{t.text}</div>
  {/each}
</div>

<style>
  .content-view {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 18px 22px 0;
    animation: viewEnter 160ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .view-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding-bottom: 14px;
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  h1 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
  }

  .subtitle {
    margin: 3px 0 0;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .header-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .dep-panel {
    margin-top: 12px;
    padding: 10px 12px;
    background: rgba(248, 113, 113, 0.08);
    border: 1px solid var(--danger);
    display: flex;
    flex-direction: column;
    gap: 10px;
    flex-shrink: 0;
  }

  .dep-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .dep-text {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .dep-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--danger);
  }

  .dep-desc {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .dep-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .dep-item {
    display: grid;
    grid-template-columns: 180px 1fr 92px;
    align-items: center;
    gap: 10px;
  }

  .dep-name {
    font-size: 12px;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dep-track {
    height: 6px;
    background: var(--bg-base);
    border: 1px solid var(--border);
    overflow: hidden;
  }

  .dep-fill {
    height: 100%;
    background: var(--accent-grad);
    transition: width 180ms linear;
  }

  .dep-fill.done {
    background: #4ade80;
  }

  .dep-fill.error {
    background: var(--danger);
  }

  .dep-status {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-secondary);
    text-align: right;
  }

  .dl-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 0 18px;
  }

  .card {
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .card-title {
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-secondary);
  }

  .url-row {
    display: flex;
    gap: 8px;
  }

  .url-box {
    flex: 1;
    min-width: 0;
    height: 38px;
    padding: 0 12px;
    background: var(--bg-base);
    border: 1px solid var(--border-strong);
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text-muted);
  }

  .url-box:focus-within {
    border-color: var(--accent);
    color: var(--text-primary);
  }

  .url-box input {
    flex: 1;
    min-width: 0;
    background: transparent;
    border: none;
    color: var(--text-primary);
    font-size: 13px;
  }

  .probe-error {
    padding: 8px 12px;
    background: rgba(248, 113, 113, 0.1);
    border: 1px solid var(--danger);
    color: var(--danger);
    font-size: 12px;
  }

  .media-head {
    display: flex;
    gap: 12px;
    align-items: center;
  }

  .media-thumb {
    width: 96px;
    height: 54px;
    object-fit: cover;
    border: 1px solid var(--border);
    flex-shrink: 0;
  }

  .media-meta {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .media-kind {
    align-self: flex-start;
    padding: 1px 6px;
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.08em;
    background: var(--accent-dim);
    border: 1px solid var(--accent);
    color: var(--accent);
  }

  .media-title {
    font-size: 14px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .media-sub {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .options-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
  }

  .opt-block {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .opt-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.1em;
    color: var(--text-muted);
  }

  .segmented {
    display: flex;
    border: 1px solid var(--border-strong);
  }

  .seg {
    height: 32px;
    padding: 0 14px;
    font-size: 12px;
    color: var(--text-secondary);
    background: var(--bg-surface);
    border-right: 1px solid var(--border-strong);
  }

  .seg:last-child {
    border-right: none;
  }

  .seg:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  .seg.active {
    background: var(--accent-dim);
    color: var(--accent);
  }

  select {
    height: 32px;
    padding: 0 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-strong);
    color: var(--text-primary);
    font-size: 12px;
  }

  .dest-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }

  .dest-info {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .dest-path {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 60vw;
  }

  .check-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--text-secondary);
    cursor: pointer;
  }

  .check-row.compact {
    font-weight: 600;
    color: var(--text-primary);
  }

  .check-row input {
    width: 14px;
    height: 14px;
    accent-color: var(--accent);
  }

  .list-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .entries {
    max-height: 340px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .entry-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border: 1px solid transparent;
    background: var(--bg-surface);
    cursor: pointer;
    transition: border-color var(--ease-fast), background-color var(--ease-fast);
  }

  .entry-row:hover {
    background: var(--bg-hover);
  }

  .entry-row.picked {
    border-color: var(--border-strong);
  }

  .entry-row input {
    width: 14px;
    height: 14px;
    accent-color: var(--accent);
    flex-shrink: 0;
  }

  .entry-thumb {
    width: 56px;
    height: 32px;
    flex-shrink: 0;
    background: var(--bg-base);
    border: 1px solid var(--border);
    overflow: hidden;
    display: grid;
    place-items: center;
  }

  .entry-thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .entry-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .entry-title {
    font-size: 12.5px;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .entry-sub {
    font-size: 11px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .entry-dur {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .jobs-count {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-muted);
  }

  .jobs-empty {
    padding: 22px;
    border: 1px dashed var(--border);
    color: var(--text-secondary);
    font-size: 12px;
    text-align: center;
  }

  .jobs {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .job-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
  }

  .job-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .job-top {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .job-title {
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .job-badge {
    flex-shrink: 0;
    padding: 1px 6px;
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    border: 1px solid var(--border-strong);
    color: var(--text-secondary);
  }

  .job-badge.downloading,
  .job-badge.processing {
    border-color: var(--accent);
    color: var(--accent);
  }

  .job-badge.completed {
    border-color: #4ade80;
    color: #4ade80;
  }

  .job-badge.error,
  .job-badge.cancelled {
    border-color: var(--danger);
    color: var(--danger);
  }

  .job-badge.paused {
    border-color: #facc15;
    color: #facc15;
  }

  .job-sub {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--text-secondary);
  }

  .job-error {
    color: var(--danger);
    font-family: var(--font-sans);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 46vw;
  }

  .progress-track {
    height: 4px;
    background: var(--bg-base);
    border: 1px solid var(--border);
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    background: var(--accent-grad);
    transition: width 180ms linear;
  }

  .progress-fill.completed {
    background: #4ade80;
  }

  .progress-fill.error,
  .progress-fill.cancelled {
    background: var(--danger);
  }

  .progress-fill.paused {
    background: #facc15;
  }

  .job-actions {
    display: flex;
    gap: 4px;
    flex-shrink: 0;
  }

  .mini-btn {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    font-size: 11px;
    color: var(--text-secondary);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
  }

  .mini-btn:hover {
    color: var(--text-primary);
    border-color: var(--border-strong);
  }

  .mini-btn.danger:hover {
    color: var(--danger);
    border-color: var(--danger);
  }

  .btn-primary {
    height: 32px;
    padding: 0 14px;
    background: var(--accent-grad);
    color: var(--on-accent);
    font-size: 12px;
    font-weight: 600;
    transition: filter var(--ease-fast);
  }

  .btn-primary:hover:not(:disabled) {
    filter: brightness(1.12);
  }

  .btn-secondary {
    height: 32px;
    padding: 0 14px;
    background: var(--bg-surface);
    border: 1px solid var(--border-strong);
    color: var(--text-primary);
    font-size: 12px;
  }

  .btn-secondary:hover:not(:disabled) {
    border-color: var(--accent);
    background: var(--bg-hover);
  }

  .btn-primary:disabled,
  .btn-secondary:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .toast-stack {
    position: absolute;
    right: 18px;
    bottom: 18px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    z-index: 60;
    pointer-events: none;
  }

  .toast {
    padding: 10px 14px;
    min-width: 220px;
    max-width: 360px;
    font-size: 12px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-left: 3px solid var(--accent);
    color: var(--text-primary);
    animation: viewEnter 160ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .toast.success {
    border-left-color: #4ade80;
  }

  .toast.error {
    border-left-color: var(--danger);
  }
</style>
