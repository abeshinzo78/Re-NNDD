import type { LibraryQueryParams } from '$lib/api';
import { isOnlineSortBy, type SmartPlaylistFilter } from './smartPlaylists';

export type LibrarySearchMode = 'videos' | 'comments';

export const LIBRARY_SORT_KEYS = [
  'downloaded_at',
  'posted_at',
  'title',
  'view_count',
  'mylist_count',
  'comment_count',
  'duration_sec',
  'play_count',
  'last_played_at',
  'random',
] as const;

export type LibrarySortKey = (typeof LIBRARY_SORT_KEYS)[number];

export type LibrarySortOption = {
  value: LibrarySortKey;
  label: string;
};

export const LIBRARY_SORT_OPTIONS: readonly LibrarySortOption[] = [
  { value: 'downloaded_at', label: 'DL 日時' },
  { value: 'posted_at', label: '投稿日' },
  { value: 'title', label: 'タイトル' },
  { value: 'view_count', label: '再生数' },
  { value: 'mylist_count', label: 'マイリスト数' },
  { value: 'comment_count', label: 'コメント数' },
  { value: 'duration_sec', label: '再生時間' },
  { value: 'play_count', label: 'ライブラリ再生回数' },
  { value: 'last_played_at', label: '最終再生' },
  { value: 'random', label: 'ランダム' },
];

export function isLibrarySortKey(v: unknown): v is LibrarySortKey {
  return typeof v === 'string' && (LIBRARY_SORT_KEYS as readonly string[]).includes(v);
}

export const LIBRARY_PAGE_SIZES = [24, 48, 96, 200] as const;

export const COMMENT_SEARCH_MIN_CHARS = 3;

export type LibraryFilterState = {
  mode: LibrarySearchMode;
  q: string;
  tags: string[];
  uploaderId: string;
  uploaderType: string;
  resolution: string;
  isShort: boolean;
  minMinutes: string;
  maxMinutes: string;
  sortBy: LibrarySortKey;
  sortOrder: 'asc' | 'desc';
  randomSeed: number;
  pageSize: number;
  page: number;
};

export const DEFAULT_LIBRARY_FILTER: LibraryFilterState = {
  mode: 'videos',
  q: '',
  tags: [],
  uploaderId: '',
  uploaderType: '',
  resolution: '',
  isShort: false,
  minMinutes: '',
  maxMinutes: '',
  sortBy: 'downloaded_at',
  sortOrder: 'desc',
  randomSeed: 0,
  pageSize: 48,
  page: 0,
};

export const RANDOM_SEED_MAX = 2_147_483_646;

export function newRandomSeed(): number {
  return Math.floor(Math.random() * RANDOM_SEED_MAX) + 1;
}

export function minutesToSeconds(input: string): number | undefined {
  const trimmed = input.trim();
  if (!trimmed) return undefined;
  const minutes = Number(trimmed);
  if (!Number.isFinite(minutes) || minutes < 0) return undefined;
  return Math.round(minutes * 60);
}

export function secondsToMinutes(seconds: number | undefined | null): string {
  if (seconds == null || !Number.isFinite(seconds) || seconds < 0) return '';
  const minutes = seconds / 60;
  return Number.isInteger(minutes) ? String(minutes) : minutes.toFixed(1);
}

export function patchLibraryFilter(
  state: LibraryFilterState,
  patch: Partial<LibraryFilterState>,
): LibraryFilterState {
  const next = { ...state, ...patch };
  const touchesOnlyPage = Object.keys(patch).every((k) => k === 'page');
  if (!touchesOnlyPage) next.page = patch.page ?? 0;
  return next;
}

export function addTagFilter(state: LibraryFilterState, tag: string): LibraryFilterState {
  const name = tag.trim();
  if (!name || state.tags.includes(name)) return state;
  return patchLibraryFilter(state, { tags: [...state.tags, name] });
}

export function removeTagFilter(state: LibraryFilterState, tag: string): LibraryFilterState {
  if (!state.tags.includes(tag)) return state;
  return patchLibraryFilter(state, { tags: state.tags.filter((t) => t !== tag) });
}

export function clearLibraryFilters(state: LibraryFilterState): LibraryFilterState {
  return patchLibraryFilter(state, {
    tags: [],
    uploaderId: '',
    uploaderType: '',
    resolution: '',
    isShort: false,
    minMinutes: '',
    maxMinutes: '',
  });
}

