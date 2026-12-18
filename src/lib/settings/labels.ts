import type { YtdlpUpdatePhase } from '$lib/api';
import { pick } from '$lib/format';

export const binarySourceLabel = (s: string): string =>
  pick(
    {
      managed: 'アップデート済',
      bundled: 'バンドル済',
      sidecar: 'サイドカー',
      system_path: 'システム PATH',
      not_found: '未検出',
    },
    s,
    s,
  );

export const YTDLP_PHASE_LABELS: Record<YtdlpUpdatePhase, string> = {
  idle: '待機中',
  checking: '最新版を確認中…',
  downloading: 'ダウンロード中…',
  verifying: '検証中…',
  installing: '設置中…',
  done: '完了',
  error: 'エラー',
};

export function formatLastChecked(unixSec: number): string | null {
  if (!Number.isFinite(unixSec) || unixSec <= 0) return null;
  return new Date(unixSec * 1000).toLocaleString();
}
