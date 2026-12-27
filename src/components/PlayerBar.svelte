<script lang="ts">
  import { formatTime, getExtension, thumbUrl } from '../lib/format';
  import { playerApi } from '../lib/playerApi';
  import type { LoopMode, PlaybackState } from '../lib/types';

  interface Props {
    state: PlaybackState;
    fullscreen: boolean;
    currentFavorite?: boolean;
    onToggleFullscreen: () => void;
    onFocusVideo?: () => void;
    onToggleFavorite?: (trackId: number) => void;
  }

  let {
    state: ps,
    fullscreen,
    currentFavorite = false,
    onToggleFullscreen,
    onFocusVideo,
    onToggleFavorite,
  }: Props = $props();

  let seeking = $state(false);
  let seekPreview = $state(0);

  const effectivePosition = $derived(seeking ? seekPreview : ps.position);
  const currentThumb = $derived(thumbUrl(ps.current?.thumbKey));
  const progressPct = $derived(
    ps.duration > 0 ? Math.min(100, Math.max(0, (effectivePosition / ps.duration) * 100)) : 0
  );

  function cycleLoop() {
    const order: LoopMode[] = ['off', 'all', 'one'];
    const idx = order.indexOf(ps.loopMode);
    const next = order[(idx + 1) % order.length];
    playerApi.setLoopMode(next);
  }

  function loopLabel(mode: LoopMode): string {
    if (mode === 'one') return 'Bucle: una canción';
    if (mode === 'all') return 'Bucle: toda la lista';
    return 'Bucle: desactivado';
  }

  function updateSeekFromEvent(e: PointerEvent, el: HTMLElement) {
    const rect = el.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    seekPreview = ratio * (ps.duration || 0);
  }

  function onProgressDown(e: PointerEvent) {
    if (!ps.duration || ps.duration <= 0) return;
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    seeking = true;
    updateSeekFromEvent(e, el);
  }

  function onProgressMove(e: PointerEvent) {
    if (!seeking) return;
    updateSeekFromEvent(e, e.currentTarget as HTMLElement);
  }

  function onProgressUp(e: PointerEvent) {
    if (!seeking) return;
    const el = e.currentTarget as HTMLElement;
    updateSeekFromEvent(e, el);
    seeking = false;
    playerApi.seek(seekPreview);
  }

  function onVolumeInput(e: Event) {
    const v = Number((e.currentTarget as HTMLInputElement).value);
    playerApi.setVolume(v);
  }
</script>

