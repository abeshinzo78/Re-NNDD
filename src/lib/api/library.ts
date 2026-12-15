import { invoke } from '@tauri-apps/api/core';
import type { PlayerComment } from '../player/types';

export type LocalPlayerCommentDto = {
  id: string;
  no: number;
  vposMs: number;
  content: string;
  mail: string;
  commands: string[];
  userId: string | null;
  postedAt: string | null;
  fork: string;
  isOwner: boolean;
  nicoruCount: number | null;
  score: number | null;
};

export function dtoToPlayerComment(c: LocalPlayerCommentDto): PlayerComment {
  return {
    id: c.id,
    no: c.no,
    vposMs: c.vposMs,
    content: c.content,
    mail: c.mail,
    commands: c.commands,
    userId: c.userId ?? undefined,
    postedAt: c.postedAt ?? undefined,
    fork: c.fork,
    isOwner: c.isOwner,
    nicoruCount: c.nicoruCount ?? undefined,
    score: c.score ?? undefined,
  };
}

export type LibraryTagDto = {
  name: string;
  isLocked: boolean;
};

export type LocalPlaybackPayload = {
  videoId: string;
  title: string;
  description: string | null;
  durationSec: number;
  uploaderId: string | null;
  uploaderName: string | null;
  uploaderType: string | null;
  viewCount: number | null;
  commentCount: number | null;
  mylistCount: number | null;
  postedAt: number | null;
  thumbnailUrl: string | null;
  tags: LibraryTagDto[];
  localVideoPath: string;
  localAudioPath: string | null;
  localThumbnailPath: string | null;
  comments: LocalPlayerCommentDto[];
  isShort: boolean;
};

export type LibraryQueryParams = {
  q?: string;
  tags?: string[];
  tagsAny?: string[];
  uploaderId?: string;
  uploaderType?: string;
  minDuration?: number;
  maxDuration?: number;
  resolution?: string;
  isShort?: boolean;
  sortBy?: string;
  sortOrder?: 'asc' | 'desc';
  randomSeed?: number;
  offset?: number;
  limit?: number;
};

export type LibraryVideoRow = {
  id: string;
  title: string;
  description: string | null;
  uploaderId: string | null;
  uploaderName: string | null;
  uploaderType: string | null;
  category: string | null;
  durationSec: number;
  postedAt: number | null;
  viewCount: number | null;
  commentCount: number | null;
  mylistCount: number | null;
  thumbnailUrl: string | null;
  videoPath: string | null;
  resolution: string | null;
  downloadedAt: number | null;
  playCount: number;
  lastPlayedAt: number | null;
  tags: string[];
  localThumbnailPath: string | null;
  isShort: boolean;
};

export type QueryResult = {
  items: LibraryVideoRow[];
  totalCount: number;
  offset: number;
  limit: number;
};

export type TagCount = {
  name: string;
  count: number;
};

export type ResolutionCount = {
  resolution: string;
  count: number;
};

export type LibraryStats = {
  totalVideos: number;
  totalDurationSec: number;
  totalComments: number;
  uniqueUploaders: number;
  uniqueTags: number;
  topTags: TagCount[];
  resolutionDistribution: ResolutionCount[];
};

export async function queryLibraryVideos(q: LibraryQueryParams): Promise<QueryResult> {
  return invoke<QueryResult>('query_library_videos', { q });
}

export async function getLibraryStats(): Promise<LibraryStats> {
  return invoke<LibraryStats>('get_library_stats');
}

export async function listLibraryTags(): Promise<string[]> {
  return invoke<string[]>('list_library_tags');
}

export async function listLibraryResolutions(): Promise<string[]> {
  return invoke<string[]>('list_library_resolutions');
}

export type CommentSearchHit = {
  videoId: string;
  videoTitle: string;
  commentNo: number;
  vposMs: number;
  content: string;
  userHash: string | null;
  postedAt: number | null;
};

export type CommentSearchResult = {
  items: CommentSearchHit[];
  totalCount: number;
  offset: number;
  limit: number;
};

export async function searchLibraryComments(
  query: string,
  offset?: number,
  limit?: number,
): Promise<CommentSearchResult> {
  return invoke<CommentSearchResult>('search_library_comments', {
    query,
    offset: offset ?? 0,
    limit: limit ?? 50,
  });
}

export type UploaderInfo = {
  uploaderId: string;
  uploaderName: string | null;
  videoCount: number;
  totalDurationSec: number;
  uploaderType: string | null;
};

export async function listLibraryUploaders(limit?: number): Promise<UploaderInfo[]> {
  return invoke<UploaderInfo[]>('list_library_uploaders', { limit: limit ?? 50 });
}

export async function prepareLocalPlayback(
  videoId: string,
  snapshotId?: number | null,
): Promise<LocalPlaybackPayload | null> {
  return invoke<LocalPlaybackPayload | null>('prepare_local_playback', {
    videoId,
    snapshotId: snapshotId ?? null,
  });
}

export type CommentSnapshotRow = {
  id: number;
  videoId: string;
  takenAt: number;
  isInitial: boolean;
  commentCount: number;
  note: string | null;
};

export async function listCommentSnapshots(videoId: string): Promise<CommentSnapshotRow[]> {
  return invoke<CommentSnapshotRow[]>('list_comment_snapshots', { videoId });
}

export async function loadSnapshotComments(snapshotId: number): Promise<LocalPlayerCommentDto[]> {
  return invoke<LocalPlayerCommentDto[]>('load_snapshot_comments', { snapshotId });
}

export async function deleteCommentSnapshot(snapshotId: number): Promise<boolean> {
  return invoke<boolean>('delete_comment_snapshot', { snapshotId });
}

export async function updateSnapshotNote(
  snapshotId: number,
  note: string | null,
): Promise<boolean> {
  return invoke<boolean>('update_snapshot_note', { snapshotId, note });
}

export async function refetchVideoComments(videoId: string): Promise<number> {
  return invoke<number>('refetch_video_comments', { videoId });
}

export async function remuxLocalVideo(videoId: string): Promise<string> {
  return invoke<string>('remux_local_video', { videoId });
}

export async function localVideoUrl(videoId: string): Promise<string> {
  return invoke<string>('local_video_url', { videoId });
}
export async function localAudioUrl(videoId: string): Promise<string> {
  return invoke<string>('local_audio_url', { videoId });
}

export async function deleteLibraryVideo(videoId: string): Promise<void> {
  await invoke('delete_library_video', { videoId });
}

export async function cleanupStorage(): Promise<number> {
  return invoke<number>('cleanup_storage');
}

export async function extractVideoFrame(videoId: string, seekSec: number): Promise<string | null> {
  return invoke<string | null>('extract_video_frame', { videoId, seekSec });
}
