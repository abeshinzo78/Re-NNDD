import { invoke } from '@tauri-apps/api/core';
import type { NvCommentSetup, PlaybackPayload, PlayerComment } from '../player/types';

export async function preparePlayback(videoId: string): Promise<PlaybackPayload> {
  return invoke<PlaybackPayload>('prepare_playback', { videoId });
}

export async function fetchVideoComments(nvComment: NvCommentSetup): Promise<PlayerComment[]> {
  return invoke<PlayerComment[]>('fetch_video_comments', { nvComment });
}

export async function issueHlsUrl(videoId: string): Promise<string> {
  return invoke<string>('issue_hls_url', { videoId });
}

export type RelatedVideoItem = {
  contentId?: string;
  title?: string;
  viewCounter?: number;
  commentCounter?: number;
  mylistCounter?: number;
  lengthSeconds?: number;
  thumbnailUrl?: string;
  startTime?: string;
  userId?: number;
  channelId?: number;
};

export async function fetchRecommendedVideos(
  videoId: string,
  limit?: number,
): Promise<RelatedVideoItem[]> {
  return invoke<RelatedVideoItem[]>('fetch_related_videos', { videoId, limit });
}

export async function recordWatchView(
  videoId: string,
  actionTrackId: string,
  isGuest?: boolean,
): Promise<void> {
  await invoke('record_watch_view', { videoId, actionTrackId, isGuest: isGuest ?? null });
}

export async function saveNiconicoPlaybackPosition(
  videoId: string,
  seconds: number,
): Promise<void> {
  await invoke('save_niconico_playback_position', { videoId, seconds });
}

export type Storyboard = {
  thumbnailWidth: number;
  thumbnailHeight: number;
  columns: number;
  rows: number;
  intervalMs: number;
  images: { timestampMs: number; url: string }[];
  expireTime?: string;
};

export async function fetchStoryboard(
  videoId: string,
  accessRightKey?: string,
  actionTrackId?: string,
): Promise<Storyboard | null> {
  return invoke<Storyboard | null>('fetch_storyboard', {
    videoId,
    accessRightKey: accessRightKey || null,
    actionTrackId: actionTrackId || null,
  });
}

export type NiconicoNgItem = {
  type: string;
  source: string;
  registeredAt?: string;
};

export type NiconicoNgList = {
  revision?: number;
  items: NiconicoNgItem[];
};

export async function fetchNiconicoNgSettings(): Promise<NiconicoNgList> {
  return invoke<NiconicoNgList>('fetch_niconico_ng_settings');
}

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

export async function fetchContentsTree(videoId: string): Promise<ContentsTree> {
  return invoke<ContentsTree>('fetch_contents_tree', { videoId });
}

export type VideoTagInfo = {
  name: string;
  isLocked: boolean;
};

export async function fetchVideoTags(videoId: string): Promise<VideoTagInfo[]> {
  return invoke<VideoTagInfo[]>('fetch_video_tags', { videoId });
}

export async function fetchWatchHtml(videoId: string): Promise<string> {
  return invoke<string>('fetch_watch_html', { videoId });
}

export type VideoInfoSummary = {
  tags: VideoTagInfo[];
  genre: string | null;
};

export async function fetchVideoInfo(videoId: string): Promise<VideoInfoSummary> {
  return invoke<VideoInfoSummary>('fetch_video_info', { videoId });
}

export async function fetchHlsResource(
  url: string,
  rangeStart?: number,
  rangeEnd?: number,
): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>('fetch_hls_resource', { url, rangeStart, rangeEnd });
}

export async function extractOnlineFrame(hlsUrl: string, seekSec: number): Promise<string | null> {
  return invoke<string | null>('extract_online_frame', { hlsUrl, seekSec });
}
