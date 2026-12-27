<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { libraryApi } from '../lib/libraryApi';
  import type { FolderRow } from '../lib/types';

  interface Props {
    folders: FolderRow[];
    scanning: boolean;
    onClose: () => void;
    onUpdated: () => void;
  }

  let { folders, scanning, onClose, onUpdated }: Props = $props();

  async function pickFolder(asDefault: boolean) {
    const selected = await open({
      directory: true,
      multiple: false,
      title: asDefault ? 'Elegir carpeta de música por defecto' : 'Agregar carpeta multimedia',
    });
    if (!selected || Array.isArray(selected)) return;
    await libraryApi.addFolder(selected, asDefault);
    onUpdated();
  }

  async function setDefault(id: number) {
    await libraryApi.setDefaultFolder(id);
    onUpdated();
  }

  async function removeFolder(id: number) {
    await libraryApi.removeFolder(id);
    onUpdated();
  }
</script>

<div class="backdrop" role="presentation" onclick={onClose}>
  <div class="modal" role="dialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.key === 'Escape' && onClose()}>
    <div class="modal-head">
      <h2>Carpetas de la biblioteca</h2>
      <button class="close-btn" onclick={onClose} aria-label="Cerrar">✕</button>
    </div>

    <div class="modal-actions">
      <button class="btn-primary" onclick={() => pickFolder(true)}>
        Elegir carpeta por defecto
      </button>
      <button class="btn-secondary" onclick={() => pickFolder(false)}>
        + Agregar otra carpeta
      </button>
      <button class="btn-secondary" disabled={scanning} onclick={() => libraryApi.scan()}>
        {scanning ? 'Escaneando...' : 'Reescanear todo'}
      </button>
    </div>

    <div class="folder-list">
      {#if folders.length === 0}
        <div class="empty">
          No hay carpetas configuradas. Elige tu carpeta de música para comenzar el escaneo en segundo plano.
        </div>
      {:else}
        {#each folders as f (f.id)}
          <div class="folder-row">
            <div class="folder-info">
              <div class="folder-path" title={f.path}>{f.path}</div>
              {#if f.isDefault}
                <span class="badge-default">POR DEFECTO</span>
              {/if}
            </div>
            <div class="folder-btns">
              {#if !f.isDefault}
                <button class="mini-btn" onclick={() => setDefault(f.id)}>
                  Hacer predeterminada
                </button>
              {/if}
              <button class="mini-btn danger" onclick={() => removeFolder(f.id)}>
                Quitar
              </button>
            </div>
          </div>
        {/each}
      {/if}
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
    z-index: 80;
  }

  .modal {
    width: min(620px, 92vw);
    max-height: 78vh;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    display: flex;
    flex-direction: column;
  }

  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 18px;
    border-bottom: 1px solid var(--border);
  }

  .modal-head h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
  }

  .close-btn {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    color: var(--text-secondary);
  }

  .close-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .modal-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--border);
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

  .btn-primary:hover {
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

  .btn-secondary:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .folder-list {
    padding: 12px 18px 18px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .empty {
    padding: 24px;
    border: 1px dashed var(--border);
    color: var(--text-secondary);
    text-align: center;
  }

  .folder-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 12px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
  }

  .folder-info {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .folder-path {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .badge-default {
    flex-shrink: 0;
    padding: 2px 6px;
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.08em;
    background: var(--accent-dim);
    color: var(--accent);
    border: 1px solid var(--accent);
  }

  .folder-btns {
    display: flex;
    gap: 6px;
    flex-shrink: 0;
  }

  .mini-btn {
    height: 26px;
    padding: 0 10px;
    font-size: 11px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    color: var(--text-secondary);
  }

  .mini-btn:hover {
    color: var(--text-primary);
    border-color: var(--border-strong);
  }

  .mini-btn.danger:hover {
    border-color: var(--danger);
    color: var(--danger);
  }
</style>
