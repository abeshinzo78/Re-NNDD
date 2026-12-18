import type { HistoryItem, HistorySource } from '$lib/stores/history';

export function historySource(item: HistoryItem): HistorySource {
  return item.source ?? 'online';
}

export type HistoryFilter = {
  source: 'all' | HistorySource;
  shortOnly: boolean;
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

export function historyItemHref(item: HistoryItem): string {
  return historySource(item) === 'local'
    ? `/library/${item.videoId}?from=history`
    : `/video/${item.videoId}?from=history`;
}

export function resumePercent(positionSec: number, duration?: number): number | null {
  if (!duration || duration <= 0) return null;
  if (positionSec <= 0) return null;
  const pct = Math.min(100, (positionSec / duration) * 100);
  return pct < 3 ? null : pct;
}
