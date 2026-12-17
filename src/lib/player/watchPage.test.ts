import { beforeEach, describe, expect, test } from 'vitest';
import { getQueue, setQueue, type PlaybackQueueItem } from '$lib/stores/playbackQueue';
import { saveSearchState } from '$lib/stores/searchState';
import {
  advanceQueueAfter,
  localBackLink,
  onlineBackLink,
  ownerPageHref,
  queueBackLink,
  seriesVideoHref,
  tagSearchHref,
} from './watchPage';

const items: PlaybackQueueItem[] = [
  { videoId: 'sm1', source: 'online' },
  { videoId: 'sm2', source: 'online' },
];

function url(path: string): URL {
  return new URL(path, 'http://localhost');
}

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
});

describe('onlineBackLink', () => {
  test('defaults to the search page', () => {
    expect(onlineBackLink(url('/video/sm9'))).toEqual({ href: '/search', label: '← 検索に戻る' });
  });

  test('mentions the last search query when one is stored', () => {
    saveSearchState({
      query: '初音ミク',
      targets: [],
      sortField: 'popularity',
      sortDir: 'desc',
      limit: 50,
      response: null,
      lastQuery: '初音ミク',
      scrollY: 0,
    });
    expect(onlineBackLink(url('/video/sm9'))).toEqual({
      href: '/search',
      label: '← 「初音ミク」の検索結果に戻る',
    });
  });

  test('history and ranking', () => {
    expect(onlineBackLink(url('/video/sm9?from=history'))).toEqual({
      href: '/history',
      label: '← 履歴に戻る',
    });
    expect(onlineBackLink(url('/video/sm9?from=ranking'))).toEqual({
      href: '/ranking',
      label: '← ランキングに戻る',
    });
  });

  test('user page keeps kind, name and icon', () => {
    const link = onlineBackLink(
      url(
        '/video/sm9?from=user&uid=123&kind=channel&name=%E4%B8%AD%E3%81%AE&icon=https%3A%2F%2Fx%2Fi.jpg',
      ),
    );
    expect(link).toEqual({
      href: '/user/123?kind=channel&name=%E4%B8%AD%E3%81%AE&icon=https%3A%2F%2Fx%2Fi.jpg',
      label: '← 中の の投稿動画に戻る',
    });
    expect(onlineBackLink(url('/video/sm9?from=user&uid=123'))).toEqual({
      href: '/user/123?kind=user',
      label: '← 123 の投稿動画に戻る',
    });
    expect(onlineBackLink(url('/video/sm9?from=user'))).toEqual({
      href: '/search',
      label: '← 検索に戻る',
    });
  });

  test('series', () => {
    expect(onlineBackLink(url('/video/sm9?from=series&seriesId=7&seriesTitle=S'))).toEqual({
      href: '/series/7',
      label: '← シリーズ「S」に戻る',
    });
    expect(onlineBackLink(url('/video/sm9?from=series&seriesId=7'))).toEqual({
      href: '/series/7',
      label: '← シリーズ「7」に戻る',
    });
    expect(onlineBackLink(url('/video/sm9?from=series'))).toEqual({
      href: '/search',
      label: '← 検索に戻る',
    });
  });

  test('queue', () => {
    expect(onlineBackLink(url('/video/sm1?from=queue'))).toEqual({
      href: '/search',
      label: '← 検索に戻る',
    });
    setQueue('mylist', '42', 'お気に入り', items);
    expect(onlineBackLink(url('/video/sm1?from=queue'))).toEqual({
      href: '/playlists?mylistId=42',
      label: '← マイリスト「お気に入り」に戻る',
    });
    setQueue('user', '99', '投稿者', items);
    expect(onlineBackLink(url('/video/sm1?from=queue'))).toEqual({
      href: '/user/99',
      label: '← 「投稿者」の投稿動画に戻る',
    });
    setQueue('manual', '', '手動', items);
    expect(onlineBackLink(url('/video/sm1?from=queue'))).toEqual({
      href: '/playlists',
      label: '← プレイリストに戻る',
    });
  });
});

describe('advanceQueueAfter', () => {
  test('moves on only when the video was opened from the queue', () => {
    setQueue('mylist', '42', 'お気に入り', items);
    expect(advanceQueueAfter(url('/video/sm1'), 'sm1')).toBeNull();
    expect(getQueue()?.index).toBe(0);
    expect(advanceQueueAfter(url('/video/sm1?from=queue'), 'sm1')).toBe('/video/sm2?from=queue');
    expect(getQueue()?.index).toBe(1);
    expect(advanceQueueAfter(url('/video/sm2?from=queue'), 'sm2')).toBeNull();
  });
});

describe('localBackLink', () => {
  test('defaults to the library', () => {
    expect(localBackLink(url('/library/sm9'))).toEqual({
      href: '/library',
      label: '← ライブラリに戻る',
    });
  });

  test('history', () => {
    expect(localBackLink(url('/library/sm9?from=history'))).toEqual({
      href: '/history',
      label: '← 履歴に戻る',
    });
  });

  test('queue falls back to the library', () => {
    expect(localBackLink(url('/library/sm1?from=queue'))).toEqual({
      href: '/library',
      label: '← ライブラリに戻る',
    });
    setQueue('series', '5', 'シリーズ', items);
    expect(localBackLink(url('/library/sm1?from=queue'))).toEqual({
      href: '/series/5',
      label: '← シリーズ「シリーズ」に戻る',
    });
    setQueue('user', '99', '投稿者', items);
    expect(localBackLink(url('/library/sm1?from=queue'))).toEqual({
      href: '/library',
      label: '← ライブラリに戻る',
    });
  });
});

describe('queueBackLink', () => {
  test('smart playlist and library contexts', () => {
    const smart = setQueue('smart', 'sp1', 'スマート', items)!;
    expect(queueBackLink(smart)).toEqual({
      href: '/playlists/smart/sp1',
      label: '← スマートプレイリスト「スマート」に戻る',
    });
    const library = setQueue('library', '', 'ライブラリ', items)!;
    expect(queueBackLink(library)).toEqual({ href: '/library', label: '← ライブラリに戻る' });
  });
});

describe('links', () => {
  test('ownerPageHref', () => {
    expect(ownerPageHref({ kind: 'user', id: '4' })).toBe('/user/4?kind=user');
    expect(
      ownerPageHref({ kind: 'channel', id: 'ch1', nickname: 'A B', iconUrl: 'https://x/i.jpg' }),
    ).toBe('/user/ch1?kind=channel&name=A%20B&icon=https%3A%2F%2Fx%2Fi.jpg');
  });

  test('seriesVideoHref', () => {
    expect(seriesVideoHref('sm11', 425178, 'テスト & シリーズ')).toBe(
      '/video/sm11?from=series&seriesId=425178&seriesTitle=%E3%83%86%E3%82%B9%E3%83%88%20%26%20%E3%82%B7%E3%83%AA%E3%83%BC%E3%82%BA',
    );
  });

  test('tagSearchHref', () => {
    expect(tagSearchHref('VOCALOID 曲')).toBe('/search?q=VOCALOID%20%E6%9B%B2&targets=tagsExact');
  });
});
