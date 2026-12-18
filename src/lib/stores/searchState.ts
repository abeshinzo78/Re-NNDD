import type { SearchEngine, SearchHit, SearchResponse, SearchTarget } from '$lib/api';
import { readJson, writeJsonSafe } from './localStorageJson';

export type SortKey =
  | 'popularity'
  | 'viewCounter'
  | 'commentCounter'
  | 'mylistCounter'
  | 'startTime'
  | 'lengthSeconds';

export type SearchState = {
  query: string;
  targets: SearchTarget[];
  sortField: SortKey;
  sortDir: 'asc' | 'desc';
  limit: number;
  engine?: SearchEngine;
  response: SearchResponse | null;
  lastQuery: string | null;
  scrollY: number;
};

const KEY = 'nndd:lastSearch';

export const loadSearchState = () => readJson<SearchState | null>(KEY, () => null, undefined, true);
export const saveSearchState = (state: SearchState): void => void writeJsonSafe(KEY, state, true);

export function popularityScore(hit: SearchHit): number {
  const v = hit.viewCounter ?? 0;
  const m = hit.mylistCounter ?? 0;
  const c = hit.commentCounter ?? 0;
  const raw = v * 1 + m * 200 + c * 20;

  const nowSec = Math.floor(Date.now() / 1000);
  let postedSec = 0;
  if (hit.startTime) {
    postedSec = Math.floor(new Date(hit.startTime).getTime() / 1000);
  }
  const ageSec = Math.max(nowSec - postedSec, 0);
  const decay = 1 / (1 + ageSec / (60 * 86400));
  return raw * decay;
}

export function sortByPopularity(hits: SearchHit[]): SearchHit[] {
  return [...hits].sort((a, b) => popularityScore(b) - popularityScore(a));
}
