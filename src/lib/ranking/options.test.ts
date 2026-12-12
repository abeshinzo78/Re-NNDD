import { describe, expect, test } from 'vitest';
import type { RankingItem } from '$lib/nicoran';
import {
  isShortGenre,
  RANKING_GENRES,
  rankingThumbnailUrl,
  rankNumber,
  shortGenreParam,
  shortRankingLabel,
} from './options';

describe('ranking options', () => {
  test('short ranking genres', () => {
    expect(isShortGenre('all')).toBe(true);
    expect(isShortGenre('music')).toBe(true);
    expect(isShortGenre('vocaloid')).toBe(false);
    expect(shortGenreParam('all')).toBeNull();
    expect(shortGenreParam('music')).toBe('music_sound');
    expect(shortGenreParam('vocaloid')).toBeNull();
  });

  test('every genre has a label', () => {
    expect(RANKING_GENRES).toHaveLength(23);
    expect(new Set(RANKING_GENRES.map((g) => g.value)).size).toBe(23);
  });

  test('shortRankingLabel', () => {
    expect(shortRankingLabel('game', 'viewCount')).toBe('ショート - ゲーム - 再生数');
    expect(shortRankingLabel('all', 'hot')).toBe('ショート - 総合 - 人気');
  });

  test('rankNumber depends on the page size', () => {
    expect(rankNumber(0, 1, false)).toBe(1);
    expect(rankNumber(4, 2, false)).toBe(105);
    expect(rankNumber(4, 2, true)).toBe(55);
  });

  test('rankingThumbnailUrl prefers the largest image', () => {
    const item = (thumbnail: RankingItem['thumbnail']) => ({ thumbnail }) as RankingItem;
    expect(rankingThumbnailUrl(item({ url: 'u', listingUrl: 'l', middleUrl: 'm' }))).toBe('u');
    expect(rankingThumbnailUrl(item({ url: null, listingUrl: 'l', middleUrl: 'm' }))).toBe('l');
    expect(rankingThumbnailUrl(item({ middleUrl: 'm' }))).toBe('m');
    expect(rankingThumbnailUrl({} as RankingItem)).toBeUndefined();
  });
});
