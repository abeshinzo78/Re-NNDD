import { invoke } from '@tauri-apps/api/core';

export type DownloadStatus = 'pending' | 'downloading' | 'done' | 'error' | 'paused';

export type DownloadQueueItem = {
  id: number;
  videoId: string;
  status: DownloadStatus;
  progress: number;
  errorMessage: string | null;
  scheduledAt: number | null;
  startedAt: number | null;
  finishedAt: number | null;
  retryCount: number;
};

export const enqueueDownload = async (videoId: string, scheduledAt?: number | null) =>
  invoke<DownloadQueueItem>('enqueue_download', { videoId, scheduledAt: scheduledAt ?? null });
export const listDownloads = async () => invoke<DownloadQueueItem[]>('list_downloads');
export const cancelDownload = async (id: number) => invoke<boolean>('cancel_download', { id });
export const clearFinishedDownloads = async () => invoke<number>('clear_finished_downloads');
export const startDownload = async (id: number) => void (await invoke('start_download', { id }));
