import { describe, expect, test } from 'vitest';

import { backingSize, computeCommentStage, MAX_BACKING_HEIGHT } from './commentStage';

describe('computeCommentStage', () => {
  test('16:9 の要素はそのまま全体', () => {
    expect(computeCommentStage(1280, 720)).toEqual({
      left: 0,
      top: 0,
      width: 1280,
      height: 720,
      portrait: false,
    });
  });

  test('16:9 より横長 (21:9 全画面など) は中央の 16:9 に合わせる', () => {
    expect(computeCommentStage(2560, 1080)).toEqual({
      left: 320,
      top: 0,
      width: 1920,
      height: 1080,
      portrait: false,
    });
  });

  test('16:9 より縦長の横長要素 (16:10 全画面など) は上下中央の 16:9 に合わせる', () => {
    expect(computeCommentStage(1920, 1200)).toEqual({
      left: 0,
      top: 60,
      width: 1920,
      height: 1080,
      portrait: false,
    });
  });

  test('整数丸めによる 1〜2px のずれは要素全体を使う (端数位置でぼやけない)', () => {
    expect(computeCommentStage(690, 388)).toEqual({
      left: 0,
      top: 0,
      width: 690,
      height: 388,
      portrait: false,
    });
  });

  test('16:9 の contain 矩形は整数ピクセルに揃える', () => {
    const s = computeCommentStage(1000, 500)!;
    expect(s).toEqual({ left: 56, top: 0, width: 889, height: 500, portrait: false });
  });

  test('縦長 (ショート) は要素全体で portrait', () => {
    expect(computeCommentStage(405, 720)).toEqual({
      left: 0,
      top: 0,
      width: 405,
      height: 720,
      portrait: true,
    });
  });

  test('サイズ 0 や非数は null', () => {
    expect(computeCommentStage(0, 100)).toBeNull();
    expect(computeCommentStage(100, Number.NaN)).toBeNull();
  });
});

describe('backingSize', () => {
  test('DPR を掛ける', () => {
    expect(backingSize({ width: 640, height: 360 }, 2)).toEqual({ width: 1280, height: 720 });
  });

  test('高さの上限で縦横比を保って縮める', () => {
    const b = backingSize({ width: 2560, height: 1440 }, 2);
    expect(b.height).toBe(MAX_BACKING_HEIGHT);
    expect(b.width).toBe(2560);
  });

  test('DPR が無効なら 1 として扱う', () => {
    expect(backingSize({ width: 100, height: 50 }, Number.NaN)).toEqual({ width: 100, height: 50 });
    expect(backingSize({ width: 100, height: 50 }, 0)).toEqual({ width: 100, height: 50 });
  });
});
