<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { downloadApi } from '../lib/downloadApi';
  import type { DepsProgress } from '../lib/types';

  interface DepItem {
    key: string;
    label: string;
  }

  interface Props {
    deps: DepItem[];
    onClose: (completed: boolean) => void;
  }

  let { deps, onClose }: Props = $props();

  let progress = $state<Record<string, DepsProgress>>({});
  let started = $state(false);
  let requestError = $state('');

  const order = $derived(deps.map((d) => d.key));

  const allDone = $derived(
    order.length > 0 && order.every((k) => progress[k]?.phase === 'done')
  );
  const anyError = $derived(
    order.some((k) => progress[k]?.phase === 'error') || !!requestError
  );

  const primaryLabel = $derived(
    allDone
      ? 'Aceptar'
      : started
        ? anyError
          ? 'Reintentar'
          : 'Descargando...'
        : 'Descargar todas'
  );
  const primaryDisabled = $derived(started && !allDone && !anyError);

  async function run() {
    if (allDone) {
      onClose(true);
      return;
    }
    started = true;
    requestError = '';
    progress = {};
    try {
      await downloadApi.installDeps(order);
    } catch (err) {
      requestError = String(err);
      started = false;
    }
  }

  function pct(p?: DepsProgress): number {
    if (!p) return 0;
    if (p.phase === 'done') return 100;
    if (p.phase === 'error') return 100;
    if (p.total > 0) return Math.min(100, (p.downloaded / p.total) * 100);
    return 0;
  }

  function statusText(p?: DepsProgress): string {
    if (!p) return 'En espera';
    if (p.phase === 'downloading')
      return p.total > 0 ? `${Math.round((p.downloaded / p.total) * 100)}%` : 'Descargando...';
    if (p.phase === 'extracting') return 'Extrayendo...';
    if (p.phase === 'done') return 'Listo';
    return 'Error';
  }

  onMount(() => {
    const un = listen<DepsProgress>('deps:progress', (e) => {
      const p = e.payload;
      if (!order.includes(p.name)) return;
      progress = { ...progress, [p.name]: p };
    });
    return () => {
      un.then((u) => u());
    };
  });
</script>

<div class="backdrop">
  <div class="modal" role="dialog" aria-modal="true">
    <div class="modal-head">
      <span class="head-icon" aria-hidden="true">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
          <path d="M12 3v12" />
          <path d="m7 10 5 5 5-5" />
          <path d="M5 21h14" />
        </svg>
      </span>
      <h2>Configuración inicial</h2>
    </div>

    <div class="modal-body">
      {#if !started}
        <p class="lead">
          Para habilitar la descarga de música y video se necesitan estas herramientas. FLAXX las
          descargará automáticamente desde sus fuentes oficiales:
        </p>
        <ul class="dep-list">
          {#each deps as dep (dep.key)}
            <li>
              <span class="dot"></span>
              <span class="dep-name">{dep.label}</span>
            </li>
          {/each}
        </ul>
        <p class="note">No se descargará nada más ni se modificará tu contenido personal.</p>
      {:else}
        <p class="lead">Descargando las herramientas necesarias…</p>
        <div class="dep-list">
          {#each deps as dep (dep.key)}
            <div class="dep-item">
              <span class="dep-name">{dep.label}</span>
              <div class="dep-track">
                <div
                  class={['dep-fill', progress[dep.key]?.phase]}
                  style="width: {pct(progress[dep.key])}%"
                ></div>
              </div>
              <span class="dep-status">{statusText(progress[dep.key])}</span>
            </div>
          {/each}
        </div>
        {#if anyError && !allDone}
          <p class="error">No se pudieron descargar todas las herramientas. Revisa tu conexión e inténtalo de nuevo.</p>
        {/if}
      {/if}
    </div>

    <div class="modal-foot">
      <button class="btn-secondary" onclick={() => onClose(allDone)} disabled={primaryDisabled}>
        {allDone ? 'Cerrar' : 'Ahora no'}
      </button>
      <button class="btn-primary" onclick={run} disabled={primaryDisabled}>
        {primaryLabel}
      </button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: var(--overlay);
    display: grid;
    place-items: center;
    z-index: 100;
  }

  .modal {
    width: min(480px, 92vw);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    display: flex;
    flex-direction: column;
    animation: pop var(--ease-fast, 120ms ease-out);
  }

  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(6px) scale(0.98);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }

  .modal-head {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--border);
  }

  .head-icon {
    display: grid;
    place-items: center;
    color: var(--accent);
  }

  .modal-head h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .modal-body {
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .lead {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-primary);
  }

  .dep-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .dep-list li {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 12.5px;
    color: var(--text-primary);
  }

  .dot {
    width: 6px;
    height: 6px;
    background: var(--accent);
    flex-shrink: 0;
  }

  .dep-item {
    display: grid;
    grid-template-columns: 150px 1fr 84px;
    align-items: center;
    gap: 10px;
  }

  .dep-name {
    font-size: 12.5px;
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

  .note {
    margin: 0;
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .error {
    margin: 0;
    padding: 8px 10px;
    font-size: 12px;
    color: var(--danger);
    background: rgba(248, 113, 113, 0.08);
    border: 1px solid var(--danger);
  }

  .modal-foot {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 14px 18px;
    border-top: 1px solid var(--border);
  }

  .btn-primary,
  .btn-secondary {
    height: 32px;
    padding: 0 16px;
    font-size: 12px;
    font-weight: 600;
  }

  .btn-primary {
    background: var(--accent-grad);
    color: var(--on-accent);
    transition: filter var(--ease-fast);
  }

  .btn-primary:hover:not(:disabled) {
    filter: brightness(1.12);
  }

  .btn-secondary {
    background: var(--bg-surface);
    border: 1px solid var(--border-strong);
    color: var(--text-primary);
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
</style>
