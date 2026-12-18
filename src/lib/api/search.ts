import { invoke } from '@tauri-apps/api/core';

export type SearchTarget = 'title' | 'description' | 'tags' | 'tagsExact';

export type SearchField =
  | 'contentId'
  | 'title'
  | 'description'
  | 'userId'
  | 'channelId'
  | 'viewCounter'
  | 'mylistCounter'
  | 'likeCounter'
  | 'lengthSeconds'
  | 'thumbnailUrl'
  | 'startTime'
  | 'lastResBody'
  | 'commentCounter'
  | 'lastCommentTime'
  | 'categoryTags'
  | 'tags'
  | 'tagsExact'
  | 'genre'
  | 'genreKeyword'
  | 'contentType';

export type FilterOp = 'eq' | 'gt' | 'gte' | 'lt' | 'lte';

export type FilterClause = {
  field: SearchField;
  op: FilterOp;
  value: string;
};

export type JsonFilter =
  | { type: 'equal'; field: SearchField; value: string }
  | { type: 'and' | 'or'; filters: JsonFilter[] };

export type SortDirection = 'asc' | 'desc';

export type SortSpec = {
  field: SearchField;
  direction: SortDirection;
};

export type SearchQuery = {
  q: string;
  targets: SearchTarget[];
  fields?: SearchField[];
  filters?: FilterClause[];
  jsonFilter?: JsonFilter;
  sort?: SortSpec;
  offset?: number;
  limit?: number;
  context?: string;
};

export type SearchHit = {
  contentId?: string;
  title?: string;
  description?: string;
  userId?: number;
  channelId?: number;
  viewCounter?: number;
  mylistCounter?: number;
  likeCounter?: number;
  lengthSeconds?: number;
  thumbnailUrl?: string;
  startTime?: string;
  lastResBody?: string;
  commentCounter?: number;
  lastCommentTime?: string;
  categoryTags?: string;
  tags?: string;
  genre?: string;
  contentType?: string;
};

export type SearchResponse = {
  meta: {
    status: number;
    totalCount?: number;
    id: string;
  };
  data: SearchHit[];
};

export type SearchEngine = 'snapshot' | 'nvapi';

export const searchVideosOnline = async (query: SearchQuery, engine: SearchEngine = 'snapshot') =>
  invoke<SearchResponse>('search_videos_online', { query, engine });
export const fetchSearchSuggestions = async (query: string) =>
  invoke<string[]>('fetch_search_suggestions', { query });
