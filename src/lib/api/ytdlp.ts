import { invoke } from '@tauri-apps/api/core';
import type { BinarySource } from './app';

export type YtdlpChannel = 'stable' | 'nightly';

export type YtdlpUpdateCheck = {
  channel: YtdlpChannel;
  currentPath: string;
  currentVersion: string | null;
  currentSource: BinarySource;
  latestVersion: string | null;
  releaseUrl: string | null;
  updateAvailable: boolean;
  managedInstalled: boolean;
  managedPath: string | null;
  fallbackIsNewer: boolean;
  fallbackVersion: string | null;
  lastCheckedAt: number | null;
  via: string | null;
  error: string | null;
};

export type YtdlpUpdatePhase =
  | 'idle'
  | 'checking'
  | 'downloading'
  | 'verifying'
  | 'installing'
  | 'done'
  | 'error';

export type YtdlpUpdateProgress = {
  phase: YtdlpUpdatePhase;
  downloadedBytes: number;
  totalBytes: number | null;
  version: string | null;
  message: string | null;
};

export type YtdlpInstallResult = {
  version: string;
  path: string;
  bytes: number;
  sha256Verified: boolean;
  channel: YtdlpChannel;
};

export async function ytdlpCheckUpdate(channel?: YtdlpChannel): Promise<YtdlpUpdateCheck> {
  return invoke<YtdlpUpdateCheck>('ytdlp_check_update', { channel: channel ?? null });
}

export async function ytdlpInstallUpdate(channel?: YtdlpChannel): Promise<YtdlpInstallResult> {
  return invoke<YtdlpInstallResult>('ytdlp_install_update', { channel: channel ?? null });
}

export async function ytdlpUpdateStatus(): Promise<YtdlpUpdateProgress> {
  return invoke<YtdlpUpdateProgress>('ytdlp_update_status');
}

export async function ytdlpRemoveManaged(): Promise<boolean> {
  return invoke<boolean>('ytdlp_remove_managed');
}
