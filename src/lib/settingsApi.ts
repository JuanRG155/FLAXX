import { invoke } from '@tauri-apps/api/core';

// Persistencia simple clave-valor respaldada por la tabla `settings` de SQLite.
export const settingsApi = {
  get: (key: string) => invoke<string | null>('app_get_setting', { key }),
  set: (key: string, value: string) => invoke<void>('app_set_setting', { key, value }),
  // Abre un enlace web (http/https) en el navegador del sistema.
  openUrl: (url: string) => invoke<void>('app_open_url', { url }),
};
