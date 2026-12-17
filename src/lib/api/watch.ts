import { invoke } from '@tauri-apps/api/core';
import type { NvCommentSetup, PlaybackPayload, PlayerComment } from '../player/types';
import type { NiconicoNgItemLike } from '../stores/ngRules';
import type { UserVideoItem } from './owner';

export const preparePlayback = async (videoId: string) =>
  invoke<PlaybackPayload>('prepare_playback', { videoId });
export const fetchVideoComments = async (nvComment: NvCommentSetup) =>
  invoke<PlayerComment[]>('fetch_video_comments', { nvComment });
export const issueHlsUrl = async (videoId: string) => invoke<string>('issue_hls_url', { videoId });

export type RelatedVideoItem = Partial<UserVideoItem>;

export const fetchRecommendedVideos = async (videoId: string, limit?: number) =>
  invoke<RelatedVideoItem[]>('fetch_related_videos', { videoId, limit });
export const recordWatchView = async (videoId: string, actionTrackId: string, isGuest?: boolean) =>
  void (await invoke('record_watch_view', { videoId, actionTrackId, isGuest: isGuest ?? null }));
export const saveNiconicoPlaybackPosition = async (videoId: string, seconds: number) =>
  void (await invoke('save_niconico_playback_position', { videoId, seconds }));

export type Storyboard = {
  thumbnailWidth: number;
  thumbnailHeight: number;
  columns: number;
  rows: number;
  intervalMs: number;
  images: { timestampMs: number; url: string }[];
  expireTime?: string;
};

export const fetchStoryboard = async (
  videoId: string,
  accessRightKey?: string,
  actionTrackId?: string,
) =>
  invoke<Storyboard | null>('fetch_storyboard', {
    videoId,
    accessRightKey: accessRightKey || null,
    actionTrackId: actionTrackId || null,
  });

export type NiconicoNgItem = NiconicoNgItemLike & { registeredAt?: string };

export type NiconicoNgList = {
  revision?: number;
  items: NiconicoNgItem[];
};

export const fetchNiconicoNgSettings = async () =>
  invoke<NiconicoNgList>('fetch_niconico_ng_settings');

export type ContentsTreeVideo = {
  id: string;
  title: string;
  thumbnailUrl?: string;
  duration?: number;
  registeredAt?: string;
  viewCount?: number;
  commentCount?: number;
  ownerName?: string;
  requireSensitiveMasking: boolean;
};

export type ContentsTree = {
  parents: ContentsTreeVideo[];
  children: ContentsTreeVideo[];
};

export const fetchContentsTree = async (videoId: string) =>
  invoke<ContentsTree>('fetch_contents_tree', { videoId });

export type VideoTagInfo = {
  name: string;
  isLocked: boolean;
};

export const fetchVideoTags = async (videoId: string) =>
  invoke<VideoTagInfo[]>('fetch_video_tags', { videoId });
export const fetchWatchHtml = async (videoId: string) =>
  invoke<string>('fetch_watch_html', { videoId });

export type VideoInfoSummary = {
  tags: VideoTagInfo[];
  genre: string | null;
};

export const fetchVideoInfo = async (videoId: string) =>
  invoke<VideoInfoSummary>('fetch_video_info', { videoId });
export const fetchHlsResource = async (url: string, rangeStart?: number, rangeEnd?: number) =>
  invoke<ArrayBuffer>('fetch_hls_resource', { url, rangeStart, rangeEnd });
export const extractOnlineFrame = async (hlsUrl: string, seekSec: number) =>
  invoke<string | null>('extract_online_frame', { hlsUrl, seekSec });
