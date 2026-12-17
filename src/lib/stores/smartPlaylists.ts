import type {
  FilterClause,
  JsonFilter,
  SearchField,
  SearchQuery,
  SearchTarget,
  SortSpec,
} from '$lib/api';
import { pick } from '$lib/format';
import { createPersistedCollection, rand36 } from './persistedStore';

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
  read: listSmartPlaylists,
  write,
  subscribe: subscribeSmartPlaylists,
  getById: getSmartPlaylist,
  edit,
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
export { subscribeSmartPlaylists, getSmartPlaylist, listSmartPlaylists };

export function createSmartPlaylist(
  name: string,
  filter: SmartPlaylistFilter,
  description?: string,
): SmartPlaylist {
  const list = listSmartPlaylists();
  const now = Date.now();
  const p: SmartPlaylist = {
    id: `sp_${Date.now().toString(36)}_${rand36()}`,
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

export const updateSmartPlaylist = (
  id: string,
  patch: Partial<Pick<SmartPlaylist, 'name' | 'description' | 'filter'>>,
): SmartPlaylist | undefined =>
  edit(id, (p) => {
    if (patch.name != null) p.name = patch.name.trim() || p.name;
    if (patch.description !== undefined) p.description = patch.description.trim() || undefined;
    if (patch.filter != null) p.filter = normalizeFilter(patch.filter);
  });

export function deleteSmartPlaylist(id: string): boolean {
  const list = listSmartPlaylists();
  const next = list.filter((p) => p.id !== id);
  if (next.length === list.length) return false;
  write(next);
  return true;
}

export const cleanList = (xs: string[]) =>
  Array.from(new Set(xs.map((t) => t.trim()).filter((t) => t.length > 0)));

export function normalizeFilter(f: SmartPlaylistFilter): SmartPlaylistFilter {
  const out: SmartPlaylistFilter = {};
  if (f.q && f.q.trim()) out.q = f.q.trim();
  for (const k of ['tags', 'tagsAny'] as const) {
    const v = f[k];
    const cleaned = Array.isArray(v) ? cleanList(v) : [];
    if (cleaned.length > 0) out[k] = cleaned;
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

const SORT_FIELD_TO_SEARCH = {
  posted_at: 'startTime',
  view_count: 'viewCounter',
  comment_count: 'commentCounter',
  mylist_count: 'mylistCounter',
  duration_sec: 'lengthSeconds',
} as const;

const DEFAULT_SORT: SortSpec = { field: 'viewCounter', direction: 'desc' };

const SEARCH_MAX_LIMIT = 100;

const tagEqual = (value: string): JsonFilter => ({ type: 'equal', field: 'tagsExact', value });

export function filterToSearchQuery(f: SmartPlaylistFilter): SearchQuery {
  const q = (f.q ?? '').trim();
  const andTags = (f.tags ?? []).filter((t) => t.length > 0);
  const orTags = (f.tagsAny ?? []).filter((t) => t.length > 0);

  let searchQ = '';
  let targets: SearchTarget[] = ['title'];
  const filters: FilterClause[] = [];
  const tagFilters: JsonFilter[] = [];

  if (q) {
    searchQ = q;
    targets = ['title', 'tags'];
  } else if (andTags.length > 0) {
    searchQ = andTags[0];
    targets = ['tagsExact'];
  } else if (orTags.length > 0) {
    searchQ = orTags.join(' OR ');
    targets = ['tagsExact'];
  }
  for (const t of q ? andTags : andTags.slice(1)) {
    tagFilters.push(tagEqual(t));
  }
  if (orTags.length > 0 && (q || andTags.length > 0)) {
    tagFilters.push({ type: 'or', filters: orTags.map(tagEqual) });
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

  const sortField: SearchField | null = pick(SORT_FIELD_TO_SEARCH, f.sortBy, null);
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
    jsonFilter:
      tagFilters.length === 0
        ? undefined
        : tagFilters.length === 1
          ? tagFilters[0]
          : { type: 'and', filters: tagFilters },
    sort,
    limit,
    offset: 0,
  };
}

export type SmartUploader = { kind: 'user' | 'channel'; id: string };

export function smartUploaderOf(f: SmartPlaylistFilter): SmartUploader | null {
  const id = f.uploaderId?.trim();
  if (!id) return null;
  return f.uploaderType === 'channel'
    ? { kind: 'channel', id: id.replace(/^ch/i, '') }
    : { kind: 'user', id };
}

const SORT_FIELD_TO_OWNER_LIST = {
  posted_at: 'registeredAt',
  view_count: 'viewCount',
  comment_count: 'commentCount',
  mylist_count: 'mylistCount',
  duration_sec: 'duration',
} as const;

export function ownerListSort(f: SmartPlaylistFilter): { key: string; order: 'asc' | 'desc' } {
  return {
    key: pick(SORT_FIELD_TO_OWNER_LIST, f.sortBy, 'viewCount'),
    order: f.sortOrder ?? 'desc',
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
