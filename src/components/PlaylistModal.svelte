<script lang="ts">
  import { libraryApi } from '../lib/libraryApi';
  import type { PlaylistRow } from '../lib/types';

  interface Props {
    trackIds: number[];
    label: string;
    playlists: PlaylistRow[];
    onClose: () => void;
    onPlaylistsChanged: () => void;
  }

  let { trackIds, label, playlists, onClose, onPlaylistsChanged }: Props = $props();
  let newName = $state('');
  let feedback = $state('');

  async function addToPlaylist(playlistId: number, name: string) {
    await libraryApi.addTracksToPlaylist(playlistId, trackIds);
    onPlaylistsChanged();
    feedback = `Agregado a «${name}»`;
    setTimeout(() => onClose(), 450);
  }

  async function createAndAdd(e: SubmitEvent) {
    e.preventDefault();
    const trimmed = newName.trim();
    if (!trimmed) return;
    const pl = await libraryApi.createPlaylist(trimmed);
    await libraryApi.addTracksToPlaylist(pl.id, trackIds);
    onPlaylistsChanged();
    onClose();
  }
</script>

<div class="backdrop" role="presentation" onclick={onClose}>
  <div
    class="modal"
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.key === 'Escape' && onClose()}
  >
    <div class="modal-head">
      <div>
        <h2>Agregar a playlist</h2>
        <div class="track-sub" title={label}>{label}</div>
      </div>
      <button class="close-btn" onclick={onClose} aria-label="Cerrar">✕</button>
    </div>

    <form class="create-row" onsubmit={createAndAdd}>
      <input
        type="text"
        placeholder="Nueva playlist..."
        bind:value={newName}
      />
      <button class="btn-primary" type="submit">Crear y agregar</button>
    </form>

    {#if feedback}
      <div class="feedback">{feedback}</div>
    {/if}

    <div class="pl-list">
      {#if playlists.length === 0}
        <div class="empty">Aún no tienes playlists. Crea una arriba.</div>
      {:else}
        {#each playlists as pl (pl.id)}
          <button class="pl-item" onclick={() => addToPlaylist(pl.id, pl.name)}>
            <span class="pl-name">{pl.name}</span>
            <span class="pl-cnt">{pl.trackCount}</span>
          </button>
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
    width: min(440px, 92vw);
    max-height: 75vh;
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    display: flex;
    flex-direction: column;
  }

  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 16px;
    border-bottom: 1px solid var(--border);
    gap: 12px;
  }

  .modal-head h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }

  .track-sub {
    font-size: 11px;
    color: var(--text-secondary);
    margin-top: 2px;
    max-width: 320px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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

  .create-row {
    display: flex;
    gap: 8px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--border);
  }

  .create-row input {
    flex: 1;
    height: 32px;
    padding: 0 10px;
    background: var(--bg-base);
    border: 1px solid var(--border);
    color: var(--text-primary);
    font-size: 12px;
  }

  .create-row input:focus {
    border-color: var(--accent);
  }

  .btn-primary {
    height: 32px;
    padding: 0 12px;
    background: var(--accent-grad);
    color: var(--on-accent);
    font-size: 12px;
    font-weight: 600;
    flex-shrink: 0;
    transition: filter var(--ease-fast);
  }

  .btn-primary:hover {
    filter: brightness(1.12);
  }

  .feedback {
    padding: 8px 16px;
    background: var(--accent-dim);
    color: var(--accent);
    font-size: 12px;
    border-bottom: 1px solid var(--border);
  }

  .pl-list {
    padding: 8px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .empty {
    padding: 20px;
    text-align: center;
    color: var(--text-secondary);
    font-size: 12px;
  }

  .pl-item {
    height: 38px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    transition: background-color var(--ease-fast), border-color var(--ease-fast);
  }

  .pl-item:hover {
    background: var(--bg-hover);
    border-color: var(--accent);
  }

  .pl-name {
    font-size: 13px;
    color: var(--text-primary);
  }

  .pl-cnt {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-muted);
  }
</style>
