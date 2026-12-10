import { describe, expect, test } from 'vitest';
import {
  formatTotalDuration,
  relativeDate,
  shortResolution,
  uniqueTags,
  uploaderKey,
  uploaderLabel,
} from './format';

describe('library format helpers', () => {
  test('uniqueTags keeps the first occurrence order', () => {
    expect(uniqueTags(['a', 'b', 'a', 'c', 'b'])).toEqual(['a', 'b', 'c']);
  });

  test('relativeDate', () => {
    expect(relativeDate(null)).toBe('');
    expect(relativeDate(0)).toBe('');
    expect(relativeDate(1_700_000_000)).toBe(
      new Date(1_700_000_000_000).toLocaleDateString('ja-JP', {
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
      }),
    );
  });

  test('shortResolution', () => {
    expect(shortResolution(null)).toBeNull();
    expect(shortResolution('1920x1080')).toBe('1080p');
    expect(shortResolution(' 640x360 ')).toBe('360p');
    expect(shortResolution('audio only')).toBe('audio only');
  });

  test('formatTotalDuration', () => {
    expect(formatTotalDuration(59)).toBe('0 分');
    expect(formatTotalDuration(125 * 60)).toBe('2 時間 5 分');
    expect(formatTotalDuration(1234 * 3600)).toBe('1,234 時間 0 分');
  });

  test('uploaderKey distinguishes users and channels', () => {
    expect(uploaderKey('', 'user')).toBe('');
    expect(uploaderKey('123', 'user')).toBe('user:123');
    expect(uploaderKey('123', 'channel')).toBe('channel:123');
    expect(uploaderKey('123', null)).toBe(':123');
  });

  test('uploaderLabel', () => {
    const base = { uploaderId: '1', totalDurationSec: 0 };
    expect(uploaderLabel({ ...base, uploaderName: 'A', videoCount: 3, uploaderType: 'user' })).toBe(
      'A (3)',
    );
    expect(
      uploaderLabel({ ...base, uploaderName: null, videoCount: 0, uploaderType: 'channel' }),
    ).toBe('[ch] ID:1');
  });
});
