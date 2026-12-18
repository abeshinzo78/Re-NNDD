import type { LocalPlaybackPayload } from '$lib/api';
import type { PlaybackPayload } from '$lib/player/types';
import { readJson, storage, writeJson } from './localStorageJson';
import type { QueueSource } from './playbackQueue';

export type HistorySource = QueueSource;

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

export const getHistory = (): HistoryItem[] =>
  readJson(
    HISTORY_KEY,
    () => [],
    (p) => (Array.isArray(p) ? p : []),
  );

const withoutEntry = (list: HistoryItem[], videoId: string, source?: HistorySource) =>
  list.filter((h) => !(h.videoId === videoId && (h.source ?? 'online') === (source ?? 'online')));

function save(failure: string, next: () => HistoryItem[]) {
  try {
    writeJson(HISTORY_KEY, next());
  } catch (e) {
    console.warn(failure, e);
  }
}

export function addHistory(item: Omit<HistoryItem, 'playedAt'>) {
  save('Failed to save history', () => {
    const source = item.source ?? 'online';
    const filtered = withoutEntry(getHistory(), item.videoId, source);
    filtered.unshift({ ...item, source, playedAt: Date.now() });
    if (filtered.length > 500) filtered.length = 500;
    return filtered;
  });
}

export const addOnlineHistory = (p: PlaybackPayload) =>
  addHistory({
    videoId: p.video.id,
    title: p.video.title,
    thumbnailUrl: p.video.thumbnailUrl,
    uploaderName: p.owner?.nickname,
    duration: p.video.duration,
    viewCount: p.video.viewCount,
  });

export const addLocalHistory = (p: LocalPlaybackPayload) =>
  addHistory({
    videoId: p.videoId,
    title: p.title,
    thumbnailUrl: p.thumbnailUrl ?? undefined,
    uploaderName: p.uploaderName ?? undefined,
    duration: p.durationSec,
    viewCount: p.viewCount ?? undefined,
    source: 'local',
  });

export const clearHistory = () => storage()?.removeItem(HISTORY_KEY);

export const removeHistoryItem = (videoId: string, source?: HistorySource) =>
  save('Failed to remove history item', () => withoutEntry(getHistory(), videoId, source));
