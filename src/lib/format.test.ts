import { describe, expect, test } from 'vitest';
import { formatBytes, formatDuration, videoUrl } from './format';

describe('formatBytes', () => {
  test('picks a unit by magnitude', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(1023)).toBe('1023 B');
    expect(formatBytes(1024)).toBe('1.0 KB');
    expect(formatBytes(1536)).toBe('1.5 KB');
    expect(formatBytes(5 * 1024 * 1024)).toBe('5.0 MB');
    expect(formatBytes(3 * 1024 * 1024 * 1024)).toBe('3.00 GB');
  });
});

describe('formatDuration', () => {
  test('formats minutes and hours', () => {
    expect(formatDuration(undefined)).toBe('');
    expect(formatDuration(5)).toBe('0:05');
    expect(formatDuration(125.9)).toBe('2:05');
    expect(formatDuration(3725)).toBe('1:02:05');
    expect(formatDuration(-3)).toBe('0:00');
  });
});

describe('videoUrl', () => {
  test('links to the watch page', () => {
    expect(videoUrl('sm9')).toBe('https://www.nicovideo.jp/watch/sm9');
    expect(videoUrl(undefined)).toBeUndefined();
  });
});
