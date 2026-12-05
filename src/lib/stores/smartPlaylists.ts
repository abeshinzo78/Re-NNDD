import type { FilterClause, SearchField, SearchQuery, SearchTarget, SortSpec } from '$lib/api';
import { createPersistedCollection } from './persistedStore';

const KEY = 'nndd:smart-playlists';

export type SmartPlaylistFilter = {
  q?: string;
  tags?: string[];
  tagsAny?: string[];
  uploaderId?: string;
  uploaderType?: 'user' | 'channel';
  minDuration?: number;
  maxDuration?: number;
  sortBy?: string;
  sortOrder?: 'asc' | 'desc';
  limit?: number;
};

export const ONLINE_SORT_BY_VALUES = [
  'posted_at',
  'view_count',
  'comment_count',
  'mylist_count',
  'duration_sec',
] as const;

export type OnlineSortBy = (typeof ONLINE_SORT_BY_VALUES)[number];

export function isOnlineSortBy(v: string | undefined): v is OnlineSortBy {
  return typeof v === 'string' && (ONLINE_SORT_BY_VALUES as readonly string[]).includes(v);
}

export type SmartPlaylist = {
  id: string;
  name: string;
  description?: string;
  createdAt: number;
  updatedAt: number;
  filter: SmartPlaylistFilter;
};

const {
  read,
  write,
  subscribe: subscribeSmartPlaylists,
  getById: getSmartPlaylist,
} = createPersistedCollection<SmartPlaylist>({
  key: KEY,
  validate: (parsed) =>
    Array.isArray(parsed)
      ? (parsed as SmartPlaylist[]).filter(
          (p) => p && typeof p.id === 'string' && typeof p.name === 'string',
        )
      : [],
  safe: true,
});
export { subscribeSmartPlaylists, getSmartPlaylist };

export function listSmartPlaylists(): SmartPlaylist[] {
  return read();
}

function newId(): string {
  return `sp_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 8)}`;
}

export function createSmartPlaylist(
  name: string,
  filter: SmartPlaylistFilter,
  description?: string,
): SmartPlaylist {
  const list = read();
  const now = Date.now();
  const p: SmartPlaylist = {
    id: newId(),
    name: name.trim() || '無題のスマートプレイリスト',
    description: description?.trim() || undefined,
    createdAt: now,
    updatedAt: now,
    filter: normalizeFilter(filter),
  };
  list.unshift(p);
  write(list);
  return p;
}

export function updateSmartPlaylist(
  id: string,
  patch: Partial<Pick<SmartPlaylist, 'name' | 'description' | 'filter'>>,
): SmartPlaylist | undefined {
  const list = read();
  const p = list.find((x) => x.id === id);
  if (!p) return undefined;
  if (patch.name != null) p.name = patch.name.trim() || p.name;
  if (patch.description !== undefined) p.description = patch.description.trim() || undefined;
  if (patch.filter != null) p.filter = normalizeFilter(patch.filter);
  p.updatedAt = Date.now();
  write(list);
  return p;
}

export function deleteSmartPlaylist(id: string): boolean {
  const list = read();
  const before = list.length;
  const next = list.filter((p) => p.id !== id);
  if (next.length === before) return false;
  write(next);
  return true;
}

export function normalizeFilter(f: SmartPlaylistFilter): SmartPlaylistFilter {
  const out: SmartPlaylistFilter = {};
  if (f.q && f.q.trim()) out.q = f.q.trim();
  if (Array.isArray(f.tags)) {
    const cleaned = Array.from(new Set(f.tags.map((t) => t.trim()).filter((t) => t.length > 0)));
    if (cleaned.length > 0) out.tags = cleaned;
  }
  if (Array.isArray(f.tagsAny)) {
    const cleaned = Array.from(new Set(f.tagsAny.map((t) => t.trim()).filter((t) => t.length > 0)));
    if (cleaned.length > 0) out.tagsAny = cleaned;
  }
  if (f.uploaderId && f.uploaderId.trim()) {
    out.uploaderId = f.uploaderId.trim();
    if (f.uploaderType === 'channel' || f.uploaderType === 'user')
      out.uploaderType = f.uploaderType;
  }
  if (Number.isFinite(f.minDuration) && (f.minDuration as number) > 0)
    out.minDuration = Math.floor(f.minDuration as number);
  if (Number.isFinite(f.maxDuration) && (f.maxDuration as number) > 0)
    out.maxDuration = Math.floor(f.maxDuration as number);
  if (f.sortBy && isOnlineSortBy(f.sortBy.trim())) out.sortBy = f.sortBy.trim();
  if (f.sortOrder === 'asc' || f.sortOrder === 'desc') out.sortOrder = f.sortOrder;
  if (Number.isFinite(f.limit) && (f.limit as number) > 0)
    out.limit = Math.floor(f.limit as number);
  return out;
}

