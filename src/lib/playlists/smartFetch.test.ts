import { describe, expect, test, vi } from 'vitest';
import type { SearchHit, SearchQuery, UserVideoItem } from '$lib/api';
import { fetchSmartPlaylistItems, type SmartFetchApi } from './smartFetch';

function hits(n: number, from = 0, extra: Partial<SearchHit> = {}): SearchHit[] {
  return Array.from({ length: n }, (_, i) => ({ contentId: `sm${from + i}`, ...extra }));
}

function api(overrides: Partial<SmartFetchApi> = {}): SmartFetchApi {
  return {
    searchVideosOnline: vi.fn(async () => ({ meta: { totalCount: 0 }, data: [] })),
    fetchUserVideos: vi.fn(async () => ({ totalCount: 0, items: [] })),
    ...overrides,
  };
}

describe('fetchSmartPlaylistItems', () => {
  test('an empty filter is reported to the caller', async () => {
    expect(await fetchSmartPlaylistItems({}, api())).toBeNull();
  });

  test('keyword searches page through the results up to the limit', async () => {
    const searchVideosOnline = vi.fn(async (q: SearchQuery) => ({
      meta: { totalCount: 620 },
      data: hits(q.limit ?? 0, q.offset ?? 0),
    }));
    const deps = api({ searchVideosOnline });
    const result = await fetchSmartPlaylistItems({ q: '猫' }, deps);
    expect(result?.items).toHaveLength(500);
    expect(result?.totalCount).toBe(620);
    expect(searchVideosOnline).toHaveBeenCalledTimes(5);
    expect(deps.fetchUserVideos).not.toHaveBeenCalled();

    const limited = await fetchSmartPlaylistItems({ q: '猫', limit: 30 }, deps);
    expect(limited?.items).toHaveLength(30);
  });

  test('an uploader-only filter reads the uploader video list', async () => {
    const page = (n: number, from: number, len: number): UserVideoItem[] =>
      Array.from({ length: n }, (_, i) => ({
        contentId: `sm${from + i}`,
        title: 't',
        lengthSeconds: len,
      }));
    const fetchUserVideos = vi
      .fn()
      .mockResolvedValueOnce({ totalCount: 150, items: [...page(50, 0, 30), ...page(50, 50, 300)] })
      .mockResolvedValueOnce({ totalCount: 150, items: page(50, 100, 300) });
    const deps = api({ fetchUserVideos });
    const result = await fetchSmartPlaylistItems(
      { uploaderId: 'ch42', uploaderType: 'channel', minDuration: 60, sortBy: 'posted_at' },
      deps,
    );
    expect(fetchUserVideos).toHaveBeenNthCalledWith(
      1,
      'channel',
      '42',
      1,
      100,
      'registeredAt',
      'desc',
    );
    expect(fetchUserVideos).toHaveBeenCalledTimes(2);
    expect(result?.items.map((v) => v.contentId)).toEqual(
      Array.from({ length: 100 }, (_, i) => `sm${50 + i}`),
    );
    expect(result?.totalCount).toBe(100);
    expect(deps.searchVideosOnline).not.toHaveBeenCalled();
  });

  test('a keyword with an uploader searches only within that uploader videos', async () => {
    const owned = Array.from({ length: 45 }, (_, i) => ({ contentId: `sm${i}`, title: 't' }));
    const fetchUserVideos = vi.fn(async () => ({ totalCount: 45, items: owned }));
    const views: Record<string, number> = { sm3: 10, sm41: 30, sm7: 20 };
    const searchVideosOnline = vi.fn(async (q: SearchQuery) => {
      const jf = q.jsonFilter;
      const group = jf?.type === 'and' ? jf.filters[1] : jf;
      const ids =
        group && 'filters' in group ? group.filters.map((c) => ('value' in c ? c.value : '')) : [];
      const data = ids
        .filter((id) => id in views)
        .map((id) => ({ contentId: id, viewCounter: views[id] }));
      return { meta: { totalCount: data.length }, data };
    });
    const result = await fetchSmartPlaylistItems(
      { q: '猫', tags: ['白'], uploaderId: '7', sortBy: 'view_count', limit: 2 },
      api({ searchVideosOnline, fetchUserVideos }),
    );
    expect(fetchUserVideos).toHaveBeenCalledWith('user', '7', 1, 100, 'viewCount', 'desc');
    expect(searchVideosOnline).toHaveBeenCalledTimes(2);
    const first = searchVideosOnline.mock.calls[0][0];
    expect(first.q).toBe('猫');
    expect(first.jsonFilter).toEqual({
      type: 'and',
      filters: [
        { type: 'equal', field: 'tagsExact', value: '白' },
        {
          type: 'or',
          filters: owned.slice(0, 40).map((v) => ({
            type: 'equal',
            field: 'contentId',
            value: v.contentId,
          })),
        },
      ],
    });
    expect(result).toEqual({
      items: [
        { contentId: 'sm41', viewCounter: 30 },
        { contentId: 'sm7', viewCounter: 20 },
      ],
      totalCount: 3,
    });
  });

  test('an uploader with no videos gives an empty playlist without searching', async () => {
    const deps = api();
    expect(await fetchSmartPlaylistItems({ q: '猫', uploaderId: '7' }, deps)).toEqual({
      items: [],
      totalCount: 0,
    });
    expect(deps.searchVideosOnline).not.toHaveBeenCalled();
  });
});
