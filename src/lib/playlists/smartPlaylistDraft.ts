import {
  isOnlineSortBy,
  type SmartPlaylist,
  type SmartPlaylistFilter,
} from '$lib/stores/smartPlaylists';

export type SmartPlaylistDraft = {
  name: string;
  description: string;
  q: string;
  tagsAnd: string;
  tagsOr: string;
  uploaderId: string;
  uploaderType: 'user' | 'channel';
  minDuration: number | null;
  maxDuration: number | null;
  sortBy: string;
  sortOrder: 'asc' | 'desc';
  limit: number | null;
};

export function draftFromPlaylist(target: SmartPlaylist | null): SmartPlaylistDraft {
  const f: SmartPlaylistFilter = target?.filter ?? {};
  return {
    name: target?.name ?? '',
    description: target?.description ?? '',
    q: f.q ?? '',
    tagsAnd: (f.tags ?? []).join(', '),
    tagsOr: (f.tagsAny ?? []).join(', '),
    uploaderId: f.uploaderId ?? '',
    uploaderType: f.uploaderType === 'channel' ? 'channel' : 'user',
    minDuration: f.minDuration ?? null,
    maxDuration: f.maxDuration ?? null,
    sortBy: isOnlineSortBy(f.sortBy) ? f.sortBy : 'posted_at',
    sortOrder: f.sortOrder ?? 'desc',
    limit: f.limit ?? null,
  };
}

export function parseCsv(s: string): string[] {
  return s
    .split(',')
    .map((t) => t.trim())
    .filter((t) => t.length > 0);
}

export function filterFromDraft(draft: SmartPlaylistDraft): SmartPlaylistFilter {
  return {
    q: draft.q,
    tags: parseCsv(draft.tagsAnd),
    tagsAny: parseCsv(draft.tagsOr),
    uploaderId: draft.uploaderId,
    uploaderType: draft.uploaderType,
    minDuration: draft.minDuration ?? undefined,
    maxDuration: draft.maxDuration ?? undefined,
    sortBy: draft.sortBy,
    sortOrder: draft.sortOrder,
    limit: draft.limit ?? undefined,
  };
}
