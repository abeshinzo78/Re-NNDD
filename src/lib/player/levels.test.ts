import { describe, expect, test } from 'vitest';
import { pickBestLevelIndex, qualityLabel, rateLabel, uniqueLevelsByHeight } from './levels';

describe('levels', () => {
  test('pickBestLevelIndex prefers height, then bitrate', () => {
    expect(pickBestLevelIndex([])).toBe(-1);
    expect(
      pickBestLevelIndex([
        { height: 720, bitrate: 2_000_000 },
        { height: 1080, bitrate: 1_000_000 },
        { height: 1080, bitrate: 3_000_000 },
        { height: 480, bitrate: 9_000_000 },
      ]),
    ).toBe(2);
    expect(
      pickBestLevelIndex([
        { height: 360, bitrate: 1 },
        { height: 360, bitrate: 1 },
      ]),
    ).toBe(0);
  });

  test('qualityLabel', () => {
    expect(qualityLabel({ height: 720, name: 'x', bitrate: 1 })).toBe('720p');
    expect(qualityLabel({ height: 0, name: 'audio', bitrate: 1 })).toBe('audio');
    expect(qualityLabel({ height: 0, name: '', bitrate: 128000 })).toBe('128000bps');
  });

  test('uniqueLevelsByHeight keeps the first level of each height', () => {
    expect(
      uniqueLevelsByHeight([{ height: 1080 }, { height: 720 }, { height: 1080 }, { height: 360 }]),
    ).toEqual([
      { index: 0, level: { height: 1080 } },
      { index: 1, level: { height: 720 } },
      { index: 3, level: { height: 360 } },
    ]);
  });

  test('rateLabel trims trailing zeros', () => {
    expect(rateLabel(1)).toBe('1x');
    expect(rateLabel(1.5)).toBe('1.5x');
    expect(rateLabel(1.25)).toBe('1.25x');
    expect(rateLabel(0.25)).toBe('0.25x');
  });
});
