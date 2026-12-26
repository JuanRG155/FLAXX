<script lang="ts">
  import { onMount } from 'svelte';
  import { playerApi } from '../lib/playerApi';

  interface Props {
    active: boolean;
  }

  let { active }: Props = $props();
  let containerEl: HTMLDivElement | undefined = $state();

  function syncRect() {
    if (!containerEl || !active) {
      playerApi.setVideoRect(0, 0, 0, 0, false);
      return;
    }
    const r = containerEl.getBoundingClientRect();
    playerApi.setVideoRect(r.left, r.top, r.width, r.height, r.width > 4 && r.height > 4);
  }

  $effect(() => {
    active;
    containerEl;
    requestAnimationFrame(syncRect);
  });

  onMount(() => {
    if (!containerEl) return;
    const ro = new ResizeObserver(() => syncRect());
    ro.observe(containerEl);
    window.addEventListener('resize', syncRect);
    return () => {
      ro.disconnect();
      window.removeEventListener('resize', syncRect);
      playerApi.setVideoRect(0, 0, 0, 0, false);
    };
  });
</script>

<div class="video-stage" bind:this={containerEl}>
  <span class="video-hint">Renderizando video con libmpv</span>
</div>

<style>
  .video-stage {
    width: 100%;
    height: 100%;
    background: #000000;
    display: grid;
    place-items: center;
    position: relative;
  }

  .video-hint {
    font-size: 12px;
    color: var(--text-muted);
    letter-spacing: 0.04em;
  }
</style>