function mapSortFieldToSearch(sortBy?: string): SearchField | null {
  switch (sortBy) {
    case 'posted_at':
      return 'startTime';
    case 'view_count':
      return 'viewCounter';
    case 'comment_count':
      return 'commentCounter';
    case 'mylist_count':
      return 'mylistCounter';
    case 'duration_sec':
      return 'lengthSeconds';
    default:
      return null;
  }
}

const DEFAULT_SORT: SortSpec = { field: 'viewCounter', direction: 'desc' };

const SEARCH_MAX_LIMIT = 100;

export function filterToSearchQuery(f: SmartPlaylistFilter): SearchQuery {
  const q = (f.q ?? '').trim();
  const andTags = (f.tags ?? []).filter((t) => t.length > 0);
  const orTags = (f.tagsAny ?? []).filter((t) => t.length > 0);

  let searchQ = '';
  let targets: SearchTarget[] = ['title'];
  const filters: FilterClause[] = [];

  if (q) {
    searchQ = q;
    targets = ['title', 'tags'];
    for (const t of andTags) {
      filters.push({ field: 'tagsExact', op: 'eq', value: t });
    }
  } else if (andTags.length > 0) {
    searchQ = andTags[0];
    targets = ['tagsExact'];
    for (const t of andTags.slice(1)) {
      filters.push({ field: 'tagsExact', op: 'eq', value: t });
    }
  } else if (orTags.length > 0) {
    searchQ = orTags.join(' OR ');
    targets = ['tagsExact'];
  }

  if (f.uploaderId) {
    const field: SearchField = f.uploaderType === 'channel' ? 'channelId' : 'userId';
    filters.push({ field, op: 'eq', value: f.uploaderId });
  }
  if (f.minDuration != null) {
    filters.push({ field: 'lengthSeconds', op: 'gte', value: String(f.minDuration) });
  }
  if (f.maxDuration != null) {
    filters.push({ field: 'lengthSeconds', op: 'lte', value: String(f.maxDuration) });
  }

  const fields: SearchField[] = [
    'contentId',
    'title',
    'viewCounter',
    'commentCounter',
    'mylistCounter',
    'lengthSeconds',
    'thumbnailUrl',
    'startTime',
    'tags',
    'userId',
    'channelId',
  ];

  const sortField = mapSortFieldToSearch(f.sortBy);
  const sort: SortSpec = sortField
    ? { field: sortField, direction: f.sortOrder ?? 'desc' }
    : DEFAULT_SORT;

  const requested = f.limit;
  const limit =
    requested != null && Number.isFinite(requested) && requested > 0
      ? Math.min(SEARCH_MAX_LIMIT, Math.floor(requested))
      : SEARCH_MAX_LIMIT;

  return {
    q: searchQ,
    targets,
    fields,
    filters,
    sort,
    limit,
    offset: 0,
  };
}

export function summarizeFilter(f: SmartPlaylistFilter): string {
  const parts: string[] = [];
  if (f.q) parts.push(`"${f.q}"`);
  if (f.tags?.length) parts.push(`タグAND: ${f.tags.join(', ')}`);
  if (f.tagsAny?.length) parts.push(`タグOR: ${f.tagsAny.join(', ')}`);
  if (f.uploaderId)
    parts.push(`${f.uploaderType === 'channel' ? 'チャンネル' : '投稿者'}:${f.uploaderId}`);
  if (f.minDuration != null) parts.push(`${f.minDuration}s〜`);
  if (f.maxDuration != null) parts.push(`〜${f.maxDuration}s`);
  if (isOnlineSortBy(f.sortBy)) parts.push(`順:${f.sortBy} ${f.sortOrder ?? 'desc'}`);
  if (f.limit) parts.push(`上限 ${f.limit}`);
  return parts.length === 0 ? '条件なし (全件)' : parts.join(' / ');
}
