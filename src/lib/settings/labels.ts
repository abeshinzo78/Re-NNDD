import type { YtdlpUpdatePhase } from '$lib/api';

/** yt-dlp / ffmpeg がどこから見つかったかの表示名 */
export function binarySourceLabel(s: string): string {
  switch (s) {
    case 'managed':
      return 'アップデート済';
    case 'bundled':
      return 'バンドル済';
    case 'sidecar':
      return 'サイドカー';
    case 'system_path':
      return 'システム PATH';
    case 'not_found':
      return '未検出';
    default:
      return s;
  }
}

export const YTDLP_PHASE_LABELS: Record<YtdlpUpdatePhase, string> = {
  idle: '待機中',
  checking: '最新版を確認中…',
  downloading: 'ダウンロード中…',
  verifying: '検証中…',
  installing: '設置中…',
  done: '完了',
  error: 'エラー',
};

/** 最終確認時刻 (UNIX 秒) の表示。未確認や不正な値なら null */
export function formatLastChecked(unixSec: number): string | null {
  if (!Number.isFinite(unixSec) || unixSec <= 0) return null;
  return new Date(unixSec * 1000).toLocaleString();
}
