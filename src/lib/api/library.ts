import { invoke } from '@tauri-apps/api/core';
import type { PlayerComment } from '../player/types';
import type { Paged } from './owner';
import type { VideoTagInfo } from './watch';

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

export const dtoToPlayerComment = (c: LocalPlayerCommentDto): PlayerComment => ({
  ...c,
  userId: c.userId ?? undefined,
  postedAt: c.postedAt ?? undefined,
  nicoruCount: c.nicoruCount ?? undefined,
  score: c.score ?? undefined,
});

export type LibraryTagDto = VideoTagInfo;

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

type OffsetPage<T> = Paged<T> & { offset: number; limit: number };

export type QueryResult = OffsetPage<LibraryVideoRow>;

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

export const queryLibraryVideos = async (q: LibraryQueryParams) =>
  invoke<QueryResult>('query_library_videos', { q });
export const getLibraryStats = async () => invoke<LibraryStats>('get_library_stats');
export const listLibraryTags = async () => invoke<string[]>('list_library_tags');
export const listLibraryResolutions = async () => invoke<string[]>('list_library_resolutions');

export type CommentSearchHit = {
  videoId: string;
  videoTitle: string;
  commentNo: number;
  vposMs: number;
  content: string;
  userHash: string | null;
  postedAt: number | null;
};

export type CommentSearchResult = OffsetPage<CommentSearchHit>;

export const searchLibraryComments = async (query: string, offset?: number, limit?: number) =>
  invoke<CommentSearchResult>('search_library_comments', {
    query,
    offset: offset ?? 0,
    limit: limit ?? 50,
  });

export type UploaderInfo = {
  uploaderId: string;
  uploaderName: string | null;
  videoCount: number;
  totalDurationSec: number;
  uploaderType: string | null;
};

export const listLibraryUploaders = async (limit?: number) =>
  invoke<UploaderInfo[]>('list_library_uploaders', { limit: limit ?? 50 });
export const prepareLocalPlayback = async (videoId: string, snapshotId?: number | null) =>
  invoke<LocalPlaybackPayload | null>('prepare_local_playback', {
    videoId,
    snapshotId: snapshotId ?? null,
  });

export type CommentSnapshotRow = {
  id: number;
  videoId: string;
  takenAt: number;
  isInitial: boolean;
  commentCount: number;
  note: string | null;
};

export const listCommentSnapshots = async (videoId: string) =>
  invoke<CommentSnapshotRow[]>('list_comment_snapshots', { videoId });
export const loadSnapshotComments = async (snapshotId: number) =>
  invoke<LocalPlayerCommentDto[]>('load_snapshot_comments', { snapshotId });
export const deleteCommentSnapshot = async (snapshotId: number) =>
  invoke<boolean>('delete_comment_snapshot', { snapshotId });
export const updateSnapshotNote = async (snapshotId: number, note: string | null) =>
  invoke<boolean>('update_snapshot_note', { snapshotId, note });
export const refetchVideoComments = async (videoId: string) =>
  invoke<number>('refetch_video_comments', { videoId });
export const remuxLocalVideo = async (videoId: string) =>
  invoke<string>('remux_local_video', { videoId });
export const localVideoUrl = async (videoId: string) =>
  invoke<string>('local_video_url', { videoId });
export const localAudioUrl = async (videoId: string) =>
  invoke<string>('local_audio_url', { videoId });
export const deleteLibraryVideo = async (videoId: string) =>
  void (await invoke('delete_library_video', { videoId }));
export const cleanupStorage = async () => invoke<number>('cleanup_storage');
export const extractVideoFrame = async (videoId: string, seekSec: number) =>
  invoke<string | null>('extract_video_frame', { videoId, seekSec });
