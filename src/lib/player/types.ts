import type { VideoTagInfo } from '../api/watch';

export type VideoTag = VideoTagInfo & { isCategory: boolean };

export type WatchVideoMeta = {
  id: string;
  title: string;
  description: string;
  duration: number;
  thumbnailUrl?: string;
  registeredAt?: string;
  isDeleted: boolean;
  viewCount?: number;
  commentCount?: number;
  mylistCount?: number;
  likeCount?: number;
  tags: VideoTag[];
  contentType?: string;
};

export type WatchOwner = {
  kind: string;
  id?: string;
  nickname?: string;
  iconUrl?: string;
};

export type PickedQuality = {
  videoTrack: string;
  audioTrack: string;
  label?: string;
};

export type NvCommentSetup = {
  server: string;
  threadKey: string;
  params: unknown;
  /** threadKey を取り直すための動画 ID (Rust 側が付ける。古いデータには無い) */
  videoId?: string;
};

export type PlayerComment = {
  id: string;
  no: number;
  vposMs: number;
  content: string;
  mail: string;
  commands: string[];
  userId?: string;
  postedAt?: string;
  fork: string;
  isOwner: boolean;
  nicoruCount?: number;
  score?: number;
};

export type SeriesVideoRef = {
  id: string;
  title: string;
  thumbnailUrl?: string;
};

export type SeriesInfo = {
  id: number;
  title: string;
  description?: string;
  thumbnailUrl?: string;
  itemsCount?: number;
  isListed: boolean;
  prevVideo?: SeriesVideoRef;
  nextVideo?: SeriesVideoRef;
  firstVideo?: SeriesVideoRef;
};

export type WatchGenre = {
  key: string;
  label: string;
};

export type PlaybackPayload = {
  video: WatchVideoMeta;
  owner?: WatchOwner;
  series?: SeriesInfo;
  hlsUrl: string;
  pickedQuality: PickedQuality;
  allQualities: PickedQuality[];
  nvComment: NvCommentSetup | null;
  accessRightKey: string;
  videoId: string;
  isShort: boolean;
  actionTrackId?: string;
  isGuest?: boolean;
  sessionExpired?: boolean;
  genre?: WatchGenre;
  storyboardAvailable?: boolean;
  initialPlaybackSec?: number;
  okReason?: string;
};
