import { invoke } from '@tauri-apps/api/core';
import type { FolderRow, PlaylistRow, QueueItem, TrackRow } from './types';

export const libraryApi = {
  listFolders: () => invoke<FolderRow[]>('library_list_folders'),
  addFolder: (path: string, isDefault: boolean) =>
    invoke<FolderRow>('library_add_folder', { path, isDefault }),
  setDefaultFolder: (id: number) => invoke<void>('library_set_default_folder', { id }),
  removeFolder: (id: number) => invoke<void>('library_remove_folder', { id }),
  scan: () => invoke<void>('library_scan'),
  isScanning: () => invoke<boolean>('library_is_scanning'),
  queryTracks: (filter: string, search: string) =>
    invoke<TrackRow[]>('library_query_tracks', {
      filter,
      search: search.trim() ? search : null,
    }),
  toggleFavorite: (trackId: number) =>
    invoke<boolean>('library_toggle_favorite', { trackId }),
  setFavorites: (trackIds: number[], favorite: boolean) =>
    invoke<void>('library_set_favorites', { trackIds, favorite }),
  deleteTracks: (trackIds: number[]) =>
    invoke<void>('library_delete_tracks', { trackIds }),
  listPlaylists: () => invoke<PlaylistRow[]>('playlist_list'),
  createPlaylist: (name: string) => invoke<PlaylistRow>('playlist_create', { name }),
  renamePlaylist: (id: number, name: string) =>
    invoke<void>('playlist_rename', { id, name }),
  deletePlaylist: (id: number) => invoke<void>('playlist_delete', { id }),
  reorderPlaylists: (ids: number[]) => invoke<void>('playlist_reorder', { ids }),
  getPlaylistTracks: (playlistId: number, search: string) =>
    invoke<TrackRow[]>('playlist_get_tracks', {
      playlistId,
      search: search.trim() ? search : null,
    }),
  addTrackToPlaylist: (playlistId: number, trackId: number) =>
    invoke<void>('playlist_add_track', { playlistId, trackId }),
  addTracksToPlaylist: (playlistId: number, trackIds: number[]) =>
    invoke<void>('playlist_add_tracks', { playlistId, trackIds }),
  removeTrackFromPlaylist: (playlistId: number, trackId: number) =>
    invoke<void>('playlist_remove_track', { playlistId, trackId }),
  reorderPlaylistTracks: (playlistId: number, trackIds: number[]) =>
    invoke<void>('playlist_reorder_tracks', { playlistId, trackIds }),
  playTracks: (tracks: TrackRow[], startIndex: number) => {
    const items: QueueItem[] = tracks.map((t) => ({
      id: t.id,
      path: t.path,
      title: t.title,
      artist: t.artist || null,
      album: t.album || null,
      duration: t.duration || null,
      isVideo: t.isVideo,
      thumbKey: t.thumbKey,
    }));
    return invoke<void>('player_load_queue', { items, startIndex });
  },
  shuffleTracks: (tracks: TrackRow[]) => {
    const items: QueueItem[] = tracks.map((t) => ({
      id: t.id,
      path: t.path,
      title: t.title,
      artist: t.artist || null,
      album: t.album || null,
      duration: t.duration || null,
      isVideo: t.isVideo,
      thumbKey: t.thumbKey,
    }));
    return invoke<void>('player_shuffle_queue', { items });
  },
};
