import type { GENRE_KEY_BY_NAME, RankingItem } from '$lib/nicoran';

export type GenreName = keyof typeof GENRE_KEY_BY_NAME;
export type RankingTerm = 'hour' | '24h' | 'week' | 'month' | 'total';
export type ShortSortKey =
  | 'hot'
  | 'viewCount'
  | 'registeredAt'
  | 'commentCount'
  | 'mylistCount'
  | 'likeCount';

/** 通常ランキングの 1 ページの件数 */
export const RANKING_PAGE_SIZE = 100;
/** ショートランキングの 1 ページの件数 */
export const SHORT_RANKING_PAGE_SIZE = 50;

export const RANKING_GENRES: { value: GenreName; label: string }[] = [
  { value: 'all', label: '総合' },
  { value: 'game', label: 'ゲーム' },
  { value: 'anime', label: 'アニメ' },
  { value: 'vocaloid', label: 'ボカロ' },
  { value: 'voicesynth', label: '音声合成実況・解説・劇場' },
  { value: 'entertainment', label: 'エンタメ' },
  { value: 'music', label: '音楽' },
  { value: 'sing', label: '歌ってみた' },
  { value: 'dance', label: '踊ってみた' },
  { value: 'play', label: '演奏してみた' },
  { value: 'commentary', label: '解説・講座' },
  { value: 'cooking', label: '料理' },
  { value: 'travel', label: '旅行・アウトドア' },
  { value: 'nature', label: '自然' },
  { value: 'vehicle', label: '乗り物' },
  { value: 'technology', label: '技術・工作' },
  { value: 'society', label: '社会・政治・時事' },
  { value: 'mmd', label: 'MMD' },
  { value: 'vtuber', label: 'VTuber' },
  { value: 'radio', label: 'ラジオ' },
  { value: 'sports', label: 'スポーツ' },
  { value: 'animal', label: '動物' },
  { value: 'other', label: 'その他' },
];

export const RANKING_TERMS: { value: RankingTerm; label: string }[] = [
  { value: 'hour', label: '毎時' },
  { value: '24h', label: '24時間' },
  { value: 'week', label: '週間' },
  { value: 'month', label: '月間' },
  { value: 'total', label: '全期間' },
];

export const SHORT_RANKING_SORTS: { value: ShortSortKey; label: string }[] = [
  { value: 'hot', label: '人気' },
  { value: 'viewCount', label: '再生数' },
  { value: 'registeredAt', label: '新着' },
  { value: 'commentCount', label: 'コメ数' },
  { value: 'mylistCount', label: 'マイリスト数' },
  { value: 'likeCount', label: 'いいね数' },
];

/** ショートランキングで指定できるジャンルと API に渡す値 (総合は空文字) */
const SHORT_GENRE_MAP: Partial<Record<GenreName, string>> = {
  all: '',
  anime: 'anime',
  game: 'game',
  music: 'music_sound',
  entertainment: 'entertainment',
  dance: 'dance',
  commentary: 'commentary_lecture',
  cooking: 'cooking',
  nature: 'nature',
  vehicle: 'vehicle',
  radio: 'radio',
  sports: 'sports',
  animal: 'animal',
  other: 'other',
};

/** ショートランキングでも指定できるジャンルか */
export function isShortGenre(genre: GenreName): boolean {
  return genre in SHORT_GENRE_MAP;
}

/** ショートランキング API に渡すジャンル。総合や未対応ジャンルは null */
export function shortGenreParam(genre: GenreName): string | null {
  const apiGenre = SHORT_GENRE_MAP[genre] ?? '';
  return apiGenre === '' ? null : apiGenre;
}

/** ショートランキングの見出し */
export function shortRankingLabel(genre: GenreName, sort: ShortSortKey): string {
  const sortLabel = SHORT_RANKING_SORTS.find((s) => s.value === sort)?.label ?? sort;
  const genreLabel = RANKING_GENRES.find((g) => g.value === genre)?.label ?? '';
  return `ショート - ${genreLabel} - ${sortLabel}`;
}

/** 一覧の i 番目 (0 始まり) の順位 */
export function rankNumber(index: number, page: number, short: boolean): number {
  return index + 1 + (page - 1) * (short ? SHORT_RANKING_PAGE_SIZE : RANKING_PAGE_SIZE);
}

/** ランキング項目のサムネイル URL (大きいものから順に探す) */
export function rankingThumbnailUrl(item: RankingItem): string | null | undefined {
  return item.thumbnail?.url ?? item.thumbnail?.listingUrl ?? item.thumbnail?.middleUrl;
}
