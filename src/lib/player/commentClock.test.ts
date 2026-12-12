import { describe, expect, test } from 'vitest';

import { BACKSTEP_TOLERANCE_SEC, CommentClock, MAX_EXTRAPOLATION_SEC } from './commentClock';

describe('CommentClock', () => {
  test('停止中は currentTime をそのまま返す (小数のまま)', () => {
    const c = new CommentClock();
    expect(c.sample(12.345, 1000, false, 1)).toBe(12.345);
    expect(c.sample(12.345, 2000, false, 1)).toBe(12.345);
  });

  test('毎フレーム currentTime が進むエンジンではその値を使う', () => {
    const c = new CommentClock();
    expect(c.sample(1, 1000, true, 1)).toBe(1);
    expect(c.sample(1.0167, 1016.7, true, 1)).toBeCloseTo(1.0167);
    expect(c.sample(1.0334, 1033.4, true, 1)).toBeCloseTo(1.0334);
  });

  test('currentTime の更新が粗いと経過時間ぶん外挿する (再生速度も反映)', () => {
    const c = new CommentClock();
    expect(c.sample(10, 0, true, 1)).toBe(10);
    expect(c.sample(10, 100, true, 1)).toBeCloseTo(10.1);
    expect(c.sample(10, 200, true, 1)).toBeCloseTo(10.2);
    const fast = new CommentClock();
    fast.sample(10, 0, true, 2);
    expect(fast.sample(10, 100, true, 2)).toBeCloseTo(10.2);
  });

  test('更新が止まったら外挿は上限で止める', () => {
    const c = new CommentClock();
    c.sample(5, 0, true, 1);
    expect(c.sample(5, 5000, true, 1)).toBeCloseTo(5 + MAX_EXTRAPOLATION_SEC);
  });

  test('外挿より少しだけ過去のサンプルでは後戻りしない', () => {
    const c = new CommentClock();
    c.sample(10, 0, true, 1);
    const ahead = c.sample(10, 200, true, 1);
    const next = c.sample(10.15, 210, true, 1);
    expect(next).toBeCloseTo(ahead);
  });

  test('大きく戻った (シーク) 時はすぐ合わせる', () => {
    const c = new CommentClock();
    c.sample(100, 0, true, 1);
    c.sample(100, 200, true, 1);
    expect(c.sample(100 - BACKSTEP_TOLERANCE_SEC - 1, 220, true, 1)).toBeCloseTo(
      100 - BACKSTEP_TOLERANCE_SEC - 1,
    );
  });
});
