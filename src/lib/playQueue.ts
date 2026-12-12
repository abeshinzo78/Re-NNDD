import type { UserVideoItem } from '$lib/api';
import {
  itemHref,
  setQueue,
  type PlaybackQueueItem,
  type QueueContext,
} from '$lib/stores/playbackQueue';

export function startQueue(
  context: QueueContext,
  contextId: string,
  label: string,
  items: PlaybackQueueItem[],
  startIndex = 0,
): string | null {
  if (items.length === 0) return null;
  const idx = Math.max(0, Math.min(items.length - 1, startIndex));
  setQueue(context, contextId, label, items, idx);
  return itemHref(items[idx]);
}

export function onlineQueueItems(list: UserVideoItem[]): PlaybackQueueItem[] {
  return list
    .filter((it) => !!it.contentId)
    .map((it) => ({
      videoId: it.contentId,
      title: it.title,
      thumbnailUrl: it.thumbnailUrl,
      lengthSeconds: it.lengthSeconds,
      source: 'online' as const,
    }));
}
