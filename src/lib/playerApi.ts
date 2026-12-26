import { invoke } from '@tauri-apps/api/core';
import type { LoopMode, PlaybackState } from './types';

export const MEDIA_EXTENSIONS = [
  'mp3', 'flac', 'wav', 'aac', 'ogg', 'opus', 'm4a', 'wma', 'alac', 'aiff', 'ape', 'wv', 'm4b', 'mka',
  'mp4', 'mkv', 'avi', 'mov', 'webm', 'wmv', 'flv', 'm4v', 'ts', 'mts', '3gp', 'ogv', 'mpg', 'mpeg',
];

export const playerApi = {
  getState: () => invoke<PlaybackState>('player_get_state'),
  loadFiles: (paths: string[], startIndex = 0) =>
    invoke<void>('player_load_files', { paths, startIndex }),
  loadFile: (path: string, autoPlay = true) =>
    invoke<void>('player_load_file', { path, autoPlay }),
  playIndex: (index: number) => invoke<void>('player_play_index', { index }),
  togglePause: () => invoke<void>('player_toggle_pause'),
  setPause: (paused: boolean) => invoke<void>('player_set_pause', { paused }),
  stop: () => invoke<void>('player_stop'),
  seek: (position: number) => invoke<void>('player_seek', { position }),
  seekRelative: (delta: number) => invoke<void>('player_seek_relative', { delta }),
  setVolume: (volume: number) => invoke<void>('player_set_volume', { volume }),
  toggleMute: () => invoke<void>('player_toggle_mute'),
  setLoopMode: (mode: LoopMode) => invoke<void>('player_set_loop_mode', { mode }),
  toggleShuffle: () => invoke<void>('player_toggle_shuffle'),
  next: () => invoke<void>('player_next'),
  prev: () => invoke<void>('player_prev'),
  mediaKey: (action: string) => invoke<void>('player_media_key', { action }),
  setVideoRect: (x: number, y: number, width: number, height: number, visible: boolean) =>
    invoke<void>('player_set_video_rect', { x, y, width, height, visible }),
};