export function activeFilterCount(state: LibraryFilterState): number {
  let n = state.tags.length;
  if (state.uploaderId) n++;
  if (state.resolution) n++;
  if (state.isShort) n++;
  if (minutesToSeconds(state.minMinutes) != null) n++;
  if (minutesToSeconds(state.maxMinutes) != null) n++;
  return n;
}

export function buildLibraryQuery(state: LibraryFilterState): LibraryQueryParams {
  const params: LibraryQueryParams = {
    sortBy: state.sortBy,
    sortOrder: state.sortOrder,
    limit: state.pageSize,
    offset: state.page * state.pageSize,
  };
  if (state.sortBy === 'random' && state.randomSeed > 0) params.randomSeed = state.randomSeed;
  const q = state.q.trim();
  if (q) params.q = q;
  if (state.tags.length > 0) params.tags = [...state.tags];
  if (state.uploaderId) {
    params.uploaderId = state.uploaderId;
    params.uploaderType = state.uploaderType;
  }
  if (state.resolution) params.resolution = state.resolution;
  if (state.isShort) params.isShort = true;
  const min = minutesToSeconds(state.minMinutes);
  if (min != null) params.minDuration = min;
  const max = minutesToSeconds(state.maxMinutes);
  if (max != null) params.maxDuration = max;
  return params;
}

export function toSmartPlaylistFilter(state: LibraryFilterState): SmartPlaylistFilter {
  const filter: SmartPlaylistFilter = {};
  const q = state.q.trim();
  if (q) filter.q = q;
  if (state.tags.length > 0) filter.tags = [...state.tags];
  if (state.uploaderId) {
    filter.uploaderId = state.uploaderId;
    if (state.uploaderType === 'channel' || state.uploaderType === 'user')
      filter.uploaderType = state.uploaderType;
  }
  const min = minutesToSeconds(state.minMinutes);
  if (min != null) filter.minDuration = min;
  const max = minutesToSeconds(state.maxMinutes);
  if (max != null) filter.maxDuration = max;
  filter.sortBy = state.sortBy;
  filter.sortOrder = state.sortOrder;
  return filter;
}

export function sortLabel(key: string): string {
  return LIBRARY_SORT_OPTIONS.find((o) => o.value === key)?.label ?? key;
}

export type SmartPlaylistSaveCheck = {
  canSave: boolean;
  dropped: string[];
  notes: string[];
};

export function checkSmartPlaylistSave(state: LibraryFilterState): SmartPlaylistSaveCheck {
  const online = toSmartPlaylistFilter(state);
  const dropped: string[] = [];
  if (state.resolution) dropped.push('解像度');
  if (state.isShort) dropped.push('ショート');
  if (minutesToSeconds(state.maxMinutes) === 0) dropped.push('最長 0 分');
  if (!isOnlineSortBy(state.sortBy)) dropped.push(`並び順「${sortLabel(state.sortBy)}」`);

  const notes: string[] = [];
  if (online.q) notes.push('キーワードの対象はタイトルとタグのみ (保存コメントは対象外)');
  if (state.uploaderId && state.uploaderType !== 'user' && state.uploaderType !== 'channel')
    notes.push('投稿者の種別が不明のため、ユーザー ID (userId) として検索します');
  return { canSave: !!(online.q || online.tags?.length), dropped, notes };
}

export function canSearchComments(q: string): boolean {
  return Array.from(q.trim()).length >= COMMENT_SEARCH_MIN_CHARS;
}

export function commentHitHref(videoId: string, vposMs: number): string {
  const sec = Number.isFinite(vposMs) ? Math.max(0, Math.floor(vposMs / 1000)) : 0;
  return `/library/${encodeURIComponent(videoId)}?from=library&t=${sec}`;
}

export function parseStartTime(raw: string | null): number | null {
  if (raw == null || raw.trim() === '') return null;
  const t = Number(raw);
  if (!Number.isFinite(t) || t < 0) return null;
  return Math.floor(t);
}

export function resultRangeLabel(totalCount: number, offset: number, shown: number): string {
  if (totalCount <= 0 || shown <= 0) return '0 件';
  const from = offset + 1;
  const to = offset + shown;
  return `${totalCount.toLocaleString('ja-JP')} 件中 ${from.toLocaleString('ja-JP')}–${to.toLocaleString('ja-JP')} 件`;
}

export function pageCount(totalCount: number, pageSize: number): number {
  if (pageSize <= 0) return 1;
  return Math.max(1, Math.ceil(Math.max(0, totalCount) / pageSize));
}

