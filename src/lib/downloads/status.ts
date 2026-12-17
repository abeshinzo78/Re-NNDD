import type { DownloadStatus } from '$lib/api';
import { pick } from '$lib/format';

/** 「DL 開始」を押せる状態か */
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

/** 進捗 (0〜1) をパーセントの整数にする */
export function progressPercent(p: number): number {
  return Math.round(Math.max(0, Math.min(1, p)) * 100);
}

/** キューに追加できる動画 ID か (英数字のみ) */
export function isEnqueueableVideoId(id: string): boolean {
  return /^[A-Za-z0-9]+$/.test(id);
}
