import type { DownloadStatus } from '$lib/api';
import { pick } from '$lib/format';

export function canStartDownload(s: DownloadStatus): boolean {
  return s === 'pending' || s === 'paused' || s === 'error';
}

const STATUS_LABELS = {
  pending: '待機中',
  downloading: 'DL 中',
  done: '完了',
  error: 'エラー',
  paused: '一時停止',
};

export const downloadStatusLabel = (s: DownloadStatus): string => pick(STATUS_LABELS, s, s);

export function progressPercent(p: number): number {
  return Math.round(Math.max(0, Math.min(1, p)) * 100);
}

export function isEnqueueableVideoId(id: string): boolean {
  return /^[A-Za-z0-9]+$/.test(id);
}