<footer class="player-bar">
  <div class="progress-wrap">
    <div
      class="progress-track"
      role="slider"
      tabindex="0"
      aria-label="Progreso"
      aria-valuemin={0}
      aria-valuemax={ps.duration}
      aria-valuenow={effectivePosition}
      onpointerdown={onProgressDown}
      onpointermove={onProgressMove}
      onpointerup={onProgressUp}
    >
      <div class="progress-fill" style="width: {progressPct}%"></div>
      <div class="progress-thumb" style="left: {progressPct}%"></div>
    </div>
  </div>

  <div class="controls-row">
    <div class="track-info">
      <button
        class={['thumb-box', ps.hasVideo && 'clickable']}
        onclick={() => ps.hasVideo && onFocusVideo?.()}
        title={ps.hasVideo ? 'Ver video' : undefined}
      >
        {#if currentThumb}
          <img class="thumb-img" src={currentThumb} alt="" />
        {:else if ps.hasVideo}
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6">
            <rect x="2" y="4" width="20" height="16" />
            <polygon points="10,8.5 16,12 10,15.5" fill="currentColor" stroke="none" />
          </svg>
        {:else}
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6">
            <path d="M9 18V5l12-2v13" />
            <rect x="5" y="16" width="4" height="4" />
            <rect x="17" y="14" width="4" height="4" />
          </svg>
        {/if}
      </button>
      <div class="meta">
        <div class="title" title={ps.current?.title ?? ''}>
          {ps.current ? ps.current.title : 'Sin reproducción'}
        </div>
        <div class="sub">
          {#if ps.current}
            <span>{ps.current.artist ?? getExtension(ps.current.path)}</span>
            {#if ps.hasVideo && ps.videoWidth > 0}
              <span class="dot">·</span>
              <span>{ps.videoWidth}×{ps.videoHeight}</span>
            {/if}
          {:else}
            <span>Abre un archivo de audio o video</span>
          {/if}
        </div>
      </div>
      {#if ps.current?.id && onToggleFavorite}
        <button
          class={['ctrl-btn fav-btn', currentFavorite && 'fav-on']}
          title={currentFavorite ? 'Quitar de favoritos' : 'Marcar como favorito'}
          onclick={() => ps.current?.id && onToggleFavorite(ps.current.id)}
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill={currentFavorite ? 'currentColor' : 'none'} stroke="currentColor" stroke-width="1.8">
            <polygon points="12 21.35 10.55 20.03 5.4 15.36 2 11.28 2 7.5 5 4.5 9 4.5 12 7.5 15 4.5 19 4.5 22 7.5 22 11.28 18.6 15.36 13.45 20.04 12 21.35" />
          </svg>
        </button>
      {/if}
    </div>

    <div class="transport">
      <button
        class={['ctrl-btn', ps.shuffle && 'active']}
        title={ps.shuffle ? 'Aleatorio: activado (S)' : 'Aleatorio: desactivado (S)'}
        onclick={() => playerApi.toggleShuffle()}
      >
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
          <polyline points="16 3 21 3 21 8" />
          <line x1="4" y1="20" x2="21" y2="3" />
          <polyline points="21 16 21 21 16 21" />
          <line x1="15" y1="15" x2="21" y2="21" />
          <line x1="4" y1="4" x2="9" y2="9" />
        </svg>
      </button>

      <button
        class={['ctrl-btn', ps.loopMode !== 'off' && 'active']}
        title={loopLabel(ps.loopMode)}
        onclick={cycleLoop}
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
          <polyline points="17 1 21 5 17 9" />
          <path d="M3 11V9a4 4 0 0 1 4-4h14" />
          <polyline points="7 23 3 19 7 15" />
          <path d="M21 13v2a4 4 0 0 1-4 4H3" />
        </svg>
        {#if ps.loopMode === 'one'}
          <span class="loop-badge">1</span>
        {/if}
      </button>

      <button class="ctrl-btn" title="Anterior" onclick={() => playerApi.prev()}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
          <rect x="4" y="5" width="2.5" height="14" />
          <polygon points="20,5 8,12 20,19" />
        </svg>
      </button>

      <button class="ctrl-btn skip-btn" title="Retroceder 10s" onclick={() => playerApi.seekRelative(-10)}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
          <path d="M3 12a9 9 0 1 0 3-6.7L3 8" />
          <polyline points="3 3 3 8 8 8" />
        </svg>
        <span class="skip-txt">-10</span>
      </button>

      <button
        class="play-btn"
        title={ps.playing ? 'Pausar (Espacio)' : 'Reproducir (Espacio)'}
        onclick={() => playerApi.togglePause()}
      >
        {#if ps.playing}
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
            <rect x="6" y="4" width="4" height="16" />
            <rect x="14" y="4" width="4" height="16" />
          </svg>
        {:else}
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
            <polygon points="6,4 20,12 6,20" />
          </svg>
        {/if}
      </button>

      <button class="ctrl-btn skip-btn" title="Adelantar 10s" onclick={() => playerApi.seekRelative(10)}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
          <path d="M21 12a9 9 0 1 1-3-6.7L21 8" />
          <polyline points="21 3 21 8 16 8" />
        </svg>
        <span class="skip-txt">+10</span>
      </button>

      <button class="ctrl-btn" title="Siguiente" onclick={() => playerApi.next()}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
          <polygon points="4,5 16,12 4,19" />
          <rect x="17.5" y="5" width="2.5" height="14" />
        </svg>
      </button>

      <div class="time-readout">
        <span>{formatTime(effectivePosition)}</span>
        <span class="sep">/</span>
        <span class="dur">{formatTime(ps.duration)}</span>
      </div>
    </div>

    <div class="right-controls">
      <button
        class={['ctrl-btn', ps.muted && 'active']}
        title={ps.muted ? 'Activar sonido (M)' : 'Silenciar (M)'}
        onclick={() => playerApi.toggleMute()}
      >
        {#if ps.muted || ps.volume <= 0}
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
            <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
            <line x1="22" y1="9" x2="16" y2="15" />
            <line x1="16" y1="9" x2="22" y2="15" />
          </svg>
        {:else}
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
            <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
            <path d="M15.5 8.5a5 5 0 0 1 0 7" />
            <path d="M18.5 5.5a9 9 0 0 1 0 13" />
          </svg>
        {/if}
      </button>

      <input
        class="vol-slider"
        type="range"
        min="0"
        max="100"
        step="1"
        value={ps.muted ? 0 : Math.round(ps.volume)}
        oninput={onVolumeInput}
        title="Volumen: {Math.round(ps.volume)}%"
      />
      <span class="vol-num">{Math.round(ps.muted ? 0 : ps.volume)}%</span>

      <button
        class={['ctrl-btn', fullscreen && 'active']}
        title={fullscreen ? 'Salir de pantalla completa (F / Esc)' : 'Pantalla completa (F)'}
        onclick={onToggleFullscreen}
      >
        {#if fullscreen}
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
            <polyline points="4 14 10 14 10 20" />
            <polyline points="20 10 14 10 14 4" />
            <line x1="14" y1="10" x2="21" y2="3" />
            <line x1="3" y1="21" x2="10" y2="14" />
          </svg>
        {:else}
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
            <polyline points="15 3 21 3 21 9" />
            <polyline points="9 21 3 21 3 15" />
            <line x1="21" y1="3" x2="14" y2="10" />
            <line x1="3" y1="21" x2="10" y2="14" />
          </svg>
        {/if}
      </button>
    </div>
  </div>
</footer>

<style>
  .player-bar {
    height: 78px;
    background: var(--bg-elevated);
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
    z-index: 20;
  }

  .progress-wrap {
    padding: 0;
    height: 10px;
    display: flex;
    align-items: flex-start;
    cursor: pointer;
  }

  .progress-track {
    position: relative;
    width: 100%;
    height: 4px;
    background: var(--bg-active);
    transition: height var(--ease-fast);
  }

  .progress-wrap:hover .progress-track {
    height: 6px;
  }

  .progress-fill {
    height: 100%;
    background: var(--accent-grad);
    pointer-events: none;
  }

  .progress-thumb {
    position: absolute;
    top: -3px;
    width: 10px;
    height: 10px;
    margin-left: -5px;
    background: var(--accent-grad);
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--ease-fast);
  }

  .progress-wrap:hover .progress-thumb {
    opacity: 1;
  }

  .controls-row {
    flex: 1;
    display: grid;
    grid-template-columns: minmax(200px, 1fr) auto minmax(200px, 1fr);
    align-items: center;
    gap: 16px;
    padding: 0 16px 4px;
  }

  .track-info {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .thumb-box {
    width: 44px;
    height: 44px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    display: grid;
    place-items: center;
    color: var(--text-secondary);
    flex-shrink: 0;
    overflow: hidden;
  }

  .thumb-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .thumb-box.clickable:hover {
    border-color: var(--accent);
    color: var(--accent);
  }

  .meta {
    min-width: 0;
  }

  .title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sub {
    font-size: 11px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .dot {
    color: var(--text-muted);
  }

  .transport {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .ctrl-btn {
    position: relative;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    color: var(--text-secondary);
    border: 1px solid transparent;
    transition: background-color var(--ease-fast), color var(--ease-fast), border-color var(--ease-fast);
  }

  .ctrl-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .ctrl-btn.active {
    color: var(--accent);
  }

  .fav-btn.fav-on {
    color: var(--accent);
  }

  .skip-btn {
    width: 40px;
    gap: 1px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .skip-txt {
    font-size: 9px;
    font-family: var(--font-mono);
    font-weight: 700;
    letter-spacing: -0.04em;
  }

  .loop-badge {
    position: absolute;
    right: 2px;
    bottom: 2px;
    font-size: 9px;
    font-weight: 700;
    color: var(--accent);
    line-height: 1;
  }

  .play-btn {
    width: 38px;
    height: 38px;
    background: var(--accent-grad);
    color: var(--on-accent);
    display: grid;
    place-items: center;
    transition: filter var(--ease-fast), transform var(--ease-fast);
  }

  .play-btn:hover {
    filter: brightness(1.12);
  }

  .play-btn:active {
    transform: scale(0.96);
  }

  .time-readout {
    margin-left: 10px;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-primary);
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 86px;
  }

  .time-readout .sep,
  .time-readout .dur {
    color: var(--text-muted);
  }

  .right-controls {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }

  .vol-slider {
    -webkit-appearance: none;
    appearance: none;
    width: 88px;
    height: 4px;
    background: var(--bg-active);
    cursor: pointer;
  }

  .vol-slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 10px;
    height: 12px;
    background: var(--accent-grad);
    border: none;
  }

  .vol-slider::-webkit-slider-thumb:hover {
    background: var(--accent-grad);
  }

  .vol-num {
    width: 34px;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-secondary);
    text-align: right;
  }
</style>
