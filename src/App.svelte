<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { open } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import ConfirmDeleteModal from './components/ConfirmDeleteModal.svelte';
  import DownloadView from './components/DownloadView.svelte';
  import FolderModal from './components/FolderModal.svelte';
  import PlayerBar from './components/PlayerBar.svelte';
  import PlaylistModal from './components/PlaylistModal.svelte';
  import SetupModal from './components/SetupModal.svelte';
  import SettingsView from './components/SettingsView.svelte';
  import TitleBar from './components/TitleBar.svelte';
  import VideoStage from './components/VideoStage.svelte';
  import VirtualList from './components/VirtualList.svelte';
  import { formatTime, getExtension, thumbUrl } from './lib/format';
  import { downloadApi } from './lib/downloadApi';
  import { libraryApi } from './lib/libraryApi';
  import { MEDIA_EXTENSIONS, playerApi } from './lib/playerApi';
  import { settingsApi } from './lib/settingsApi';
  import {
    DEFAULT_SETTINGS,
    loadTheme,
    saveTheme,
    type ThemeSettings,
  } from './lib/theme';
  import type {
    FolderRow,
    PlaybackState,
    PlaylistRow,
    ProgressPayload,
    ScanComplete,
    ScanProgress,
    StatsUpdatedPayload,
    TrackRow,
  } from './lib/types';

  type Section =
    | 'all'
    | 'audio'
    | 'video'
    | 'favorites'
    | 'most_played'
    | 'playlist'
    | 'queue'
    | 'downloads'
    | 'settings'
    | 'video_stage';

  const appWindow = getCurrentWindow();
  const SETTING_SETUP_DONE = 'setup.deps.done';

  let ps = $state<PlaybackState>({
    current: null,
    queue: [],
    currentIndex: null,
    playing: false,
    paused: true,
    position: 0,
    duration: 0,
    volume: 85,
    muted: false,
    loopMode: 'off',
    shuffle: false,
    hasVideo: false,
    videoWidth: 0,
    videoHeight: 0,
    error: null,
  });

  let section = $state<Section>('all');
  // Todos los ajustes de apariencia viven en un único objeto persistido.
  let themeSettings = $state<ThemeSettings>({ ...DEFAULT_SETTINGS });
  let search = $state('');
  let tracks = $state<TrackRow[]>([]);
  let folders = $state<FolderRow[]>([]);
  let playlists = $state<PlaylistRow[]>([]);
  let selectedPlaylistId = $state<number | null>(null);

  let scanning = $state(false);
  let scanStatus = $state('');
  let showFoldersModal = $state(false);
  let picker = $state<{ ids: number[]; label: string } | null>(null);
  // Lista de dependencias faltantes detectadas al arrancar (si hay, se muestra
  // la ventana de configuración inicial).
  let setupDeps = $state<{ key: string; label: string }[] | null>(null);

  // Selección múltiple
  let selectedIds = $state<Set<number>>(new Set());
  // Petición de borrado pendiente de confirmación (individual o masiva).
  let deleteRequest = $state<{ ids: number[]; label: string } | null>(null);

  // Playlist inline creation & renaming
  let creatingPlaylist = $state(false);
  let newPlaylistName = $state('');
  let renamingPlaylistId = $state<number | null>(null);
  let renameValue = $state('');
  let confirmDeletePlaylistId = $state<number | null>(null);

  let fullscreen = $state(false);
  let showFullscreenControls = $state(true);
  let dragOver = $state(false);

  let clickTimer: ReturnType<typeof setTimeout> | undefined;
  let hideBarTimer: ReturnType<typeof setTimeout> | undefined;
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  let searchInputEl: HTMLInputElement | undefined = $state();
  let headerRenaming = $state(false);
  let headerRenameValue = $state('');

  const activePlaylist = $derived(
    playlists.find((p) => p.id === selectedPlaylistId) ?? null
  );

  const currentTrackRow = $derived(
    ps.current?.id ? tracks.find((t) => t.id === ps.current?.id) ?? null : null
  );

  let currentFavOverride = $state<Record<number, boolean>>({});
  const isCurrentFavorite = $derived.by(() => {
    const id = ps.current?.id;
    if (!id) return false;
    if (id in currentFavOverride) return currentFavOverride[id];
    return currentTrackRow?.isFavorite ?? false;
  });

  const videoHostVisible = $derived(
    section === 'video_stage' &&
      ps.hasVideo &&
      !dragOver &&
      !showFoldersModal &&
      !picker
  );

  const allSelected = $derived(
    tracks.length > 0 && tracks.every((t) => selectedIds.has(t.id))
  );
  const selectionCount = $derived(selectedIds.size);

  async function refreshLibrary() {
    selectedIds = new Set();
    if (section === 'playlist' && selectedPlaylistId !== null) {
      tracks = await libraryApi.getPlaylistTracks(selectedPlaylistId, search);
    } else if (
      section === 'all' ||
      section === 'audio' ||
      section === 'video' ||
      section === 'favorites' ||
      section === 'most_played'
    ) {
      tracks = await libraryApi.queryTracks(section, search);
    }
  }

  async function refreshFolders() {
    folders = await libraryApi.listFolders();
  }

  async function refreshPlaylists() {
    playlists = await libraryApi.listPlaylists();
  }

  function sectionTitle(): string {
    switch (section) {
      case 'audio':
        return 'Música';
      case 'video':
        return 'Videos';
      case 'favorites':
        return 'Favoritos';
      case 'most_played':
        return 'Más escuchadas';
      case 'playlist':
        return activePlaylist?.name ?? 'Playlist';
      case 'queue':
        return 'Cola actual';
      default:
        return 'Biblioteca';
    }
  }

  function switchSection(next: Section, playlistId?: number) {
    section = next;
    if (next === 'playlist' && playlistId !== undefined) {
      selectedPlaylistId = playlistId;
    }
    if (next !== 'queue' && next !== 'video_stage' && next !== 'downloads' && next !== 'settings') {
      refreshLibrary();
    }
  }

  async function handleThemeChange(settings: ThemeSettings) {
    themeSettings = settings;
    await saveTheme(settings);
  }

  // Enlace sutil a GitHub del autor; se abre en el navegador del sistema.
  function openAuthorGithub() {
    settingsApi.openUrl('https://github.com/adexcool155').catch(() => {});
  }

  function markSetupDone() {
    settingsApi.set(SETTING_SETUP_DONE, 'true').catch(() => {});
  }

  function handleSetupClose(completed: boolean) {
    if (completed) markSetupDone();
    setupDeps = null;
  }

  async function handleToggleFavorite(trackId: number, e?: Event) {
    e?.stopPropagation();
    const next = await libraryApi.toggleFavorite(trackId);
    currentFavOverride = { ...currentFavOverride, [trackId]: next };
    tracks = tracks.map((t) => (t.id === trackId ? { ...t, isFavorite: next } : t));
    if (section === 'favorites' && !next) {
      tracks = tracks.filter((t) => t.id !== trackId);
    }
  }

  function toggleSelect(id: number, e: Event) {
    e.stopPropagation();
    const next = new Set(selectedIds);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    selectedIds = next;
  }

  function toggleSelectAll(e: Event) {
    e.stopPropagation();
    selectedIds = allSelected ? new Set() : new Set(tracks.map((t) => t.id));
  }

  function clearSelection() {
    selectedIds = new Set();
  }

  function openBulkPicker() {
    if (selectedIds.size === 0) return;
    picker = { ids: [...selectedIds], label: `${selectedIds.size} elementos seleccionados` };
  }

  async function bulkSetFavorite(favorite: boolean) {
    if (selectedIds.size === 0) return;
    const ids = [...selectedIds];
    await libraryApi.setFavorites(ids, favorite);
    const idSet = new Set(ids);
    tracks = tracks.map((t) => (idSet.has(t.id) ? { ...t, isFavorite: favorite } : t));
    if (section === 'favorites' && !favorite) {
      tracks = tracks.filter((t) => !idSet.has(t.id));
    }
    if (section === 'favorites' && favorite) {
      refreshLibrary();
    }
    clearSelection();
  }

  function bulkDelete() {
    if (selectedIds.size === 0) return;
    const n = selectedIds.size;
    deleteRequest = {
      ids: [...selectedIds],
      label: `${n} elemento${n === 1 ? '' : 's'} seleccionado${n === 1 ? '' : 's'}`,
    };
  }

  function deleteTrack(trackId: number, e: Event) {
    e.stopPropagation();
    const track = tracks.find((t) => t.id === trackId);
    deleteRequest = { ids: [trackId], label: track ? track.title : 'este elemento' };
  }

  async function confirmDelete() {
    const req = deleteRequest;
    if (!req) return;
    const bulk = req.ids.length > 1;
    await libraryApi.deleteTracks(req.ids);
    const idSet = new Set(req.ids);
    tracks = tracks.filter((t) => !idSet.has(t.id));
    if (bulk) clearSelection();
    deleteRequest = null;
    refreshPlaylists();
  }

  async function submitNewPlaylist(e: SubmitEvent) {
    e.preventDefault();
    const name = newPlaylistName.trim();
    if (!name) return;
    const pl = await libraryApi.createPlaylist(name);
    newPlaylistName = '';
    creatingPlaylist = false;
    await refreshPlaylists();
    switchSection('playlist', pl.id);
  }

  async function submitRenamePlaylist(id: number) {
    const name = renameValue.trim();
    renamingPlaylistId = null;
    if (!name) return;
    await libraryApi.renamePlaylist(id, name);
    await refreshPlaylists();
  }

  async function movePlaylist(index: number, delta: number, e: Event) {
    e.stopPropagation();
    const target = index + delta;
    if (target < 0 || target >= playlists.length) return;
    const copy = [...playlists];
    const [moved] = copy.splice(index, 1);
    copy.splice(target, 0, moved);
    playlists = copy;
    await libraryApi.reorderPlaylists(copy.map((p) => p.id));
  }

  async function handleDeletePlaylist(id: number, e: Event) {
    e.stopPropagation();
    if (confirmDeletePlaylistId !== id) {
      confirmDeletePlaylistId = id;
      setTimeout(() => {
        if (confirmDeletePlaylistId === id) confirmDeletePlaylistId = null;
      }, 2500);
      return;
    }
    confirmDeletePlaylistId = null;
    await libraryApi.deletePlaylist(id);
    if (section === 'playlist' && selectedPlaylistId === id) {
      selectedPlaylistId = null;
      section = 'all';
      refreshLibrary();
    }
    await refreshPlaylists();
  }

  async function moveTrackInPlaylist(index: number, delta: number, e: Event) {
    e.stopPropagation();
    if (selectedPlaylistId === null) return;
    const target = index + delta;
    if (target < 0 || target >= tracks.length) return;
    const copy = [...tracks];
    const [moved] = copy.splice(index, 1);
    copy.splice(target, 0, moved);
    tracks = copy;
    await libraryApi.reorderPlaylistTracks(
      selectedPlaylistId,
      copy.map((t) => t.id)
    );
  }

  async function removeFromPlaylist(trackId: number, e: Event) {
    e.stopPropagation();
    if (selectedPlaylistId === null) return;
    await libraryApi.removeTrackFromPlaylist(selectedPlaylistId, trackId);
    tracks = tracks.filter((t) => t.id !== trackId);
    refreshPlaylists();
  }

  function bumpFullscreenControls() {
    if (!fullscreen) return;
    showFullscreenControls = true;
    clearTimeout(hideBarTimer);
    hideBarTimer = setTimeout(() => {
      if (fullscreen && ps.playing) {
        showFullscreenControls = false;
      }
    }, 2400);
  }

  async function setFullscreen(next: boolean) {
    fullscreen = next;
    await appWindow.setFullscreen(next);
    if (next) {
      if (ps.hasVideo) section = 'video_stage';
      bumpFullscreenControls();
    } else {
      clearTimeout(hideBarTimer);
      showFullscreenControls = true;
    }
  }

  async function openFilesDialog() {
    const selected = await open({
      multiple: true,
      title: 'Abrir archivos multimedia',
      filters: [
        { name: 'Audio y Video', extensions: MEDIA_EXTENSIONS },
        { name: 'Todos los archivos', extensions: ['*'] },
      ],
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    if (paths.length > 0) {
      await playerApi.loadFiles(paths, 0);
    }
  }

  function onSearchInput(e: Event) {
    search = (e.currentTarget as HTMLInputElement).value;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      refreshLibrary();
    }, 110);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'MediaPlayPause') {
      e.preventDefault();
      playerApi.mediaKey('play_pause');
      return;
    } else if (e.key === 'MediaPlay') {
      e.preventDefault();
      playerApi.mediaKey('play');
      return;
    } else if (e.key === 'MediaPause') {
      e.preventDefault();
      playerApi.mediaKey('pause');
      return;
    } else if (e.key === 'MediaStop') {
      e.preventDefault();
      playerApi.mediaKey('stop');
      return;
    } else if (e.key === 'MediaTrackNext') {
      e.preventDefault();
      playerApi.mediaKey('next');
      return;
    } else if (e.key === 'MediaTrackPrevious') {
      e.preventDefault();
      playerApi.mediaKey('prev');
      return;
    } else if (e.key === 'MediaFastForward') {
      e.preventDefault();
      playerApi.mediaKey('ff');
      return;
    } else if (e.key === 'MediaRewind') {
      e.preventDefault();
      playerApi.mediaKey('rw');
      return;
    }

    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      if (section === 'queue' || section === 'video_stage') {
        switchSection('all');
      }
      requestAnimationFrame(() => searchInputEl?.focus());
      return;
    }

    const target = e.target as HTMLElement | null;
    if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return;

    if (e.code === 'Space') {
      e.preventDefault();
      playerApi.togglePause();
    } else if (e.code === 'ArrowLeft') {
      e.preventDefault();
      playerApi.seekRelative(-10);
    } else if (e.code === 'ArrowRight') {
      e.preventDefault();
      playerApi.seekRelative(10);
    } else if (e.code === 'ArrowUp') {
      e.preventDefault();
      playerApi.setVolume(Math.min(100, ps.volume + 5));
    } else if (e.code === 'ArrowDown') {
      e.preventDefault();
      playerApi.setVolume(Math.max(0, ps.volume - 5));
    } else if (e.key === 'n' || e.key === 'N') {
      playerApi.next();
    } else if (e.key === 'p' || e.key === 'P') {
      playerApi.prev();
    } else if (e.key === 'm' || e.key === 'M') {
      playerApi.toggleMute();
    } else if (e.key === 's' || e.key === 'S') {
      playerApi.toggleShuffle();
    } else if (e.key === 'f' || e.key === 'F') {
      setFullscreen(!fullscreen);
    } else if (e.key === 'Escape') {
      if (picker) picker = null;
      else if (showFoldersModal) showFoldersModal = false;
      else if (headerRenaming) headerRenaming = false;
      else if (fullscreen) setFullscreen(false);
    }
  }

  onMount(() => {
    let mounted = true;
    loadTheme().then((settings) => {
      if (!mounted) return;
      themeSettings = settings;
    });
    playerApi.getState().then((s) => {
      if (!mounted) return;
      ps = s;
      if (s.hasVideo || s.current?.isVideo) {
        section = 'video_stage';
      }
    });
    refreshFolders();
    refreshPlaylists();
    refreshLibrary();
    libraryApi.isScanning().then((v) => {
      if (mounted) scanning = v;
    });

    // Verificación de dependencias en el arranque. Si ya están presentes se
    // registran y la app continúa con normalidad; si faltan, se abre la
    // ventana de configuración inicial. Solo se comprueba en el primer arranque.
    settingsApi.get(SETTING_SETUP_DONE).then(async (done) => {
      if (!mounted || done === 'true') return;
      const t = await downloadApi.checkTools();
      if (!mounted) return;
      const missing: { key: string; label: string }[] = [];
      if (!t.ytDlpPath) missing.push({ key: 'yt-dlp', label: 'yt-dlp' });
      if (!t.ffmpegPath) missing.push({ key: 'ffmpeg', label: 'ffmpeg' });
      if (!t.jsRuntime)
        missing.push({ key: 'js-runtime', label: 'Runtime de JavaScript (Deno)' });
      if (missing.length > 0) {
        setupDeps = missing;
      } else {
        markSetupDone();
      }
    });

    const unlisteners: Array<() => void> = [];

    listen<PlaybackState>('player:state', (e) => {
      const prevHasVideo = ps.hasVideo;
      const prevPath = ps.current?.path;
      ps = e.payload;
      if (ps.hasVideo && (!prevHasVideo || prevPath !== ps.current?.path)) {
        section = 'video_stage';
      } else if (!ps.hasVideo && section === 'video_stage') {
        section = 'all';
        refreshLibrary();
      }
    }).then((u) => unlisteners.push(u));

    listen<ProgressPayload>('player:progress', (e) => {
      ps.position = e.payload.position;
      if (e.payload.duration > 0) ps.duration = e.payload.duration;
    }).then((u) => unlisteners.push(u));

    listen<ScanProgress>('library:scan-progress', (e) => {
      scanning = true;
      scanStatus = `Escaneando (${e.payload.scanned})`;
    }).then((u) => unlisteners.push(u));

    listen<ScanComplete>('library:scan-complete', (e) => {
      scanning = false;
      scanStatus = `${e.payload.totalTracks} archivos`;
      refreshLibrary();
    }).then((u) => unlisteners.push(u));

    listen<StatsUpdatedPayload>('library:stats-updated', (e) => {
      tracks = tracks.map((t) =>
        t.path === e.payload.path ? { ...t, playCount: e.payload.playCount } : t
      );
      if (section === 'most_played') {
        refreshLibrary();
      }
    }).then((u) => unlisteners.push(u));

    listen('video:click', () => {
      clearTimeout(clickTimer);
      clickTimer = setTimeout(() => {
        playerApi.togglePause();
        bumpFullscreenControls();
      }, 210);
    }).then((u) => unlisteners.push(u));

    listen('video:dblclick', () => {
      clearTimeout(clickTimer);
      setFullscreen(!fullscreen);
    }).then((u) => unlisteners.push(u));

    listen('video:mousemove', () => {
      bumpFullscreenControls();
    }).then((u) => unlisteners.push(u));

    listen<number>('video:wheel', (e) => {
      const step = e.payload > 0 ? 5 : -5;
      playerApi.setVolume(Math.min(100, Math.max(0, ps.volume + step)));
    }).then((u) => unlisteners.push(u));

    appWindow
      .onDragDropEvent((event) => {
        if (event.payload.type === 'enter' || event.payload.type === 'over') {
          dragOver = true;
        } else if (event.payload.type === 'leave') {
          dragOver = false;
        } else if (event.payload.type === 'drop') {
          dragOver = false;
          const paths = event.payload.paths.filter((p) => {
            const ext = p.split('.').pop()?.toLowerCase() ?? '';
            return MEDIA_EXTENSIONS.includes(ext);
          });
          if (paths.length > 0) {
            playerApi.loadFiles(paths, 0);
          }
        }
      })
      .then((u) => unlisteners.push(u));

    return () => {
      mounted = false;
      clearTimeout(clickTimer);
      clearTimeout(hideBarTimer);
      clearTimeout(searchTimer);
      unlisteners.forEach((u) => u());
    };
  });
