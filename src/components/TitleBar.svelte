<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';

  const appWindow = getCurrentWindow();
  let maximized = $state(false);

  onMount(() => {
    let unlisten: (() => void) | undefined;
    appWindow.isMaximized().then((v) => (maximized = v));
    appWindow.onResized(async () => {
      maximized = await appWindow.isMaximized();
    }).then((fn) => {
      unlisten = fn;
    });
    return () => unlisten?.();
  });
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <span class="brand-bar"></span>
    <span class="brand-name">FLAXX</span>
  </div>
  <div class="win-controls">
    <button
      class="win-btn"
      title="Minimizar"
      aria-label="Minimizar"
      onclick={() => appWindow.minimize()}
    >
      <svg width="10" height="10" viewBox="0 0 10 10"><rect x="1" y="5" width="8" height="1" fill="currentColor" /></svg>
    </button>
    <button
      class="win-btn"
      title={maximized ? 'Restaurar' : 'Maximizar'}
      aria-label={maximized ? 'Restaurar' : 'Maximizar'}
      onclick={() => appWindow.toggleMaximize()}
    >
      {#if maximized}
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1">
          <rect x="3" y="1.5" width="5.5" height="5.5" />
          <rect x="1.5" y="3" width="5.5" height="5.5" fill="var(--bg-base)" />
        </svg>
      {:else}
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1">
          <rect x="1.5" y="1.5" width="7" height="7" />
        </svg>
      {/if}
    </button>
    <button
      class="win-btn close"
      title="Cerrar"
      aria-label="Cerrar"
      onclick={() => appWindow.close()}
    >
      <svg width="10" height="10" viewBox="0 0 10 10" stroke="currentColor" stroke-width="1.2">
        <line x1="2" y1="2" x2="8" y2="8" />
        <line x1="8" y1="2" x2="2" y2="8" />
      </svg>
    </button>
  </div>
</header>

<style>
  .titlebar {
    height: 34px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--bg-base);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: 12px;
    height: 100%;
  }

  .brand-bar {
    width: 3px;
    height: 14px;
    background: var(--accent-grad);
  }

  .brand-name {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.16em;
    color: var(--text-primary);
  }

  .win-controls {
    display: flex;
    height: 100%;
  }

  .win-btn {
    width: 44px;
    height: 100%;
    display: grid;
    place-items: center;
    color: var(--text-secondary);
    transition: background-color var(--ease-fast), color var(--ease-fast);
  }

  .win-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .win-btn.close:hover {
    background: #c42b1c;
    color: #ffffff;
  }
</style>
