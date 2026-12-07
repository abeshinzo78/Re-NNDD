import { invoke } from '@tauri-apps/api/core';
import type { PlaybackPayload, PlayerComment } from './player/types';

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

export async function getAppVersion(): Promise<string> {
  return invoke<string>('get_app_version');
}

export async function searchVideosOnline(
  query: SearchQuery,
  engine: SearchEngine = 'snapshot',
): Promise<SearchResponse> {
  return invoke<SearchResponse>('search_videos_online', { query, engine });
}

export async function preparePlayback(videoId: string): Promise<PlaybackPayload> {
  return invoke<PlaybackPayload>('prepare_playback', { videoId });
}

export async function fetchVideoComments(nvComment: {
  server: string;
  threadKey: string;
  params: unknown;
}): Promise<PlayerComment[]> {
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

export async function saveSessionCookie(value: string): Promise<void> {
  await invoke('save_session_cookie', { value });
}

export async function clearSessionCookie(): Promise<void> {
  await invoke('clear_session_cookie');
}

export async function sessionCookieStatus(): Promise<boolean> {
  return invoke<boolean>('session_cookie_status');
}

export type LoginResult =
  | { kind: 'success' }
  | { kind: 'mfa'; mfaSession?: string }
  | { kind: 'invalid_credentials' }
  | { kind: 'unsupported'; message: string };

export async function loginPassword(email: string, password: string): Promise<LoginResult> {
  return invoke<LoginResult>('login_password', { email, password });
}

export async function loginMfa(mfaSession: string, oneTimePassword: string): Promise<LoginResult> {
  return invoke<LoginResult>('login_mfa', {
    mfaSession,
    oneTimePassword,
  });
}

export type AccountInfo = {
  id: string;
  nickname: string;
  isPremium: boolean;
  iconUrl?: string;
};

export type AccountState =
  | { state: 'logged_out' }
  | { state: 'valid'; account: AccountInfo }
  | { state: 'expired' }
  | { state: 'unknown'; message: string };

export async function getAccountState(): Promise<AccountState> {
  return invoke<AccountState>('get_account_state');
}

export type LoginWindowResult =
  | { kind: 'success'; account?: AccountInfo }
  | { kind: 'canceled' }
  | { kind: 'timed_out' };

export async function openLoginWindow(): Promise<LoginWindowResult> {
  return invoke<LoginWindowResult>('open_login_window');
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

export async function fetchSearchSuggestions(query: string): Promise<string[]> {
  return invoke<string[]>('fetch_search_suggestions', { query });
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

export async function fetchHlsResource(
  url: string,
  rangeStart?: number,
  rangeEnd?: number,
): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>('fetch_hls_resource', { url, rangeStart, rangeEnd });
}

export type UserVideoItem = {
  contentId: string;
  title: string;
  thumbnailUrl?: string;
  lengthSeconds?: number;
  viewCounter?: number;
  commentCounter?: number;
  mylistCounter?: number;
  startTime?: string;
  userId?: number;
  channelId?: number;
};

export type UserVideosResponse = {
  totalCount: number;
  items: UserVideoItem[];
  debugRaw?: string;
  seriesTitle?: string;
  seriesDescription?: string;
  seriesThumbnailUrl?: string;
  ownerName?: string;
};

export async function extractOnlineFrame(hlsUrl: string, seekSec: number): Promise<string | null> {
  return invoke<string | null>('extract_online_frame', { hlsUrl, seekSec });
}

export async function extractVideoFrame(videoId: string, seekSec: number): Promise<string | null> {
  return invoke<string | null>('extract_video_frame', { videoId, seekSec });
}

export async function fetchSeriesVideos(
  seriesId: string,
  page: number,
  pageSize: number,
): Promise<UserVideosResponse> {
  return invoke<UserVideosResponse>('fetch_series_videos', {
    seriesId,
    page,
    pageSize,
  });
}

export async function fetchMylistVideos(
  mylistId: string,
  page: number,
  pageSize: number,
): Promise<UserVideosResponse> {
  return invoke<UserVideosResponse>('fetch_mylist_videos', {
    mylistId,
    page,
    pageSize,
  });
}

export type UserMylistSummary = {
  id: string;
  name: string;
  description?: string;
  thumbnailUrl?: string;
  itemsCount?: number;
  isPublic: boolean;
};

export type Paged<T> = {
  items: T[];
  totalCount: number;
};

export type UserMylistsResponse = Paged<UserMylistSummary>;

export async function fetchUserMylists(ownerId: string): Promise<UserMylistsResponse> {
  return invoke<UserMylistsResponse>('fetch_user_mylists', { ownerId });
}

export type UserSeriesSummary = {
  id: string;
  title: string;
  description?: string;
  thumbnailUrl?: string;
  itemsCount?: number;
};

export type UserSeriesListResponse = Paged<UserSeriesSummary>;

export async function fetchUserSeriesList(ownerId: string): Promise<UserSeriesListResponse> {
  return invoke<UserSeriesListResponse>('fetch_user_series_list', { ownerId });
}

export async function fetchUserVideos(
  ownerKind: string,
  ownerId: string,
  page: number,
  pageSize: number,
  sortKey: string,
  sortOrder: string,
): Promise<UserVideosResponse> {
  return invoke<UserVideosResponse>('fetch_user_videos', {
    ownerKind,
    ownerId,
    page,
    pageSize,
    sortKey,
    sortOrder,
  });
}

export type DownloadStatus = 'pending' | 'downloading' | 'done' | 'error' | 'paused';

export type DownloadQueueItem = {
  id: number;
  videoId: string;
  status: DownloadStatus;
  progress: number;
  errorMessage: string | null;
  scheduledAt: number | null;
  startedAt: number | null;
  finishedAt: number | null;
  retryCount: number;
};

export async function enqueueDownload(
  videoId: string,
  scheduledAt?: number | null,
): Promise<DownloadQueueItem> {
  return invoke<DownloadQueueItem>('enqueue_download', {
    videoId,
    scheduledAt: scheduledAt ?? null,
  });
}

export async function listDownloads(): Promise<DownloadQueueItem[]> {
  return invoke<DownloadQueueItem[]>('list_downloads');
}

export async function cancelDownload(id: number): Promise<boolean> {
  return invoke<boolean>('cancel_download', { id });
}

export async function clearFinishedDownloads(): Promise<number> {
  return invoke<number>('clear_finished_downloads');
}

export async function startDownload(id: number): Promise<void> {
  await invoke('start_download', { id });
}

export type LibraryVideoItem = {
  id: string;
  title: string;
  durationSec: number;
  uploaderId: string | null;
  uploaderName: string | null;
  viewCount: number | null;
  postedAt: number | null;
  downloadedAt: number | null;
  resolution: string | null;
  thumbnailUrl: string | null;
  localThumbnailPath: string | null;
  localVideoPath: string | null;
  tags: string[];
};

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

export async function listLibraryVideos(): Promise<LibraryVideoItem[]> {
  return invoke<LibraryVideoItem[]>('list_library_videos');
}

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

export { runBurnInExport, type BurnInExportOptions, type BurnInResult } from './burnin/browser';

export async function readLocalFile(path: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>('read_local_file', { path });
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

export async function getSettings(): Promise<Record<string, string>> {
  return invoke<Record<string, string>>('get_settings');
}

export async function setSettingRaw(key: string, value: string): Promise<void> {
  await invoke('set_setting', { key, value });
}

export async function deleteSettingRaw(key: string): Promise<void> {
  await invoke('delete_setting', { key });
}

export type Playlist = {
  id: number;
  name: string;
  parentId: number | null;
  source: string;
  sourceOfficialId: string | null;
  importedAt: number | null;
  createdAt: number;
  updatedAt: number;
  itemCount: number;
};

export type PlaylistItem = {
  playlistId: number;
  videoId: string;
  position: number;
  addedAt: number;
  note: string | null;
  title: string | null;
  thumbnailUrl: string | null;
  durationSec: number | null;
};

export async function listPlaylists(): Promise<Playlist[]> {
  return invoke<Playlist[]>('list_playlists');
}

export async function createPlaylist(name: string, parentId?: number | null): Promise<Playlist> {
  return invoke<Playlist>('create_playlist', { name, parentId: parentId ?? null });
}

export async function updatePlaylist(
  id: number,
  name: string,
  parentId?: number | null,
): Promise<Playlist> {
  return invoke<Playlist>('update_playlist', { id, name, parentId: parentId ?? null });
}

export async function deletePlaylist(id: number): Promise<boolean> {
  return invoke<boolean>('delete_playlist', { id });
}

export async function listPlaylistItems(playlistId: number): Promise<PlaylistItem[]> {
  return invoke<PlaylistItem[]>('list_playlist_items', { playlistId });
}

export async function addPlaylistItem(
  playlistId: number,
  videoId: string,
  position?: number | null,
  note?: string | null,
): Promise<PlaylistItem> {
  return invoke<PlaylistItem>('add_playlist_item', {
    playlistId,
    videoId,
    position: position ?? null,
    note: note ?? null,
  });
}

export async function removePlaylistItem(playlistId: number, videoId: string): Promise<boolean> {
  return invoke<boolean>('remove_playlist_item', { playlistId, videoId });
}

export type PlayHistoryItem = {
  id: number;
  videoId: string;
  playedAt: number;
  durationPlayedSec: number;
  positionAtCloseSec: number | null;
  title: string | null;
  thumbnailUrl: string | null;
  durationSec: number | null;
  isShort: boolean;
};

export async function recordPlayback(
  videoId: string,
  durationPlayedSec: number,
  positionAtCloseSec?: number | null,
): Promise<PlayHistoryItem> {
  return invoke<PlayHistoryItem>('record_playback', {
    videoId,
    durationPlayedSec,
    positionAtCloseSec: positionAtCloseSec ?? null,
  });
}

export async function listPlayHistory(
  offset?: number,
  limit?: number,
  isShort?: boolean | null,
): Promise<PlayHistoryItem[]> {
  return invoke<PlayHistoryItem[]>('list_play_history', {
    offset: offset ?? 0,
    limit: limit ?? 50,
    isShort: isShort ?? null,
  });
}

export async function deletePlayHistoryItem(id: number): Promise<boolean> {
  return invoke<boolean>('delete_play_history_item', { id });
}

export type BinarySource = 'managed' | 'bundled' | 'sidecar' | 'system_path' | 'not_found';

export type AppInfo = {
  version: string;
  identifier: string;
  dataDir: string;
  videosDir: string;
  dbPath: string;
  localServerPort: number;
  ytdlpAvailable: boolean;
  ytdlpVersion: string | null;
  ytdlpSource: BinarySource;
  ytdlpPath: string;
  ffmpegAvailable: boolean;
  ffmpegVersion: string | null;
  ffmpegSource: BinarySource;
  ffmpegPath: string;
  libraryVideoCount: number;
  libraryVideosSizeBytes: number;
};

export async function getAppInfo(): Promise<AppInfo> {
  return invoke<AppInfo>('get_app_info');
}

export type YtdlpChannel = 'stable' | 'nightly';

export type YtdlpUpdateCheck = {
  channel: YtdlpChannel;
  currentPath: string;
  currentVersion: string | null;
  currentSource: BinarySource;
  latestVersion: string | null;
  releaseUrl: string | null;
  updateAvailable: boolean;
  managedInstalled: boolean;
  managedPath: string | null;
  fallbackIsNewer: boolean;
  fallbackVersion: string | null;
  lastCheckedAt: number | null;
  via: string | null;
  error: string | null;
};

export type YtdlpUpdatePhase =
  | 'idle'
  | 'checking'
  | 'downloading'
  | 'verifying'
  | 'installing'
  | 'done'
  | 'error';

export type YtdlpUpdateProgress = {
  phase: YtdlpUpdatePhase;
  downloadedBytes: number;
  totalBytes: number | null;
  version: string | null;
  message: string | null;
};

export type YtdlpInstallResult = {
  version: string;
  path: string;
  bytes: number;
  sha256Verified: boolean;
  channel: YtdlpChannel;
};

export async function ytdlpCheckUpdate(channel?: YtdlpChannel): Promise<YtdlpUpdateCheck> {
  return invoke<YtdlpUpdateCheck>('ytdlp_check_update', { channel: channel ?? null });
}

export async function ytdlpInstallUpdate(channel?: YtdlpChannel): Promise<YtdlpInstallResult> {
  return invoke<YtdlpInstallResult>('ytdlp_install_update', { channel: channel ?? null });
}

export async function ytdlpUpdateStatus(): Promise<YtdlpUpdateProgress> {
  return invoke<YtdlpUpdateProgress>('ytdlp_update_status');
}

export async function ytdlpRemoveManaged(): Promise<boolean> {
  return invoke<boolean>('ytdlp_remove_managed');
}
