import { invoke } from '@tauri-apps/api/core';

export const getAppVersion = async () => invoke<string>('get_app_version');
export const getSettings = async () => invoke<Record<string, string>>('get_settings');
export const setSettingRaw = async (key: string, value: string) =>
  void (await invoke('set_setting', { key, value }));
export const deleteSettingRaw = async (key: string) =>
  void (await invoke('delete_setting', { key }));

export type BinarySource = 'managed' | 'bundled' | 'sidecar' | 'system_path' | 'not_found';

export type AppInfo = {
  version: string;
  identifier: string;
  dataDir: string;
  videosDir: string;
  dbPath: string;
  localServerPort: number;
  localServerUrl: string;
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

export const getAppInfo = async () => invoke<AppInfo>('get_app_info');
