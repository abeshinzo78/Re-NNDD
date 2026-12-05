export type HistorySource = 'online' | 'local';

export type HistoryItem = {
  videoId: string;
  title: string;
  thumbnailUrl?: string;
  uploaderName?: string;
  duration?: number;
  viewCount?: number;
  playedAt: number;
  source?: HistorySource;
};

const HISTORY_KEY = 'nndd_play_history';

export function getHistory(): HistoryItem[] {
  if (typeof window === 'undefined') return [];
  try {
    const data = localStorage.getItem(HISTORY_KEY);
    if (!data) return [];
    const parsed = JSON.parse(data);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

export function getHistoryFiltered(source?: HistorySource): HistoryItem[] {
  const all = getHistory();
  if (!source) return all;
  return all.filter((h) => (h.source ?? 'online') === source);
}

function withoutEntry(list: HistoryItem[], videoId: string, source?: HistorySource): HistoryItem[] {
  const s = source ?? 'online';
  return list.filter((h) => !(h.videoId === videoId && (h.source ?? 'online') === s));
}

export function addHistory(item: Omit<HistoryItem, 'playedAt'>) {
  if (typeof window === 'undefined') return;
  try {
    const current = getHistory();
    const newSource = item.source ?? 'online';
    const filtered = withoutEntry(current, item.videoId, newSource);
    filtered.unshift({
      ...item,
      source: newSource,
      playedAt: Date.now(),
    });
    if (filtered.length > 500) {
      filtered.length = 500;
    }
    localStorage.setItem(HISTORY_KEY, JSON.stringify(filtered));
  } catch (e) {
    console.warn('Failed to save history', e);
  }
}

export function clearHistory() {
  if (typeof window === 'undefined') return;
  localStorage.removeItem(HISTORY_KEY);
}

export function removeHistoryItem(videoId: string, source?: HistorySource) {
  if (typeof window === 'undefined') return;
  try {
    const filtered = withoutEntry(getHistory(), videoId, source);
    localStorage.setItem(HISTORY_KEY, JSON.stringify(filtered));
  } catch (e) {
    console.warn('Failed to remove history item', e);
  }
}
