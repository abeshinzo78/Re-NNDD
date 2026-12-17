import type { SearchEngine, SearchField, SearchQuery, SearchTarget } from '$lib/api';
import type { SortKey } from '$lib/stores/searchState';

export const SEARCH_RESULT_FIELDS: SearchField[] = [
  'contentId',
  'title',
  'viewCounter',
  'commentCounter',
  'mylistCounter',
  'lengthSeconds',
  'thumbnailUrl',
  'startTime',
  'tags',
  'genre',
  'userId',
  'channelId',
];

export type SearchOptions = {
  query: string;
  targets: Iterable<SearchTarget>;
  sortField: SortKey;
  sortDir: 'asc' | 'desc';
  limit: number;
  engine: SearchEngine;
};

export function rerankByPopularity(opts: Pick<SearchOptions, 'sortField' | 'engine'>): boolean {
  return opts.sortField === 'popularity' && opts.engine !== 'nvapi';
}

export function apiSort(
  opts: Pick<SearchOptions, 'sortField' | 'sortDir' | 'engine'>,
): { field: SearchField; direction: 'asc' | 'desc' } | undefined {
  if (opts.sortField === 'popularity') {
    if (opts.engine === 'nvapi') return undefined;
    return { field: 'viewCounter', direction: 'desc' };
  }
  return { field: opts.sortField, direction: opts.sortDir };
}

export function buildSearchQuery(opts: SearchOptions): SearchQuery {
  const apiLimit = rerankByPopularity(opts) ? Math.min(opts.limit * 3, 100) : opts.limit;
  return {
    q: opts.query,
    targets: Array.from(opts.targets),
    fields: [...SEARCH_RESULT_FIELDS],
    sort: apiSort(opts),
    limit: apiLimit,
    offset: 0,
  };
}
