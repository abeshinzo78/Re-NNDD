import { beforeEach, describe, expect, test } from 'vitest';
import {
  createSmartPlaylist,
  deleteSmartPlaylist,
  filterToSearchQuery,
  getSmartPlaylist,
  listSmartPlaylists,
  normalizeFilter,
  ownerListSort,
  smartUploaderOf,
  subscribeSmartPlaylists,
  summarizeFilter,
  updateSmartPlaylist,
} from './smartPlaylists';

beforeEach(() => {
  localStorage.clear();
});

describe('smartPlaylists CRUD', () => {
  test('listSmartPlaylists is empty by default', () => {
    expect(listSmartPlaylists()).toEqual([]);
  });

  test('createSmartPlaylist persists name + filter', () => {
    const p = createSmartPlaylist('My picks', { tags: ['vocaloid'], limit: 50 });
    expect(p.id).toMatch(/^sp_/);
    expect(p.name).toBe('My picks');
    expect(p.filter.tags).toEqual(['vocaloid']);
    expect(p.filter.limit).toBe(50);
    expect(listSmartPlaylists()).toHaveLength(1);
  });

  test('createSmartPlaylist falls back to a default name when blank', () => {
    const p = createSmartPlaylist('   ', {});
    expect(p.name.length).toBeGreaterThan(0);
  });

  test('getSmartPlaylist round-trips by id', () => {
    const p = createSmartPlaylist('A', { q: 'foo' });
    const found = getSmartPlaylist(p.id);
    expect(found?.id).toBe(p.id);
    expect(found?.filter.q).toBe('foo');
  });

  test('updateSmartPlaylist patches name and filter', () => {
    const p = createSmartPlaylist('A', { tags: ['a'] });
    const updated = updateSmartPlaylist(p.id, { name: 'B', filter: { tags: ['b'] } });
    expect(updated?.name).toBe('B');
    expect(updated?.filter.tags).toEqual(['b']);
    expect(updated?.updatedAt).toBeGreaterThanOrEqual(p.createdAt);
  });

  test('updateSmartPlaylist returns undefined for unknown id', () => {
    expect(updateSmartPlaylist('nope', { name: 'X' })).toBeUndefined();
  });

  test('deleteSmartPlaylist removes the entry', () => {
    const p = createSmartPlaylist('A', {});
    expect(deleteSmartPlaylist(p.id)).toBe(true);
    expect(getSmartPlaylist(p.id)).toBeUndefined();
    expect(deleteSmartPlaylist(p.id)).toBe(false);
  });

  test('subscribeSmartPlaylists fires on mutation', () => {
    let n = 0;
    const unsub = subscribeSmartPlaylists(() => n++);
    const p = createSmartPlaylist('A', {});
    expect(n).toBe(1);
    updateSmartPlaylist(p.id, { name: 'B' });
    expect(n).toBe(2);
    deleteSmartPlaylist(p.id);
    expect(n).toBe(3);
    unsub();
    createSmartPlaylist('C', {});
    expect(n).toBe(3);
  });
});

describe('normalizeFilter', () => {
  test('drops empty strings and zero numbers', () => {
    const f = normalizeFilter({
      q: '   ',
      tags: ['', '  ', 'a'],
      tagsAny: ['b', 'b', ''],
      uploaderId: '',
      minDuration: 0,
      maxDuration: -1,
      sortBy: '',
      limit: 0,
    });
    expect(f.q).toBeUndefined();
    expect(f.tags).toEqual(['a']);
    expect(f.tagsAny).toEqual(['b']);
    expect(f.uploaderId).toBeUndefined();
    expect(f.minDuration).toBeUndefined();
    expect(f.maxDuration).toBeUndefined();
    expect(f.sortBy).toBeUndefined();
    expect(f.limit).toBeUndefined();
  });

  test('preserves valid sort order and floors numbers', () => {
    const f = normalizeFilter({
      sortBy: 'view_count',
      sortOrder: 'asc',
      minDuration: 30.7,
      limit: 100.9,
    });
    expect(f.sortOrder).toBe('asc');
    expect(f.minDuration).toBe(30);
    expect(f.limit).toBe(100);
  });

  test('drops an invalid sortOrder value silently', () => {
    const f = normalizeFilter({ sortOrder: 'sideways' as unknown as 'asc' });
    expect(f.sortOrder).toBeUndefined();
  });

  test('drops legacy local-only sortBy labels (旧仕様の残骸)', () => {
    for (const stale of ['downloaded_at', 'title', 'play_count', 'last_played_at', 'random']) {
      const f = normalizeFilter({ sortBy: stale });
      expect(f.sortBy).toBeUndefined();
    }
  });

  test('keeps valid online sortBy labels', () => {
    const f = normalizeFilter({ sortBy: 'posted_at' });
    expect(f.sortBy).toBe('posted_at');
  });

  test('uploaderType は uploaderId とセットの時だけ残る', () => {
    expect(normalizeFilter({ uploaderId: 'ch1', uploaderType: 'channel' }).uploaderType).toBe(
      'channel',
    );
    expect(normalizeFilter({ uploaderType: 'channel' }).uploaderType).toBeUndefined();
    expect(
      normalizeFilter({ uploaderId: '1', uploaderType: 'group' as unknown as 'user' }).uploaderType,
    ).toBeUndefined();
  });
});

describe('summarizeFilter', () => {
  test('returns a useful label for non-empty filters', () => {
    const s = summarizeFilter({ q: 'foo', tags: ['a', 'b'], limit: 10 });
    expect(s).toContain('"foo"');
    expect(s).toContain('タグAND');
    expect(s).toContain('上限');
  });

  test('returns a fallback for empty filters', () => {
    expect(summarizeFilter({})).toBe('条件なし (全件)');
  });
});

