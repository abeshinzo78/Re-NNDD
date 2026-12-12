import type { HistoryItem, HistorySource } from '$lib/stores/history';

/** 履歴項目の再生元。古い履歴には source が無いのでオンライン扱いにする */
export function historySource(item: HistoryItem): HistorySource {
  return item.source ?? 'online';
}

export type HistoryFilter = {
  source: 'all' | HistorySource;
  /** ショート動画 (ID が ss で始まる) だけにする */
  shortOnly: boolean;
  /** タイトル・動画 ID・投稿者名の部分一致 (大文字小文字を区別しない) */
  query: string;
};

export function filterHistory(history: HistoryItem[], filter: HistoryFilter): HistoryItem[] {
  let list = history;
  if (filter.shortOnly) {
    list = list.filter((h) => h.videoId.startsWith('ss'));
  }
  if (filter.source !== 'all') {
    list = list.filter((h) => historySource(h) === filter.source);
  }
  if (filter.query.trim()) {
    const q = filter.query.trim().toLowerCase();
    list = list.filter(
      (h) =>
        h.title.toLowerCase().includes(q) ||
        h.videoId.toLowerCase().includes(q) ||
        (h.uploaderName ?? '').toLowerCase().includes(q),
    );
  }
  return list;
}

export function countHistoryBySource(history: HistoryItem[]): {
  online: number;
  local: number;
  all: number;
} {
  let online = 0;
  let local = 0;
  for (const h of history) {
    if (historySource(h) === 'local') local++;
    else online++;
  }
  return { online, local, all: history.length };
}

/** 履歴から開く再生ページ (ローカル再生かオンライン再生か) */
export function historyItemHref(item: HistoryItem): string {
  return historySource(item) === 'local'
    ? `/library/${item.videoId}?from=history`
    : `/video/${item.videoId}?from=history`;
}

/** 続きから再生する位置の割合 (%)。長さ不明・未再生・3% 未満なら null */
export function resumePercent(positionSec: number, duration?: number): number | null {
  if (!duration || duration <= 0) return null;
  if (positionSec <= 0) return null;
  const pct = Math.min(100, (positionSec / duration) * 100);
  return pct < 3 ? null : pct;
}
