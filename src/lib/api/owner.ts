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

export const fetchSeriesVideos = async (seriesId: string, page: number, pageSize: number) =>
  invoke<UserVideosResponse>('fetch_series_videos', { seriesId, page, pageSize });
export const fetchMylistVideos = async (mylistId: string, page: number, pageSize: number) =>
  invoke<UserVideosResponse>('fetch_mylist_videos', { mylistId, page, pageSize });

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

export const fetchUserMylists = async (ownerId: string) =>
  invoke<UserMylistsResponse>('fetch_user_mylists', { ownerId });

export type UserSeriesSummary = Omit<UserMylistSummary, 'name' | 'isPublic'> & { title: string };

export type UserSeriesListResponse = Paged<UserSeriesSummary>;

export const fetchUserSeriesList = async (ownerId: string) =>
  invoke<UserSeriesListResponse>('fetch_user_series_list', { ownerId });
export const fetchUserVideos = async (
  ownerKind: string,
  ownerId: string,
  page: number,
  pageSize: number,
  sortKey: string,
  sortOrder: string,
) =>
  invoke<UserVideosResponse>('fetch_user_videos', {
    ownerKind,
    ownerId,
    page,
    pageSize,
    sortKey,
    sortOrder,
  });