</script>

<svelte:window onkeydown={handleKeydown} onmousemove={bumpFullscreenControls} />

<div class={['shell', fullscreen && 'fullscreen']}>
  {#if !fullscreen}
    <TitleBar />
  {/if}

  <div class="workspace">
    {#if !fullscreen}
      <aside class="sidebar">
        <div class="sidebar-scroll">
          <div class="nav-group">
            <div class="nav-label">BIBLIOTECA</div>
            <button
              class={['nav-item', section === 'all' && 'active']}
              onclick={() => switchSection('all')}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                <rect x="3" y="3" width="7" height="7" />
                <rect x="14" y="3" width="7" height="7" />
                <rect x="3" y="14" width="7" height="7" />
                <rect x="14" y="14" width="7" height="7" />
              </svg>
              <span>Todo</span>
            </button>

            <button
              class={['nav-item', section === 'audio' && 'active']}
              onclick={() => switchSection('audio')}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                <path d="M9 18V5l12-2v13" />
                <rect x="5" y="16" width="4" height="4" />
                <rect x="17" y="14" width="4" height="4" />
              </svg>
              <span>Música</span>
            </button>

            <button
              class={['nav-item', section === 'video' && 'active']}
              onclick={() => switchSection('video')}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                <rect x="2" y="4" width="20" height="16" />
                <polygon points="10,8.5 16,12 10,15.5" fill="currentColor" stroke="none" />
              </svg>
              <span>Videos</span>
            </button>

            <button
              class={['nav-item', section === 'favorites' && 'active']}
              onclick={() => switchSection('favorites')}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                <polygon points="12 21.35 10.55 20.03 5.4 15.36 2 11.28 2 7.5 5 4.5 9 4.5 12 7.5 15 4.5 19 4.5 22 7.5 22 11.28 18.6 15.36 13.45 20.04 12 21.35" />
              </svg>
              <span>Favoritos</span>
            </button>

            <button
              class={['nav-item', section === 'most_played' && 'active']}
              onclick={() => switchSection('most_played')}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                <rect x="3" y="12" width="4" height="9" />
                <rect x="10" y="7" width="4" height="14" />
                <rect x="17" y="3" width="4" height="18" />
              </svg>
              <span>Más escuchadas</span>
            </button>
          </div>

          <div class="nav-group">
            <div class="nav-label">DESCARGAS</div>
            <button
              class={['nav-item', section === 'downloads' && 'active']}
              onclick={() => switchSection('downloads')}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                <path d="M12 3v12" />
                <path d="M7 10l5 5 5-5" />
                <path d="M5 21h14" />
              </svg>
              <span>Descargar de YouTube</span>
            </button>
          </div>

          <div class="nav-group">
            <div class="nav-label">REPRODUCCIÓN</div>
            <button
              class={['nav-item', section === 'queue' && 'active']}
              onclick={() => switchSection('queue')}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                <line x1="8" y1="6" x2="21" y2="6" />
                <line x1="8" y1="12" x2="21" y2="12" />
                <line x1="8" y1="18" x2="21" y2="18" />
                <rect x="3" y="5" width="2" height="2" fill="currentColor" stroke="none" />
                <rect x="3" y="11" width="2" height="2" fill="currentColor" stroke="none" />
                <rect x="3" y="17" width="2" height="2" fill="currentColor" stroke="none" />
              </svg>
              <span>Cola actual</span>
              {#if ps.queue.length > 0}
                <span class="count">{ps.queue.length}</span>
              {/if}
            </button>

            {#if ps.hasVideo}
              <button
                class={['nav-item', section === 'video_stage' && 'active']}
                onclick={() => switchSection('video_stage')}
              >
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                  <rect x="2" y="3" width="20" height="14" />
                  <line x1="8" y1="21" x2="16" y2="21" />
                  <line x1="12" y1="17" x2="12" y2="21" />
                </svg>
                <span>Ver video</span>
              </button>
            {/if}
          </div>

          <div class="nav-group">
            <div class="nav-label-row">
              <span class="nav-label">PLAYLISTS</span>
              <button
                class="nav-add-btn"
                title="Nueva playlist"
                onclick={() => {
                  creatingPlaylist = !creatingPlaylist;
                  newPlaylistName = '';
                }}
              >
                +
              </button>
            </div>

            {#if creatingPlaylist}
              <form class="inline-pl-form" onsubmit={submitNewPlaylist}>
                <input
                  type="text"
                  placeholder="Nombre..."
                  bind:value={newPlaylistName}
                  onkeydown={(e) => e.key === 'Escape' && (creatingPlaylist = false)}
                />
                <button type="submit" class="inline-ok">OK</button>
              </form>
            {/if}

            {#each playlists as pl, pi (pl.id)}
              <div
                class={['pl-nav-row', section === 'playlist' && selectedPlaylistId === pl.id && 'active']}
              >
                {#if renamingPlaylistId === pl.id}
                  <form
                    class="inline-pl-form"
                    onsubmit={(e) => {
                      e.preventDefault();
                      submitRenamePlaylist(pl.id);
                    }}
                  >
                    <input
                      type="text"
                      bind:value={renameValue}
                      onkeydown={(e) => e.key === 'Escape' && (renamingPlaylistId = null)}
                      onblur={() => submitRenamePlaylist(pl.id)}
                    />
                  </form>
                {:else}
                  <button
                    class="pl-select-btn"
                    onclick={() => switchSection('playlist', pl.id)}
                  >
                    <span class="pl-title">{pl.name}</span>
                    <span class="count">{pl.trackCount}</span>
                  </button>
                  <div class="pl-hover-actions">
                    <button
                      class="tiny-btn"
                      title="Subir"
                      disabled={pi === 0}
                      onclick={(e) => movePlaylist(pi, -1, e)}
                    >
                      ↑
                    </button>
                    <button
                      class="tiny-btn"
                      title="Bajar"
                      disabled={pi === playlists.length - 1}
                      onclick={(e) => movePlaylist(pi, 1, e)}
                    >
                      ↓
                    </button>
                    <button
                      class="tiny-btn"
                      title="Renombrar"
                      onclick={(e) => {
                        e.stopPropagation();
                        renamingPlaylistId = pl.id;
                        renameValue = pl.name;
                      }}
                    >
                      ✎
                    </button>
                    <button
                      class={['tiny-btn', confirmDeletePlaylistId === pl.id && 'danger-confirm']}
                      title={confirmDeletePlaylistId === pl.id ? 'Clic otra vez para borrar' : 'Borrar'}
                      onclick={(e) => handleDeletePlaylist(pl.id, e)}
                    >
                      {confirmDeletePlaylistId === pl.id ? '?' : '✕'}
                    </button>
                  </div>
                {/if}
              </div>
            {/each}
          </div>

          <div class="nav-group">
            <div class="nav-label">GESTIÓN</div>
            <button
              class="action-btn"
              onclick={() => {
                refreshFolders();
                showFoldersModal = true;
              }}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z" />
              </svg>
              <span>Carpetas ({folders.length})</span>
            </button>
            <button class="action-btn" onclick={openFilesDialog}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                <path d="M12 5v14M5 12h14" />
              </svg>
              <span>Abrir archivos</span>
            </button>
          </div>

          <div class="nav-group">
            <div class="nav-label">AJUSTES</div>
            <button
              class={['nav-item', section === 'settings' && 'active']}
              onclick={() => switchSection('settings')}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                <path d="M12 2a10 10 0 0 0 0 20c1.1 0 2-.9 2-2 0-.5-.2-1-.5-1.3-.3-.4-.5-.8-.5-1.2 0-1.1.9-2 2-2h2.5A5.5 5.5 0 0 0 23 10c0-4.4-4.9-8-11-8z" />
                <circle cx="6.5" cy="11.5" r="1.2" fill="currentColor" stroke="none" />
                <circle cx="9.5" cy="7.5" r="1.2" fill="currentColor" stroke="none" />
                <circle cx="14.5" cy="7.5" r="1.2" fill="currentColor" stroke="none" />
                <circle cx="17.5" cy="11.5" r="1.2" fill="currentColor" stroke="none" />
              </svg>
              <span>Apariencia</span>
            </button>
          </div>
        </div>

        <div class="sidebar-footer">
          <div class={['scan-pill', scanning && 'active']}>
            {#if scanning}
              <span class="pulse"></span>
              <span>{scanStatus || 'Escaneando...'}</span>
            {:else}
              <span>{scanStatus || `${tracks.length} elementos`}</span>
            {/if}
          </div>
          <button
            class="credit"
            type="button"
            title="Abrir GitHub de Adexcool155"
            onclick={openAuthorGithub}
          >
            Code by Adexcool155
          </button>
        </div>
      </aside>
    {/if}

    <main class="main-area">
      {#if ps.error}
        <div class="error-banner">{ps.error}</div>
      {/if}

      {#if section === 'video_stage' && ps.hasVideo}
        <VideoStage active={videoHostVisible} />
      {:else if section === 'downloads'}
        <DownloadView />
      {:else if section === 'settings'}
        <SettingsView settings={themeSettings} onChange={handleThemeChange} />
      {:else if section === 'queue'}
        <div class="content-view">
          <div class="view-header">
            <div>
              <h1>Cola actual</h1>
              <p class="subtitle">{ps.queue.length} elementos en cola</p>
            </div>
            <div class="header-actions">
              <button class="btn-primary" onclick={openFilesDialog}>Abrir archivos</button>
            </div>
          </div>

          {#if ps.queue.length === 0}
            <div class="empty-state">
              <div class="empty-box">
                <div class="empty-title">Cola vacía</div>
                <div class="empty-desc">
                  Reproduce canciones o videos desde tu biblioteca, o arrastra archivos aquí.
                </div>
              </div>
            </div>
          {:else}
            <div class="table-head queue-cols">
              <span>#</span>
              <span>TÍTULO</span>
              <span>FORMATO</span>
              <span class="right">DURACIÓN</span>
            </div>
            <VirtualList items={ps.queue} rowHeight={50}>
              {#snippet row(item, i)}
                <div
                  class={['track-row queue-cols', ps.currentIndex === i && 'active']}
                  role="button"
                  tabindex="0"
                  onclick={() => playerApi.playIndex(i)}
                  onkeydown={(e) => e.key === 'Enter' && playerApi.playIndex(i)}
                >
                  <span class="col-idx">
                    {#if ps.currentIndex === i && ps.playing}
                      <span class="eq-bars" aria-hidden="true">
                        <span></span><span></span><span></span>
                      </span>
                    {:else}
                      {i + 1}
                    {/if}
                  </span>
                  <span class="col-main">
                    <span class="thumb-mini">
                      {#if thumbUrl(item.thumbKey)}
                        <img src={thumbUrl(item.thumbKey)} alt="" loading="lazy" />
                      {:else}
                        <span>{item.isVideo ? 'VID' : 'AUD'}</span>
                      {/if}
                    </span>
                    <span class="text-stack">
                      <span class="row-title">{item.title}</span>
                      <span class="row-sub">{item.artist ?? item.path}</span>
                    </span>
                  </span>
                  <span class="col-fmt">{getExtension(item.path)}</span>
                  <span class="col-dur">{item.duration ? formatTime(item.duration) : '--:--'}</span>
                </div>
              {/snippet}
            </VirtualList>
          {/if}
        </div>
      {:else}
        <div class="content-view">
          <div class="view-header">
            <div class="header-title-wrap">
              {#if section === 'playlist' && headerRenaming && activePlaylist}
                <form
                  class="header-rename-form"
                  onsubmit={async (e) => {
                    e.preventDefault();
                    const v = headerRenameValue.trim();
                    headerRenaming = false;
                    if (v) {
                      await libraryApi.renamePlaylist(activePlaylist.id, v);
                      await refreshPlaylists();
                    }
                  }}
                >
                  <input
                    type="text"
                    bind:value={headerRenameValue}
                    onkeydown={(e) => e.key === 'Escape' && (headerRenaming = false)}
                  />
                  <button class="btn-primary" type="submit">Guardar</button>
                </form>
              {:else}
                <div class="title-line">
                  <h1>{sectionTitle()}</h1>
                  {#if section === 'playlist' && activePlaylist}
                    <button
                      class="btn-ghost-sm"
                      title="Renombrar playlist"
                      onclick={() => {
                        headerRenameValue = activePlaylist.name;
                        headerRenaming = true;
                      }}
                    >
                      Renombrar
                    </button>
                  {/if}
                </div>
              {/if}
              <p class="subtitle">
                {tracks.length} {tracks.length === 1 ? 'elemento' : 'elementos'}
                {section === 'most_played' ? ' · cuenta al superar el 50%' : ''}
                {scanning ? ' · escaneando...' : ''}
              </p>
            </div>
            <div class="header-actions">
              <div class="search-box">
                <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <circle cx="11" cy="11" r="8" />
                  <line x1="21" y1="21" x2="16.65" y2="16.65" />
                </svg>
                <input
                  bind:this={searchInputEl}
                  type="text"
                  placeholder="Buscar (Ctrl+F)..."
                  value={search}
                  oninput={onSearchInput}
                />
                {#if search}
                  <button
                    class="clear-search"
                    onclick={() => {
                      search = '';
                      refreshLibrary();
                    }}
                  >
                    ✕
                  </button>
                {/if}
              </div>

              <button
                class={['btn-secondary', 'reload-btn', scanning && 'spinning']}
                title="Volver a escanear las carpetas y actualizar la biblioteca"
                disabled={scanning}
                onclick={() => libraryApi.scan()}
              >
                <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <polyline points="23 4 23 10 17 10" />
                  <polyline points="1 20 1 14 7 14" />
                  <path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15" />
                </svg>
                Recargar
              </button>

              {#if tracks.length > 0}
                <button class="btn-secondary" onclick={() => libraryApi.shuffleTracks(tracks)}>
                  Aleatorio
                </button>
                <button class="btn-primary" onclick={() => libraryApi.playTracks(tracks, 0)}>
                  Reproducir todo
                </button>
              {/if}

              {#if section !== 'playlist'}
                <button
                  class="btn-secondary"
                  onclick={() => {
                    refreshFolders();
                    showFoldersModal = true;
                  }}
                >
                  Carpetas
                </button>
              {/if}
            </div>
          </div>

          {#if tracks.length === 0}
            <div class="empty-state">
              <div class="empty-box">
                <div class="empty-title">
                  {search
                    ? 'Sin coincidencias'
                    : section === 'favorites'
                      ? 'Sin favoritos aún'
                      : section === 'most_played'
                        ? 'Sin estadísticas aún'
                        : section === 'playlist'
                          ? 'Playlist vacía'
                          : 'Tu biblioteca está vacía'}
                </div>
                <div class="empty-desc">
                  {#if search}
                    Prueba con otro término de búsqueda.
                  {:else if section === 'favorites'}
                    Marca canciones o videos con el corazón para verlos aquí.
                  {:else if section === 'most_played'}
                    Las pistas aparecen aquí cuando escuchas más del 50% de su duración.
                  {:else if section === 'playlist'}
                    Usa el botón «+» en cualquier canción o video de tu biblioteca para agregarlo.
                  {:else}
                    Elige tu carpeta de música por defecto o agrega carpetas para escanear subcarpetas.
                  {/if}
                </div>
                {#if !search && section === 'all'}
                  <button
                    class="btn-primary"
                    onclick={() => {
                      refreshFolders();
                      showFoldersModal = true;
                    }}
                  >
                    Configurar carpetas
                  </button>
                {/if}
              </div>
            </div>
          {:else}
            {#if selectionCount > 0}
              <div class="bulk-bar">
                <span class="bulk-count">{selectionCount} seleccionado{selectionCount === 1 ? '' : 's'}</span>
                <div class="bulk-actions">
                  <button
                    class="btn-ghost-sm"
                    onclick={() =>
                      libraryApi.playTracks(
                        tracks.filter((t) => selectedIds.has(t.id)),
                        0
                      )}
                  >
                    Reproducir
                  </button>
                  <button class="btn-ghost-sm" onclick={openBulkPicker}>+ Playlist</button>
                  <button class="btn-ghost-sm" onclick={() => bulkSetFavorite(true)}>♥ Favoritos</button>
                  <button class="btn-ghost-sm" onclick={() => bulkSetFavorite(false)}>♡ Quitar fav.</button>
                  <button
                    class={['btn-ghost-sm', 'danger']}
                    onclick={bulkDelete}
                  >
                    Eliminar
                  </button>
                  <button class="btn-ghost-sm" onclick={clearSelection}>Deseleccionar</button>
                </div>
              </div>
            {/if}
            <div class="table-head lib-cols">
              <span class="col-check">
                <input
                  type="checkbox"
                  checked={allSelected}
                  onchange={toggleSelectAll}
                  onclick={(e) => e.stopPropagation()}
                  aria-label="Seleccionar todo"
                />
              </span>
              <span>#</span>
              <span>TÍTULO</span>
              <span>ARTISTA</span>
              <span>{section === 'most_played' ? 'REPRODS.' : 'ÁLBUM'}</span>
              <span>ACCIONES</span>
              <span class="right">DURACIÓN</span>
            </div>
            <VirtualList items={tracks} rowHeight={52}>
              {#snippet row(track, i)}
                <div
                  class={[
                    'track-row lib-cols',
                    ps.current?.path === track.path && 'active',
                    selectedIds.has(track.id) && 'selected',
                  ]}
                  role="button"
                  tabindex="0"
                  onclick={() => libraryApi.playTracks(tracks, i)}
                  onkeydown={(e) => e.key === 'Enter' && libraryApi.playTracks(tracks, i)}
                >
                  <span class="col-check">
                    <input
                      type="checkbox"
                      checked={selectedIds.has(track.id)}
                      onchange={(e) => toggleSelect(track.id, e)}
                      onclick={(e) => e.stopPropagation()}
                      aria-label="Seleccionar"
                    />
                  </span>
                  <span class="col-idx">
                    {#if ps.current?.path === track.path && ps.playing}
                      <span class="eq-bars" aria-hidden="true">
                        <span></span><span></span><span></span>
                      </span>
                    {:else}
                      {i + 1}
                    {/if}
                  </span>
                  <span class="col-main">
                    <span class="thumb-mini">
                      {#if thumbUrl(track.thumbKey)}
                        <img src={thumbUrl(track.thumbKey)} alt="" loading="lazy" />
                      {:else}
                        <span>{track.isVideo ? 'VID' : '♪'}</span>
                      {/if}
                    </span>
                    <span class="text-stack">
                      <span class="row-title">{track.title}</span>
                      <span class="row-sub">{getExtension(track.path)}</span>
                    </span>
                  </span>
                  <span class="col-cell">{track.artist || '—'}</span>
                  <span class="col-cell">
                    {#if section === 'most_played'}
                      <span class="plays-badge">{track.playCount} reprod.</span>
                    {:else}
                      {track.album || '—'}
                    {/if}
                  </span>
                  <span class="col-actions">
                    <button
                      class={['row-act-btn', track.isFavorite && 'fav-active']}
                      title={track.isFavorite ? 'Quitar de favoritos' : 'Marcar favorito'}
                      onclick={(e) => handleToggleFavorite(track.id, e)}
                    >
                      <svg width="13" height="13" viewBox="0 0 24 24" fill={track.isFavorite ? 'currentColor' : 'none'} stroke="currentColor" stroke-width="1.8">
                        <polygon points="12 21.35 10.55 20.03 5.4 15.36 2 11.28 2 7.5 5 4.5 9 4.5 12 7.5 15 4.5 19 4.5 22 7.5 22 11.28 18.6 15.36 13.45 20.04 12 21.35" />
                      </svg>
                    </button>

                    {#if section === 'playlist'}
                      <button
                        class="row-act-btn"
                        title="Subir en playlist"
                        disabled={i === 0}
                        onclick={(e) => moveTrackInPlaylist(i, -1, e)}
                      >
                        ↑
                      </button>
                      <button
                        class="row-act-btn"
                        title="Bajar en playlist"
                        disabled={i === tracks.length - 1}
                        onclick={(e) => moveTrackInPlaylist(i, 1, e)}
                      >
                        ↓
                      </button>
                      <button
                        class="row-act-btn danger"
                        title="Quitar de la playlist"
                        onclick={(e) => removeFromPlaylist(track.id, e)}
                      >
                        ✕
                      </button>
                    {:else}
                      <button
                        class="row-act-btn"
                        title="Agregar a playlist"
                        onclick={(e) => {
                          e.stopPropagation();
                          picker = { ids: [track.id], label: track.title };
                        }}
                      >
                        +
                      </button>
                      <button
                        class={['row-act-btn', 'danger']}
                        title="Eliminar de la biblioteca y del dispositivo"
                        onclick={(e) => deleteTrack(track.id, e)}
                      >
                        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
                          <polyline points="3 6 5 6 21 6" />
                          <path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6" />
                          <path d="M10 11v6M14 11v6" />
                          <path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2" />
                        </svg>
                      </button>
                    {/if}
                  </span>
                  <span class="col-dur">{track.duration > 0 ? formatTime(track.duration) : '--:--'}</span>
                </div>
              {/snippet}
            </VirtualList>
          {/if}
        </div>
      {/if}

      {#if dragOver}
        <div class="drop-overlay">
          <div class="drop-box">Suelta para reproducir en FLAXX</div>
        </div>
      {/if}
    </main>
  </div>

  {#if !fullscreen || showFullscreenControls}
    <PlayerBar
      state={ps}
      {fullscreen}
      currentFavorite={isCurrentFavorite}
      onToggleFullscreen={() => setFullscreen(!fullscreen)}
      onFocusVideo={() => (section = 'video_stage')}
      onToggleFavorite={(id) => handleToggleFavorite(id)}
    />
  {/if}

  {#if showFoldersModal}
    <FolderModal
      {folders}
      {scanning}
      onClose={() => (showFoldersModal = false)}
      onUpdated={() => {
        refreshFolders();
        refreshLibrary();
      }}
    />
  {/if}

  {#if picker}
    <PlaylistModal
      trackIds={picker.ids}
      label={picker.label}
      {playlists}
      onClose={() => (picker = null)}
      onPlaylistsChanged={() => {
        refreshPlaylists();
      }}
    />
  {/if}

  {#if deleteRequest}
    <ConfirmDeleteModal
      title="Eliminar contenido"
      message={deleteRequest.ids.length > 1
        ? `Se eliminarán permanentemente ${deleteRequest.ids.length} elementos y sus archivos del dispositivo.`
        : `Se eliminará permanentemente "${deleteRequest.label}" y su archivo del dispositivo.`}
      confirmLabel={deleteRequest.ids.length > 1
        ? `Eliminar ${deleteRequest.ids.length} elementos`
        : 'Eliminar'}
      onConfirm={confirmDelete}
      onClose={() => (deleteRequest = null)}
    />
  {/if}

  {#if setupDeps}
    <SetupModal deps={setupDeps} onClose={handleSetupClose} />
  {/if}
</div>

<style>
  .shell {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg-base);
  }

  .workspace {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .sidebar {
    width: 234px;
    background: var(--bg-elevated);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    padding: 12px 10px;
    flex-shrink: 0;
  }

  .sidebar-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .nav-group {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .nav-label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 8px 4px;
  }

  .nav-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.12em;
    color: var(--text-muted);
    padding: 0 8px 4px;
  }

  .nav-label-row .nav-label {
    padding: 0;
  }

  .nav-add-btn {
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    color: var(--text-secondary);
    border: 1px solid var(--border);
    font-size: 13px;
    line-height: 1;
  }

  .nav-add-btn:hover {
    border-color: var(--accent);
    color: var(--accent);
  }

  .inline-pl-form {
    display: flex;
    gap: 4px;
    padding: 4px 2px;
  }

  .inline-pl-form input {
    flex: 1;
    min-width: 0;
    height: 26px;
    padding: 0 8px;
    background: var(--bg-base);
    border: 1px solid var(--accent);
    font-size: 12px;
  }

  .inline-ok {
    height: 26px;
    padding: 0 8px;
    background: var(--accent-grad);
    color: var(--on-accent);
    font-size: 11px;
    font-weight: 700;
  }

  .nav-item,
  .action-btn {
    height: 32px;
    padding: 0 10px;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    color: var(--text-secondary);
    border-left: 2px solid transparent;
    transition: background-color var(--ease-fast), color var(--ease-fast), border-color var(--ease-fast);
  }

  .nav-item:hover,
  .action-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .nav-item.active {
    background: var(--bg-active);
    color: var(--text-primary);
    border-left-color: var(--accent);
  }

  .pl-nav-row {
    display: flex;
    align-items: center;
    height: 30px;
    border-left: 2px solid transparent;
    padding-right: 4px;
    transition: background-color var(--ease-fast);
  }

  .pl-nav-row:hover {
    background: var(--bg-hover);
  }

  .pl-nav-row.active {
    background: var(--bg-active);
    border-left-color: var(--accent);
  }

  .pl-select-btn {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 8px 0 10px;
    display: flex;
    align-items: center;
    gap: 6px;
    text-align: left;
    color: var(--text-secondary);
  }

  .pl-nav-row.active .pl-select-btn,
  .pl-nav-row:hover .pl-select-btn {
    color: var(--text-primary);
  }

  .pl-title {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 12.5px;
  }

  .pl-hover-actions {
    display: none;
    align-items: center;
    gap: 2px;
  }

  .pl-nav-row:hover .pl-hover-actions {
    display: flex;
  }

  .pl-nav-row:hover .count {
    display: none;
  }

  .tiny-btn {
    width: 18px;
    height: 20px;
    display: grid;
    place-items: center;
    font-size: 10px;
    color: var(--text-secondary);
  }

  .tiny-btn:hover:not(:disabled) {
    background: var(--bg-surface);
    color: var(--text-primary);
  }

  .tiny-btn:disabled {
    opacity: 0.3;
    cursor: default;
  }

  .tiny-btn.danger-confirm {
    background: var(--danger);
    color: #fff;
  }

  .count {
    margin-left: auto;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-muted);
  }

  .sidebar-footer {
    padding: 10px 8px 2px;
    border-top: 1px solid var(--border);
  }

  .scan-pill {
    display: flex;
    align-items: center;
    gap: 6px;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 0.05em;
    color: var(--text-muted);
  }

  .scan-pill.active {
    color: var(--accent);
  }

  .credit {
    display: block;
    width: 100%;
    margin-top: 6px;
    padding: 0;
    background: none;
    border: none;
    font-family: var(--font-mono);
    font-size: 10px;
    letter-spacing: 0.04em;
    text-align: left;
    color: var(--text-muted);
    opacity: 0.6;
    cursor: pointer;
    transition: color 0.15s ease, opacity 0.15s ease;
  }

  .credit:hover {
    color: var(--accent);
    opacity: 1;
  }

  .pulse {
    width: 6px;
    height: 6px;
    background: var(--accent-grad);
    animation: blink 1s infinite ease-in-out;
  }

  @keyframes blink {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.25; }
  }

  .main-area {
    flex: 1;
    min-width: 0;
    min-height: 0;
    position: relative;
    display: flex;
    flex-direction: column;
    background: var(--bg-base);
  }

  .error-banner {
    background: rgba(248, 113, 113, 0.12);
    border-bottom: 1px solid var(--danger);
    color: var(--danger);
    padding: 8px 16px;
    font-size: 12px;
  }

  .content-view {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 18px 22px 0;
    animation: viewEnter 160ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .header-title-wrap {
    min-width: 0;
  }

  .title-line {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .btn-ghost-sm {
    height: 24px;
    padding: 0 8px;
    font-size: 11px;
    color: var(--text-secondary);
    border: 1px solid var(--border);
    transition: border-color var(--ease-fast), color var(--ease-fast);
  }

  .btn-ghost-sm:hover {
    border-color: var(--accent);
    color: var(--accent);
  }

  .header-rename-form {
    display: flex;
    gap: 6px;
    align-items: center;
  }

  .header-rename-form input {
    height: 30px;
    padding: 0 10px;
    background: var(--bg-elevated);
    border: 1px solid var(--accent);
    font-size: 14px;
    font-weight: 600;
  }

  .view-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding-bottom: 14px;
    border-bottom: 1px solid var(--border);
  }

  h1 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.01em;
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

  .search-box {
    height: 32px;
    width: 240px;
    padding: 0 10px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text-muted);
    transition: border-color var(--ease-fast);
  }

  .search-box:focus-within {
    border-color: var(--accent);
    color: var(--text-primary);
  }

  .search-box input {
    flex: 1;
    min-width: 0;
    background: transparent;
    border: none;
    color: var(--text-primary);
    font-size: 12px;
  }

  .search-box input::placeholder {
    color: var(--text-muted);
  }

  .clear-search {
    color: var(--text-muted);
    font-size: 11px;
  }

  .clear-search:hover {
    color: var(--text-primary);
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
    transition: border-color var(--ease-fast), background-color var(--ease-fast);
  }

  .btn-secondary:hover {
    border-color: var(--accent);
    background: var(--bg-hover);
  }

  .reload-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .reload-btn:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .reload-btn.spinning svg {
    animation: spin 900ms linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .empty-state {
    flex: 1;
    display: grid;
    place-items: center;
  }

  .empty-box {
    max-width: 420px;
    padding: 32px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 12px;
  }

  .empty-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .empty-desc {
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.5;
  }

  .table-head,
  .track-row {
    width: 100%;
    display: grid;
    align-items: center;
    gap: 10px;
    padding: 0 10px;
    text-align: left;
  }

  .lib-cols {
    grid-template-columns: 28px 34px minmax(180px, 2fr) minmax(100px, 1fr) minmax(100px, 1fr) 118px 66px;
  }

  .col-check {
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .col-check input {
    width: 14px;
    height: 14px;
    cursor: pointer;
    accent-color: var(--accent);
  }

  .bulk-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 10px;
    margin-bottom: 6px;
    background: var(--accent-dim);
    border: 1px solid var(--accent);
    flex-shrink: 0;
  }

  .bulk-count {
    font-size: 12px;
    font-weight: 600;
    color: var(--accent);
  }

  .bulk-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .btn-ghost-sm.danger {
    color: var(--danger);
    border-color: rgba(248, 113, 113, 0.4);
  }

  .btn-ghost-sm.danger:hover {
    border-color: var(--danger);
    color: var(--danger);
  }

  .track-row.selected {
    background: var(--accent-dim);
  }

  .queue-cols {
    grid-template-columns: 34px 1fr 76px 66px;
  }

  .table-head {
    height: 32px;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.1em;
    color: var(--text-muted);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .table-head .right {
    text-align: right;
  }

  .track-row {
    height: 52px;
    cursor: pointer;
    border-bottom: 1px solid var(--border);
    transition: background-color var(--ease-fast);
  }

  .track-row:hover {
    background: var(--bg-hover);
  }

  .track-row.active {
    background: var(--accent-dim);
  }

  .col-idx {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-muted);
    display: flex;
    justify-content: center;
  }

  .eq-bars {
    display: inline-flex;
    align-items: flex-end;
    gap: 2px;
    height: 12px;
  }

  .eq-bars span {
    width: 2px;
    height: 12px;
    background: var(--accent-grad);
    transform-origin: bottom;
    animation: eqBar 750ms ease-in-out infinite;
  }

  .eq-bars span:nth-child(2) {
    animation-delay: 180ms;
  }

  .eq-bars span:nth-child(3) {
    animation-delay: 360ms;
  }

  .col-main {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .thumb-mini {
    width: 36px;
    height: 36px;
    flex-shrink: 0;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    display: grid;
    place-items: center;
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--text-muted);
    overflow: hidden;
  }

  .thumb-mini img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .text-stack {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .row-title {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .track-row.active .row-title {
    color: var(--accent);
  }

  .row-sub {
    font-size: 11px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .col-cell {
    font-size: 12px;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .plays-badge {
    display: inline-block;
    padding: 2px 6px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--accent);
  }

  .col-actions {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: 4px;
  }

  .row-act-btn {
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    color: var(--text-muted);
    border: 1px solid transparent;
    font-size: 12px;
    transition: color var(--ease-fast), background-color var(--ease-fast), border-color var(--ease-fast);
  }

  .row-act-btn:hover:not(:disabled) {
    background: var(--bg-surface);
    border-color: var(--border-strong);
    color: var(--text-primary);
  }

  .row-act-btn:disabled {
    opacity: 0.25;
    cursor: default;
  }

  .row-act-btn.fav-active {
    color: var(--accent);
  }

  .row-act-btn.danger:hover {
    color: var(--danger);
    border-color: var(--danger);
  }

  .col-fmt,
  .col-dur {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-secondary);
  }

  .col-dur {
    text-align: right;
  }

  .drop-overlay {
    position: absolute;
    inset: 0;
    background: var(--overlay);
    border: 2px dashed var(--accent);
    display: grid;
    place-items: center;
    z-index: 40;
  }

  .drop-box {
    padding: 20px 32px;
    background: var(--bg-elevated);
    border: 1px solid var(--accent);
    font-size: 14px;
    font-weight: 600;
    color: var(--accent);
  }
</style>
