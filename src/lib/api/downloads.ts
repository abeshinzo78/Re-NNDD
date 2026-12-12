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

export async function enqueueDownload(
  videoId: string,
  scheduledAt?: number | null,
): Promise<DownloadQueueItem> {
  return invoke<DownloadQueueItem>('enqueue_download', {
    videoId,
    scheduledAt: scheduledAt ?? null,
  });
}

export async function listDownloads(): Promise<DownloadQueueItem[]> {
  return invoke<DownloadQueueItem[]>('list_downloads');
}

export async function cancelDownload(id: number): Promise<boolean> {
  return invoke<boolean>('cancel_download', { id });
}

export async function clearFinishedDownloads(): Promise<number> {
  return invoke<number>('clear_finished_downloads');
}

export async function startDownload(id: number): Promise<void> {
  await invoke('start_download', { id });
}
