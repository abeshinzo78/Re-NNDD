import { createPersistedStore } from './persistedStore';

const KEY = 'nndd:playback-queue';

export type QueueSource = 'online' | 'local';

export type QueueContext = 'series' | 'mylist' | 'smart' | 'library' | 'user' | 'manual';

export type PlaybackQueueItem = {
  videoId: string;
  title?: string;
  thumbnailUrl?: string;
  source: QueueSource;
  lengthSeconds?: number;
};

export type PlaybackQueue = {
  context: QueueContext;
  contextId: string;
  label: string;
  items: PlaybackQueueItem[];
  index: number;
  createdAt: number;
};

const {
  read: getQueue,
  write: writeQueue,
  subscribe: subscribeQueue,
} = createPersistedStore<PlaybackQueue | null>({
  key: KEY,
  fallback: () => null,
  validate: (parsed) => {
    const q = parsed as PlaybackQueue | null;
    return q && Array.isArray(q.items) ? q : null;
  },
  safe: true,
});
export { getQueue, subscribeQueue };

export function setQueue(
  context: QueueContext,
  contextId: string,
  label: string,
  items: PlaybackQueueItem[],
  startIndex = 0,
): PlaybackQueue | null {
  const cleaned = items.filter((it) => !!it.videoId);
  if (cleaned.length === 0) {
    clearQueue();
    return null;
  }
  const idx = Math.max(0, Math.min(cleaned.length - 1, startIndex));
  const q: PlaybackQueue = {
    context,
    contextId,
    label,
    items: cleaned,
    index: idx,
    createdAt: Date.now(),
  };
  writeQueue(q);
  return q;
}

export function clearQueue(): void {
  writeQueue(null);
}

export const queueIndexOf = (q: PlaybackQueue, videoId: string) =>
  q.items.findIndex((it) => it.videoId === videoId);

export function setQueueIndexByVideoId(videoId: string): PlaybackQueue | null {
  const q = getQueue();
  if (!q) return null;
  const idx = queueIndexOf(q, videoId);
  if (idx >= 0 && idx !== q.index) {
    q.index = idx;
    writeQueue(q);
  }
  return q;
}

function stepQueue(d: 1 | -1): PlaybackQueueItem | null {
  const q = getQueue();
  if (!q || (d > 0 ? q.index + 1 >= q.items.length : q.index <= 0)) return null;
  q.index += d;
  writeQueue(q);
  return q.items[q.index] ?? null;
}

export const advanceQueue = () => stepQueue(1);
export const rewindQueue = () => stepQueue(-1);

export function itemHref(item: PlaybackQueueItem, withQueueContext = true): string {
  const base = item.source === 'local' ? `/library/${item.videoId}` : `/video/${item.videoId}`;
  return withQueueContext ? `${base}?from=queue` : base;
}

export function hasNextInQueue(videoId: string): boolean {
  const q = getQueue();
  const idx = q ? queueIndexOf(q, videoId) : -1;
  return idx >= 0 && idx + 1 < q!.items.length;
}
