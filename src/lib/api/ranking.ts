import { invoke } from '@tauri-apps/api/core';
import type { RankingItem } from '../nicoran';
import type { Paged } from './owner';

export type ShortRankingResponse = Paged<RankingItem> & { hasNext: boolean };

export type ShortRankingParams = {
  sortKey: string;
  genre: string | null;
  page: number;
  pageSize: number;
};

export const searchShortRanking = async (params: ShortRankingParams) =>
  invoke<ShortRankingResponse>('search_short_ranking', params);
