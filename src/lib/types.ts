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

export interface MediaEntry {
  id: string;
  url: string;
  title: string;
  channel: string;
  duration: number;
  thumbnail: string | null;
}

export interface MediaFormat {
  formatId: string;
  ext: string;
  resolution: string;
  vcodec: string;
  acodec: string;
  filesize: number;
  note: string;
}

export interface MediaInfo {
  kind: 'video' | 'playlist';
  title: string;
  channel: string;
  duration: number;
  thumbnail: string | null;
  entries: MediaEntry[];
  formats: MediaFormat[];
}

export type DownloadMode = 'audio' | 'video';
export type AudioQuality = 'normal' | 'high';
export type DownloadStatus =
  | 'queued'
  | 'downloading'
  | 'processing'
  | 'paused'
  | 'completed'
  | 'error'
  | 'cancelled';

export interface DownloadJob {
  id: string;
  url: string;
  title: string;
  channel: string;
  thumbnail: string | null;
  duration: number;
  mode: DownloadMode;
  qualityLabel: string;
  status: DownloadStatus;
  progress: number;
  speed: string;
  eta: string;
  totalBytes: number;
  downloadedBytes: number;
  filePath: string | null;
  error: string | null;
  outDir: string;
  playlist: string | null;
}

export interface DownloadSpec {
  url: string;
  title: string;
  channel: string;
  thumbnail: string | null;
  duration: number;
  mode: DownloadMode;
  audioQuality?: AudioQuality;
  videoFormat?: string;
  maxHeight?: number | null;
  formatId?: string | null;
  outDir: string;
  playlist?: string | null;
}

export interface ToolStatus {
  ytDlpPath: string | null;
  ytDlpVersion: string | null;
  ffmpegPath: string | null;
  jsRuntime: string | null;
}

export type DepPhase = 'downloading' | 'extracting' | 'done' | 'error';

export interface DepsProgress {
  name: string;
  phase: DepPhase;
  downloaded: number;
  total: number;
  error: string | null;
}