export function clampPage(state: LibraryFilterState, totalCount: number): LibraryFilterState {
  const last = pageCount(totalCount, state.pageSize) - 1;
  if (state.page <= last) return state;
  return { ...state, page: Math.max(0, last) };
}

export function summarizeLibraryFilter(state: LibraryFilterState): string {
  const parts: string[] = [];
  const q = state.q.trim();
  if (q) parts.push(`"${q}"`);
  if (state.tags.length > 0) parts.push(`タグ: ${state.tags.join(' + ')}`);
  if (state.uploaderId) parts.push(`投稿者: ${state.uploaderId}`);
  if (state.resolution) parts.push(state.resolution);
  if (state.isShort) parts.push('ショート');
  const min = minutesToSeconds(state.minMinutes);
  const max = minutesToSeconds(state.maxMinutes);
  if (min != null && max != null) parts.push(`${state.minMinutes}〜${state.maxMinutes} 分`);
  else if (min != null) parts.push(`${state.minMinutes} 分以上`);
  else if (max != null) parts.push(`${state.maxMinutes} 分以下`);
  return parts.length === 0 ? '条件なし' : parts.join(' / ');
}

const KEY = 'nndd:libraryQuery';

function toStringArray(v: unknown): string[] {
  if (!Array.isArray(v)) return [];
  const cleaned = v.filter((x): x is string => typeof x === 'string' && x.trim().length > 0);
  return Array.from(new Set(cleaned.map((x) => x.trim())));
}

function toNumericInput(v: unknown): string {
  if (typeof v === 'number' && Number.isFinite(v) && v >= 0) return String(v);
  if (typeof v !== 'string') return '';
  return minutesToSeconds(v) == null ? '' : v.trim();
}

export function normalizeLibraryFilter(raw: unknown): LibraryFilterState {
  if (!raw || typeof raw !== 'object') return { ...DEFAULT_LIBRARY_FILTER };
  const r = raw as Record<string, unknown>;
  const pageSize = LIBRARY_PAGE_SIZES.includes(r.pageSize as (typeof LIBRARY_PAGE_SIZES)[number])
    ? (r.pageSize as number)
    : DEFAULT_LIBRARY_FILTER.pageSize;
  const page =
    typeof r.page === 'number' && Number.isFinite(r.page) && r.page >= 0 ? Math.floor(r.page) : 0;
  const uploaderId = typeof r.uploaderId === 'string' ? r.uploaderId.trim() : '';
  const randomSeed =
    typeof r.randomSeed === 'number' &&
    Number.isFinite(r.randomSeed) &&
    r.randomSeed > 0 &&
    r.randomSeed <= RANDOM_SEED_MAX
      ? Math.floor(r.randomSeed)
      : 0;
  return {
    mode: r.mode === 'comments' ? 'comments' : 'videos',
    q: typeof r.q === 'string' ? r.q : '',
    tags: toStringArray(r.tags),
    uploaderId,
    uploaderType:
      uploaderId && (r.uploaderType === 'channel' || r.uploaderType === 'user')
        ? r.uploaderType
        : '',
    resolution: typeof r.resolution === 'string' ? r.resolution.trim() : '',
    isShort: r.isShort === true,
    minMinutes: toNumericInput(r.minMinutes),
    maxMinutes: toNumericInput(r.maxMinutes),
    sortBy: isLibrarySortKey(r.sortBy) ? r.sortBy : DEFAULT_LIBRARY_FILTER.sortBy,
    sortOrder: r.sortOrder === 'asc' ? 'asc' : 'desc',
    randomSeed,
    pageSize,
    page,
  };
}

export function loadLibraryFilter(): LibraryFilterState {
  if (typeof sessionStorage === 'undefined') return { ...DEFAULT_LIBRARY_FILTER };
  try {
    const raw = sessionStorage.getItem(KEY);
    if (!raw) return { ...DEFAULT_LIBRARY_FILTER };
    return normalizeLibraryFilter(JSON.parse(raw));
  } catch {
    return { ...DEFAULT_LIBRARY_FILTER };
  }
}

export function saveLibraryFilter(state: LibraryFilterState): void {
  if (typeof sessionStorage === 'undefined') return;
  try {
    sessionStorage.setItem(KEY, JSON.stringify(state));
  } catch {
    // quota / serialization error — 検索条件は捨てても致命的ではない
  }
}

export function clearLibraryFilter(): void {
  if (typeof sessionStorage === 'undefined') return;
  sessionStorage.removeItem(KEY);
}
