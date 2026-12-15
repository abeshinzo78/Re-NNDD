import { describe, expect, test } from 'vitest';
import type { HistoryItem } from '$lib/stores/history';
import {
  countHistoryBySource,
  filterHistory,
  historyItemHref,
  historySource,
  resumePercent,
} from './view';

const item = (over: Partial<HistoryItem>): HistoryItem =>
  ({ videoId: 'sm1', title: 'タイトル', watchedAt: 0, ...over }) as HistoryItem;

const history = [
  item({ videoId: 'sm9', title: '新・豪血寺一族', uploaderName: '中の', source: 'online' }),
  item({ videoId: 'sm10', title: 'ローカル動画', source: 'local' }),
  item({ videoId: 'ss5', title: 'Short', uploaderName: 'Alice' }),
];

describe('history view helpers', () => {
  test('items without a source are online', () => {
    expect(historySource(item({}))).toBe('online');
    expect(historySource(item({ source: 'local' }))).toBe('local');
  });

  test('filterHistory', () => {
    const all = { source: 'all' as const, shortOnly: false, query: '' };
    expect(filterHistory(history, all)).toEqual(history);
    expect(filterHistory(history, { ...all, source: 'online' }).map((h) => h.videoId)).toEqual([
      'sm9',
      'ss5',
    ]);
    expect(filterHistory(history, { ...all, shortOnly: true }).map((h) => h.videoId)).toEqual([
      'ss5',
    ]);
    expect(filterHistory(history, { ...all, query: ' alice ' }).map((h) => h.videoId)).toEqual([
      'ss5',
    ]);
    expect(filterHistory(history, { ...all, query: 'SM1' }).map((h) => h.videoId)).toEqual([
      'sm10',
    ]);
  });

  test('countHistoryBySource', () => {
    expect(countHistoryBySource(history)).toEqual({ online: 2, local: 1, all: 3 });
  });

  test('historyItemHref', () => {
    expect(historyItemHref(history[0])).toBe('/video/sm9?from=history');
    expect(historyItemHref(history[1])).toBe('/library/sm10?from=history');
  });

  test('resumePercent', () => {
    expect(resumePercent(30, undefined)).toBeNull();
    expect(resumePercent(30, 0)).toBeNull();
    expect(resumePercent(0, 100)).toBeNull();
    expect(resumePercent(2, 100)).toBeNull();
    expect(resumePercent(50, 200)).toBe(25);
    expect(resumePercent(500, 200)).toBe(100);
  });
});
