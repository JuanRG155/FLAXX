import { invoke } from '@tauri-apps/api/core';
import type { DownloadJob, DownloadSpec, MediaInfo, ToolStatus } from './types';

export const downloadApi = {
  checkTools: () => invoke<ToolStatus>('download_check_tools'),
  installDeps: (targets: string[]) => invoke<void>('deps_install', { targets }),
  probe: (url: string) => invoke<MediaInfo>('download_probe', { url }),
  start: (items: DownloadSpec[]) => invoke<void>('download_start', { items }),
  pause: (id: string) => invoke<void>('download_pause', { id }),
  resume: (id: string) => invoke<void>('download_resume', { id }),
  cancel: (id: string) => invoke<void>('download_cancel', { id }),
  list: () => invoke<DownloadJob[]>('download_list'),
  remove: (id: string) => invoke<void>('download_remove', { id }),
  clearFinished: () => invoke<void>('download_clear_finished'),
  getSetting: (key: string) => invoke<string | null>('app_get_setting', { key }),
  setSetting: (key: string, value: string) => invoke<void>('app_set_setting', { key, value }),
};