describe('filterToSearchQuery (online snapshot search)', () => {
  test('keyword becomes q with title+tags targets', () => {
    const q = filterToSearchQuery({ q: 'ボカロ' });
    expect(q.q).toBe('ボカロ');
    expect(q.targets).toEqual(['title', 'tags']);
    expect(q.filters).toEqual([]);
  });

  test('AND tags without keyword: first tag is q (tagsExact), the rest must all match', () => {
    const q = filterToSearchQuery({ tags: ['ボカロ', '名作'] });
    expect(q.q).toBe('ボカロ');
    expect(q.targets).toEqual(['tagsExact']);
    expect(q.filters).toEqual([]);
    expect(q.jsonFilter).toEqual({ type: 'equal', field: 'tagsExact', value: '名作' });

    expect(filterToSearchQuery({ tags: ['ボカロ', '名作', '神曲'] }).jsonFilter).toEqual({
      type: 'and',
      filters: [
        { type: 'equal', field: 'tagsExact', value: '名作' },
        { type: 'equal', field: 'tagsExact', value: '神曲' },
      ],
    });
  });

  test('OR tags with a keyword or AND tags are kept as one OR group', () => {
    const q = filterToSearchQuery({ q: '猫', tagsAny: ['白', '黒'] });
    expect(q.q).toBe('猫');
    expect(q.jsonFilter).toEqual({
      type: 'or',
      filters: [
        { type: 'equal', field: 'tagsExact', value: '白' },
        { type: 'equal', field: 'tagsExact', value: '黒' },
      ],
    });
    expect(filterToSearchQuery({ tags: ['猫', '子猫'], tagsAny: ['白', '黒'] }).jsonFilter).toEqual(
      {
        type: 'and',
        filters: [
          { type: 'equal', field: 'tagsExact', value: '子猫' },
          {
            type: 'or',
            filters: [
              { type: 'equal', field: 'tagsExact', value: '白' },
              { type: 'equal', field: 'tagsExact', value: '黒' },
            ],
          },
        ],
      },
    );
  });

  test('OR tags only: joined with OR operator', () => {
    const q = filterToSearchQuery({ tagsAny: ['替え歌', '弾いてみた'] });
    expect(q.q).toBe('替え歌 OR 弾いてみた');
    expect(q.targets).toEqual(['tagsExact']);
    expect(q.jsonFilter).toBeUndefined();
  });

  test('keyword + AND tags: tags must all match', () => {
    const q = filterToSearchQuery({ q: 'ライブ', tags: ['ボカロ'] });
    expect(q.q).toBe('ライブ');
    expect(q.targets).toEqual(['title', 'tags']);
    expect(q.jsonFilter).toEqual({ type: 'equal', field: 'tagsExact', value: 'ボカロ' });
  });

  test('duration becomes snapshot search filters and the uploader is not sent', () => {
    const q = filterToSearchQuery({
      q: 'a',
      uploaderId: '12345',
      minDuration: 60,
      maxDuration: 600,
    });
    expect(q.filters).toEqual([
      { field: 'lengthSeconds', op: 'gte', value: '60' },
      { field: 'lengthSeconds', op: 'lte', value: '600' },
    ]);
  });

  test('uploader conditions name a user or a channel', () => {
    expect(smartUploaderOf({ uploaderId: 'ch2632720', uploaderType: 'channel' })).toEqual({
      kind: 'channel',
      id: '2632720',
    });
    expect(smartUploaderOf({ uploaderId: ' 1 ' })).toEqual({ kind: 'user', id: '1' });
    expect(smartUploaderOf({ uploaderId: ' ' })).toBeNull();
  });

  test('uploader lists are sorted with the matching owner list key', () => {
    expect(ownerListSort({})).toEqual({ key: 'viewCount', order: 'desc' });
    expect(ownerListSort({ sortBy: 'posted_at', sortOrder: 'asc' })).toEqual({
      key: 'registeredAt',
      order: 'asc',
    });
    expect(ownerListSort({ sortBy: 'duration_sec' }).key).toBe('duration');
  });

  test('sort maps to snapshot search field names', () => {
    const q = filterToSearchQuery({ q: 'a', sortBy: 'view_count', sortOrder: 'desc' });
    expect(q.sort).toEqual({ field: 'viewCounter', direction: 'desc' });
  });

  test('legacy local-only sort fields fall back to default online sort', () => {
    for (const stale of ['downloaded_at', 'title', 'play_count', 'last_played_at', 'random']) {
      const q = filterToSearchQuery({ q: 'a', sortBy: stale, sortOrder: 'desc' });
      expect(q.sort).toEqual({ field: 'viewCounter', direction: 'desc' });
    }
  });

  test('missing sortBy still emits a sort (snapshot search requires _sort)', () => {
    const q = filterToSearchQuery({ q: 'a' });
    expect(q.sort).toBeDefined();
    expect(q.sort?.field).toBe('viewCounter');
  });

  test('limit is capped to snapshot search max (100)', () => {
    const q = filterToSearchQuery({ q: 'a', limit: 500 });
    expect(q.limit).toBeLessThanOrEqual(100);
  });

  test('limit honors user value when small', () => {
    const q = filterToSearchQuery({ q: 'a', limit: 25 });
    expect(q.limit).toBe(25);
  });

  test('empty filter yields empty q (caller surfaces a UX error)', () => {
    const q = filterToSearchQuery({});
    expect(q.q).toBe('');
  });
});
