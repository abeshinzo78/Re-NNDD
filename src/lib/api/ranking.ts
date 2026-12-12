import { invoke } from '@tauri-apps/api/core';
import type { RankingItem } from '../nicoran';

export type ShortRankingResponse = {
  items: RankingItem[];
  totalCount: number;
  hasNext: boolean;
};

export type ShortRankingParams = {
  sortKey: string;
  genre: string | null;
  page: number;
  pageSize: number;
};

export async function searchShortRanking(
  params: ShortRankingParams,
): Promise<ShortRankingResponse> {
  return invoke<ShortRankingResponse>('search_short_ranking', params);
}
