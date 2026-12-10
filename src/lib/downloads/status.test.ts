import { describe, expect, test } from 'vitest';
import {
  canStartDownload,
  downloadStatusLabel,
  isEnqueueableVideoId,
  progressPercent,
} from './status';

describe('download status helpers', () => {
  test('canStartDownload', () => {
    expect(canStartDownload('pending')).toBe(true);
    expect(canStartDownload('paused')).toBe(true);
    expect(canStartDownload('error')).toBe(true);
    expect(canStartDownload('downloading')).toBe(false);
    expect(canStartDownload('done')).toBe(false);
  });

  test('downloadStatusLabel', () => {
    expect(downloadStatusLabel('pending')).toBe('待機中');
    expect(downloadStatusLabel('downloading')).toBe('DL 中');
    expect(downloadStatusLabel('done')).toBe('完了');
    expect(downloadStatusLabel('error')).toBe('エラー');
    expect(downloadStatusLabel('paused')).toBe('一時停止');
  });

  test('progressPercent clamps and rounds', () => {
    expect(progressPercent(-1)).toBe(0);
    expect(progressPercent(0.456)).toBe(46);
    expect(progressPercent(2)).toBe(100);
  });

  test('isEnqueueableVideoId', () => {
    expect(isEnqueueableVideoId('sm9')).toBe(true);
    expect(isEnqueueableVideoId('so12345')).toBe(true);
    expect(isEnqueueableVideoId('sm 9')).toBe(false);
    expect(isEnqueueableVideoId('https://x')).toBe(false);
  });
});
