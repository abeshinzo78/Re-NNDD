import { fetchVideoInfo, fetchWatchHtml, type VideoInfoSummary } from '$lib/api';
import { extractWatchInfo, type WatchInfo } from '$lib/nicoran';

export type VideoInfo = WatchInfo;

type CacheEntry = { info: VideoInfo; fetchedAt: number };

const memCache = new Map<string, CacheEntry>();
const LS_KEY = 'nndd:videoInfoCache';
const LEGACY_LS_KEY = 'nndd:rankingTagCache';
const TTL_MS = 24 * 60 * 60 * 1000;

let lsLoaded = false;
function loadLs(): void {
  if (lsLoaded) return;
  lsLoaded = true;
  if (typeof localStorage === 'undefined') return;
  try {
    localStorage.removeItem(LEGACY_LS_KEY);
    const raw = localStorage.getItem(LS_KEY);
    if (!raw) return;
    const parsed = JSON.parse(raw) as Record<string, CacheEntry>;
    const now = Date.now();
    for (const [id, entry] of Object.entries(parsed)) {
      if (entry && Array.isArray(entry.info?.tags) && now - entry.fetchedAt < TTL_MS) {
        memCache.set(id, entry);
      }
    }
  } catch {
    return;
  }
}

let saveTimer: ReturnType<typeof setTimeout> | null = null;
function persistLs(): void {
  if (typeof localStorage === 'undefined') return;
  if (saveTimer) return;
  saveTimer = setTimeout(() => {
    saveTimer = null;
    try {
      const obj: Record<string, CacheEntry> = {};
      for (const [id, entry] of memCache) obj[id] = entry;
      localStorage.setItem(LS_KEY, JSON.stringify(obj));
    } catch {
      return;
    }
  }, 500);
}

export function getCachedInfo(videoId: string): VideoInfo | undefined {
  loadLs();
  const entry = memCache.get(videoId);
  if (!entry) return undefined;
  if (Date.now() - entry.fetchedAt > TTL_MS) {
    memCache.delete(videoId);
    return undefined;
  }
  return entry.info;
}

export type VideoInfoSources = {
  fetchWatchHtml: (videoId: string) => Promise<string>;
  fetchVideoInfo: (videoId: string) => Promise<VideoInfoSummary>;
};

const defaultSources: VideoInfoSources = { fetchWatchHtml, fetchVideoInfo };

export async function fetchVideoInfoWithFallback(
  videoId: string,
  sources: VideoInfoSources = defaultSources,
): Promise<VideoInfo> {
  let info: VideoInfoSummary;
  try {
    info = extractWatchInfo(await sources.fetchWatchHtml(videoId)).info;
  } catch {
    info = await sources.fetchVideoInfo(videoId);
  }
  return {
    tags: info.tags.map((t) => ({ name: t.name, isLocked: t.isLocked })),
    genre: info.genre ?? null,
  };
}

export type FetchInfoOptions = {
  concurrency?: number;
  onProgress?: (done: number, total: number) => void;
  signal?: AbortSignal;
};

export async function fetchInfoBulk(
  videoIds: ReadonlyArray<string>,
  opts: FetchInfoOptions = {},
): Promise<Map<string, VideoInfo | undefined>> {
  loadLs();
  const concurrency = Math.max(1, opts.concurrency ?? 8);
  const result = new Map<string, VideoInfo | undefined>();
  const toFetch: string[] = [];

  for (const id of videoIds) {
    const cached = getCachedInfo(id);
    if (cached) {
      result.set(id, cached);
    } else {
      toFetch.push(id);
      result.set(id, undefined);
    }
  }

  const total = videoIds.length;
  let done = total - toFetch.length;
  opts.onProgress?.(done, total);

  let idx = 0;
  async function worker() {
    while (idx < toFetch.length) {
      if (opts.signal?.aborted) return;
      const id = toFetch[idx++];
      try {
        const info = await fetchVideoInfoWithFallback(id);
        memCache.set(id, { info, fetchedAt: Date.now() });
        result.set(id, info);
      } catch {
        result.set(id, undefined);
      }
      done++;
      opts.onProgress?.(done, total);
    }
  }

  const workers = Array.from({ length: Math.min(concurrency, toFetch.length) }, () => worker());
  await Promise.all(workers);
  persistLs();
  return result;
}

export type HitWithVideoInfo = { tags?: string; genre?: string };

export function withVideoInfo<T extends HitWithVideoInfo>(hit: T, info: VideoInfo | undefined): T {
  if (!info) return hit;
  return {
    ...hit,
    tags: hit.tags ?? info.tags.map((t) => t.name).join(' '),
    genre: hit.genre ?? info.genre ?? undefined,
  };
}
