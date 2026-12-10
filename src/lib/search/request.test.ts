import { describe, expect, test } from 'vitest';
import { apiSort, buildSearchQuery, rerankByPopularity, SEARCH_RESULT_FIELDS } from './request';

const base = {
  query: '初音ミク',
  targets: new Set(['title', 'tags'] as const),
  sortField: 'popularity' as const,
  sortDir: 'desc' as const,
  limit: 20,
  engine: 'snapshot' as const,
};

describe('search request', () => {
  test('popularity is re-ranked locally only for the snapshot API', () => {
    expect(rerankByPopularity(base)).toBe(true);
    expect(rerankByPopularity({ ...base, engine: 'nvapi' })).toBe(false);
    expect(rerankByPopularity({ ...base, sortField: 'viewCounter' })).toBe(false);
  });

  test('apiSort', () => {
    expect(apiSort(base)).toEqual({ field: 'viewCounter', direction: 'desc' });
    expect(apiSort({ ...base, engine: 'nvapi' })).toBeUndefined();
    expect(apiSort({ ...base, sortField: 'startTime', sortDir: 'asc' })).toEqual({
      field: 'startTime',
      direction: 'asc',
    });
  });

  test('buildSearchQuery fetches extra hits when re-ranking', () => {
    expect(buildSearchQuery(base)).toEqual({
      q: '初音ミク',
      targets: ['title', 'tags'],
      fields: SEARCH_RESULT_FIELDS,
      sort: { field: 'viewCounter', direction: 'desc' },
      limit: 60,
      offset: 0,
    });
    expect(buildSearchQuery({ ...base, limit: 50 }).limit).toBe(100);
    expect(buildSearchQuery({ ...base, sortField: 'lengthSeconds' }).limit).toBe(20);
    expect(buildSearchQuery({ ...base, engine: 'nvapi' })).toMatchObject({
      sort: undefined,
      limit: 20,
    });
  });

  test('the field list is not shared between requests', () => {
    const q = buildSearchQuery(base);
    expect(q.fields).not.toBe(SEARCH_RESULT_FIELDS);
  });
});
