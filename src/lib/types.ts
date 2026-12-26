export type LoopMode = 'off' | 'one' | 'all';

export interface QueueItem {
  id: number | null;
  path: string;
  title: string;
  artist: string | null;
  album: string | null;
  duration: number | null;
  isVideo: boolean;
  thumbKey: string | null;
}

export interface PlaybackState {
  current: QueueItem | null;
  queue: QueueItem[];
  currentIndex: number | null;
  playing: boolean;
  paused: boolean;
  position: number;
  duration: number;
  volume: number;
  muted: boolean;
  loopMode: LoopMode;
  shuffle: boolean;
  hasVideo: boolean;
  videoWidth: number;
  videoHeight: number;
  error: string | null;
}

export interface ProgressPayload {
  position: number;
  duration: number;
}

export interface FolderRow {
  id: number;
  path: string;
  isDefault: boolean;
  addedAt: number;
}

export interface TrackRow {
  id: number;
  path: string;
  folderId: number | null;
  title: string;
  artist: string;
  album: string;
  duration: number;
  isVideo: boolean;
  thumbKey: string | null;
  isFavorite: boolean;
  playCount: number;
  lastPlayedAt: number | null;
}

export interface ScanProgress {
  scanning: boolean;
  scanned: number;
  added: number;
  folder: string;
}

export interface ScanComplete {
  totalTracks: number;
  addedOrUpdated: number;
  removed: number;
}

export interface PlaylistRow {
  id: number;
  name: string;
  sortOrder: number;
  trackCount: number;
}

export interface StatsUpdatedPayload {
  path: string;
  playCount: number;
}
