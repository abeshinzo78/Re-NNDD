import { invoke } from '@tauri-apps/api/core';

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
