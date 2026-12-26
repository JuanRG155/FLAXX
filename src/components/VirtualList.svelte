<script lang="ts" generics="T">
  import type { Snippet } from 'svelte';
  import { onMount } from 'svelte';

  interface Props {
    items: T[];
    rowHeight: number;
    overscan?: number;
    row: Snippet<[T, number]>;
  }

  let { items, rowHeight, overscan = 8, row }: Props = $props();

  let viewportEl: HTMLDivElement | undefined = $state();
  let scrollTop = $state(0);
  let viewportHeight = $state(500);

  const totalHeight = $derived(items.length * rowHeight);
  const startIndex = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - overscan));
  const visibleCount = $derived(Math.ceil(viewportHeight / rowHeight) + overscan * 2);
  const endIndex = $derived(Math.min(items.length, startIndex + visibleCount));
  const visibleItems = $derived(items.slice(startIndex, endIndex));
  const offsetY = $derived(startIndex * rowHeight);

  function onScroll() {
    if (viewportEl) {
      scrollTop = viewportEl.scrollTop;
    }
  }

  $effect(() => {
    // Clamp scrollTop when filtered list shrinks
    if (viewportEl && scrollTop > Math.max(0, totalHeight - viewportHeight)) {
      viewportEl.scrollTop = Math.max(0, totalHeight - viewportHeight);
      scrollTop = viewportEl.scrollTop;
    }
  });

  onMount(() => {
    if (!viewportEl) return;
    viewportHeight = viewportEl.clientHeight || 500;
    const ro = new ResizeObserver(() => {
      if (viewportEl) {
        viewportHeight = viewportEl.clientHeight || 500;
      }
    });
    ro.observe(viewportEl);
    return () => ro.disconnect();
  });
</script>

<div class="vlist-viewport" bind:this={viewportEl} onscroll={onScroll}>
  <div class="vlist-spacer" style="height: {totalHeight}px;">
    <div class="vlist-window" style="transform: translate3d(0, {offsetY}px, 0);">
      {#each visibleItems as item, localIdx (startIndex + localIdx)}
        {@render row(item, startIndex + localIdx)}
      {/each}
    </div>
  </div>
</div>

<style>
  .vlist-viewport {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    position: relative;
  }

  .vlist-spacer {
    position: relative;
    width: 100%;
  }

  .vlist-window {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    will-change: transform;
  }
</style>
