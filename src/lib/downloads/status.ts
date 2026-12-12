import type { DownloadStatus } from '$lib/api';

/** 「DL 開始」を押せる状態か */
export function canStartDownload(s: DownloadStatus): boolean {
  return s === 'pending' || s === 'paused' || s === 'error';
}

export function downloadStatusLabel(s: DownloadStatus): string {
  switch (s) {
    case 'pending':
      return '待機中';
    case 'downloading':
      return 'DL 中';
    case 'done':
      return '完了';
    case 'error':
      return 'エラー';
    case 'paused':
      return '一時停止';
    default:
      return s;
  }
}

/** 進捗 (0〜1) をパーセントの整数にする */
export function progressPercent(p: number): number {
  return Math.round(Math.max(0, Math.min(1, p)) * 100);
}

/** キューに追加できる動画 ID か (英数字のみ) */
export function isEnqueueableVideoId(id: string): boolean {
  return /^[A-Za-z0-9]+$/.test(id);
}
