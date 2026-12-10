import { invoke } from '@tauri-apps/api/core';

export async function getAppVersion(): Promise<string> {
  return invoke<string>('get_app_version');
}

export async function getSettings(): Promise<Record<string, string>> {
  return invoke<Record<string, string>>('get_settings');
}

export async function setSettingRaw(key: string, value: string): Promise<void> {
  await invoke('set_setting', { key, value });
}

export async function deleteSettingRaw(key: string): Promise<void> {
  await invoke('delete_setting', { key });
}

export type BinarySource = 'managed' | 'bundled' | 'sidecar' | 'system_path' | 'not_found';

export type AppInfo = {
  version: string;
  identifier: string;
  dataDir: string;
  videosDir: string;
  dbPath: string;
  localServerPort: number;
  ytdlpAvailable: boolean;
  ytdlpVersion: string | null;
  ytdlpSource: BinarySource;
  ytdlpPath: string;
  ffmpegAvailable: boolean;
  ffmpegVersion: string | null;
  ffmpegSource: BinarySource;
  ffmpegPath: string;
  libraryVideoCount: number;
  libraryVideosSizeBytes: number;
};

export async function getAppInfo(): Promise<AppInfo> {
  return invoke<AppInfo>('get_app_info');
}
