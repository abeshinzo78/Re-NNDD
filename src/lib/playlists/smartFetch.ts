import {
  fetchUserVideos,
  searchVideosOnline,
  type JsonFilter,
  type SearchHit,
  type SearchQuery,
  type SortSpec,
  type UserVideoItem,
  type UserVideosResponse,
} from '$lib/api';
import {
  filterToSearchQuery,
  ownerListSort,
  smartUploaderOf,
  type SmartPlaylistFilter,
  type SmartUploader,
} from '$lib/stores/smartPlaylists';

export const SMART_PLAYLIST_MAX_ITEMS = 500;
const SEARCH_PAGE_SIZE = 100;
const OWNER_PAGE_SIZE = 100;
const MAX_OWNER_PAGES = 25;
const ID_BATCH_SIZE = 40;

export type SmartFetchApi = {
  searchVideosOnline: (query: SearchQuery) => Promise<{
    meta: { totalCount?: number };
    data: SearchHit[];
  }>;
  fetchUserVideos: (
    ownerKind: string,
    ownerId: string,
    page: number,
    pageSize: number,
    sortKey: string,
    sortOrder: string,
  ) => Promise<UserVideosResponse>;
};

export type SmartFetchResult = { items: SearchHit[]; totalCount: number };

const defaultApi: SmartFetchApi = {
  searchVideosOnline: (query) => searchVideosOnline(query),
  fetchUserVideos,
};

export async function fetchSmartPlaylistItems(
  f: SmartPlaylistFilter,
  api: SmartFetchApi = defaultApi,
): Promise<SmartFetchResult | null> {
  const uploader = smartUploaderOf(f);
  const query = filterToSearchQuery(f);
  const limit = f.limit ?? SMART_PLAYLIST_MAX_ITEMS;
  if (!uploader) return query.q ? searchAll(api, query, limit) : null;
  if (!query.q) return listUploaderVideos(api, uploader, f, limit);
  return searchUploaderVideos(api, uploader, f, query, limit);
}

async function searchAll(
  api: SmartFetchApi,
  baseQuery: SearchQuery,
  target: number,
): Promise<SmartFetchResult> {
  const collected: SearchHit[] = [];
  let offset = 0;
  let total = 0;
  while (true) {
    const remaining = target - collected.length;
    if (remaining <= 0) break;
    const pageSize = Math.min(SEARCH_PAGE_SIZE, remaining);
    const resp = await api.searchVideosOnline({ ...baseQuery, limit: pageSize, offset });
    total = resp.meta.totalCount ?? collected.length + resp.data.length;
    collected.push(...resp.data);
    if (resp.data.length < pageSize) break;
    if (collected.length >= total) break;
    offset += resp.data.length;
  }
  return { items: collected, totalCount: total };
}

async function readUploaderVideos(
  api: SmartFetchApi,
  uploader: SmartUploader,
  f: SmartPlaylistFilter,
  keep: (video: UserVideoItem) => boolean,
  limit: number,
): Promise<{ items: UserVideoItem[]; total: number }> {
  const { key, order } = ownerListSort(f);
  const items: UserVideoItem[] = [];
  let total = 0;
  let seen = 0;
  for (let page = 1; page <= MAX_OWNER_PAGES && items.length < limit; page++) {
    const resp = await api.fetchUserVideos(
      uploader.kind,
      uploader.id,
      page,
      OWNER_PAGE_SIZE,
      key,
      order,
    );
    total = resp.totalCount;
    if (resp.items.length === 0) break;
    seen += resp.items.length;
    items.push(...resp.items.filter(keep));
    if (seen >= total) break;
  }
  return { items, total };
}

async function listUploaderVideos(
  api: SmartFetchApi,
  uploader: SmartUploader,
  f: SmartPlaylistFilter,
  limit: number,
): Promise<SmartFetchResult> {
  const durationFiltered = f.minDuration != null || f.maxDuration != null;
  const fits = (sec: number | undefined) =>
    (f.minDuration == null || (sec != null && sec >= f.minDuration)) &&
    (f.maxDuration == null || (sec != null && sec <= f.maxDuration));
  const { items, total } = await readUploaderVideos(
    api,
    uploader,
    f,
    (v) => fits(v.lengthSeconds),
    limit,
  );
  return {
    items: items.slice(0, limit),
    totalCount: durationFiltered ? items.length : total,
  };
}

async function searchUploaderVideos(
  api: SmartFetchApi,
  uploader: SmartUploader,
  f: SmartPlaylistFilter,
  query: SearchQuery,
  limit: number,
): Promise<SmartFetchResult> {
  const { items: videos } = await readUploaderVideos(api, uploader, f, () => true, Infinity);
  const ids = videos.map((v) => v.contentId).filter((id) => !!id);
  const matched: SearchHit[] = [];
  for (let i = 0; i < ids.length; i += ID_BATCH_SIZE) {
    const idFilter: JsonFilter = {
      type: 'or',
      filters: ids
        .slice(i, i + ID_BATCH_SIZE)
        .map((value) => ({ type: 'equal', field: 'contentId', value })),
    };
    const resp = await api.searchVideosOnline({
      ...query,
      jsonFilter: query.jsonFilter
        ? { type: 'and', filters: [query.jsonFilter, idFilter] }
        : idFilter,
      limit: SEARCH_PAGE_SIZE,
      offset: 0,
    });
    matched.push(...resp.data);
  }
  return {
    items: sortHits(matched, query.sort).slice(0, limit),
    totalCount: matched.length,
  };
}

function sortHits(hits: SearchHit[], sort: SortSpec | undefined): SearchHit[] {
  if (!sort) return hits;
  const key = sort.field as keyof SearchHit;
  const sign = sort.direction === 'asc' ? 1 : -1;
  return [...hits].sort((a, b) => {
    const x = a[key];
    const y = b[key];
    if (x == null || y == null) return x == null ? (y == null ? 0 : 1) : -1;
    return x < y ? -sign : x > y ? sign : 0;
  });
}
