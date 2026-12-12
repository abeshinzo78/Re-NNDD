import { describe, expect, test } from 'vitest';

import {
  buildNiconiOptions,
  computeTotalFrames,
  formatClipTime,
  getFrameCount,
  getFrameVpos,
  parseClipTime,
  runFrameLoop,
  validateBurnInRange,
  type FrameSink,
} from './core';

function fakeNico(timeline: Record<number, unknown[]>) {
  const drawn: number[] = [];
  const nico = {
    timeline,
    drawCanvas: (vpos: number) => {
      drawn.push(vpos);
      return true;
    },
  };
  return { nico, drawn };
}

const recordingSink = (closeAt = Infinity) => {
  const calls: Array<{ kind: 'frame' | 'empty'; index: number }> = [];
  let n = 0;
  const sink: FrameSink = {
    async frame(index) {
      if (n >= closeAt) return false;
      n++;
      calls.push({ kind: 'frame', index });
      return true;
    },
    async empty(index) {
      if (n >= closeAt) return false;
      n++;
      calls.push({ kind: 'empty', index });
      return true;
    },
  };
  return { sink, calls };
};

describe('frame timing (niconicomments-convert の frame-timing と同じ)', () => {
  test('getFrameCount は [start, end) に入るフレーム数', () => {
    expect(getFrameCount(0, 10, 30)).toBe(300);
    expect(getFrameCount(0, 10.2, 30)).toBe(306);
    expect(getFrameCount(0.1, 0.3, 30)).toBe(6);
    expect(getFrameCount(0, 5, 29.97)).toBe(150);
    expect(getFrameCount(3, 3, 30)).toBe(0);
  });

  test('getFrameVpos は丸め誤差だけ吸収して切り上げる', () => {
    expect(getFrameVpos(0, 0, 30)).toBe(0);
    expect(getFrameVpos(1, 0, 30)).toBe(4);
    expect(getFrameVpos(3, 0, 30)).toBe(10);
    expect(getFrameVpos(0, 1.5, 30)).toBe(150);
    expect(getFrameVpos(2997, 0, 29.97)).toBe(10000);
    expect(getFrameVpos(1, 0, 59.94)).toBe(2);
  });
});

describe('computeTotalFrames', () => {
  test('ceil((to - ss) * fps)', () => {
    expect(computeTotalFrames(30, 10)).toBe(300);
    expect(computeTotalFrames(30, 10.2)).toBe(306);
    expect(computeTotalFrames(30, 10, 2)).toBe(240);
    expect(computeTotalFrames(30, 100, 0, 5)).toBe(150);
    expect(computeTotalFrames(29.97, 10)).toBe(300);
  });

  test('fps 0 は 30 にフォールバック', () => {
    expect(computeTotalFrames(0, 10)).toBe(300);
  });
});

describe('runFrameLoop', () => {
  test('vpos = ceil(ss * 100 + i * 100 / fps) (convert と一致), 空フレームは描画しない', async () => {
    const { nico, drawn } = fakeNico({});
    const { sink, calls } = recordingSink();
    let pngCount = 0;
    const total = await runFrameLoop({
      nico: nico as never,
      toPng: async () => {
        pngCount++;
        return new Uint8Array();
      },
      fps: 10,
      durationSec: 1,
      sink,
    });
    expect(total).toBe(10);
    expect(calls.map((c) => c.kind)).toEqual(Array(10).fill('empty'));
    expect(calls.map((c) => c.index)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    expect(drawn).toEqual([]);
    expect(pngCount).toBe(0);
  });

  test('コメントが存在する vpos のみ drawCanvas + frame、それ以外は empty', async () => {
    const { nico, drawn } = fakeNico({ 20: [{}], 50: [{}] });
    const { sink, calls } = recordingSink();
    let pngCount = 0;
    await runFrameLoop({
      nico: nico as never,
      toPng: async () => {
        pngCount++;
        return new Uint8Array([pngCount]);
      },
      fps: 10,
      durationSec: 1,
      sink,
    });
    expect(drawn).toEqual([20, 50]);
    const frameIdx = calls.filter((c) => c.kind === 'frame').map((c) => c.index);
    expect(frameIdx).toEqual([2, 5]);
    expect(pngCount).toBe(2);
  });

  test('1 秒ごとに vpos が 100 進む', async () => {
    const { nico, drawn } = fakeNico({ 0: [{}], 50: [{}], 100: [{}], 150: [{}] });
    const { sink } = recordingSink();
    await runFrameLoop({
      nico: nico as never,
      toPng: async () => new Uint8Array(),
      fps: 2,
      durationSec: 2,
      sink,
    });
    expect(drawn).toEqual([0, 50, 100, 150]);
  });

  test('ssSec / toSec が初期 offset と総フレーム数を決める', async () => {
    const { nico, drawn } = fakeNico({ 100: [{}], 150: [{}] });
    const { sink } = recordingSink();
    const total = await runFrameLoop({
      nico: nico as never,
      toPng: async () => new Uint8Array(),
      fps: 2,
      durationSec: 5,
      ssSec: 1,
      toSec: 2,
      sink,
    });
    expect(total).toBe(2);
    expect(drawn).toEqual([100, 150]);
  });

  test('shouldAbort でループを中断する', async () => {
    const { nico } = fakeNico({});
    let count = 0;
    const sink: FrameSink = {
      async frame() {
        return true;
      },
      async empty() {
        count++;
        return true;
      },
    };
    const total = await runFrameLoop({
      nico: nico as never,
      toPng: async () => new Uint8Array(),
      fps: 30,
      durationSec: 10,
      sink,
      shouldAbort: () => count >= 3,
    });
    expect(count).toBe(3);
    expect(total).toBe(3);
  });

  test('sink が false を返したら (ffmpeg が stdin を閉じた) 送出を止める', async () => {
    const { nico } = fakeNico({});
    const { sink, calls } = recordingSink(5);
    const total = await runFrameLoop({
      nico: nico as never,
      toPng: async () => new Uint8Array(),
      fps: 10,
      durationSec: 1,
      sink,
    });
    expect(calls.length).toBe(5);
    expect(total).toBe(5);
  });
});

describe('runFrameLoop (非整数 fps)', () => {
  test('29.97fps でも累積誤差なく 2997 フレーム目が vpos 10000 (100 秒) に当たる', async () => {
    const timeline: Record<number, unknown[]> = {};
    timeline[10000] = [{}];
    const { nico, drawn } = fakeNico(timeline);
    const { sink, calls } = recordingSink();
    const total = await runFrameLoop({
      nico: nico as never,
      toPng: async () => new Uint8Array(),
      fps: 29.97,
      durationSec: 100.1,
      sink,
    });
    expect(total).toBe(3000);
    expect(drawn).toEqual([10000]);
    expect(calls.find((c) => c.kind === 'frame')?.index).toBe(2997);
  });
});

describe('clip time', () => {
  test('parseClipTime は 分:秒.小数 / 秒 を受け付ける', () => {
    expect(parseClipTime('')).toBeUndefined();
    expect(parseClipTime('  ')).toBeUndefined();
    expect(parseClipTime('90')).toBe(90);
    expect(parseClipTime('1:30')).toBe(90);
    expect(parseClipTime('01:30.5')).toBe(90.5);
    expect(parseClipTime('0:05.25')).toBe(5.25);
    expect(parseClipTime('abc')).toBeNaN();
    expect(parseClipTime('-1')).toBeNaN();
  });

  test('formatClipTime は 分:秒.小数2桁', () => {
    expect(formatClipTime(90.5)).toBe('01:30.50');
    expect(formatClipTime(5)).toBe('00:05.00');
    expect(formatClipTime(undefined)).toBe('');
  });

  test('validateBurnInRange は convert と同じ条件で弾く', () => {
    expect(validateBurnInRange(30, 60, {})).toBeNull();
    expect(validateBurnInRange(30, 60, { startSec: 10, endSec: 20 })).toBeNull();
    expect(validateBurnInRange(0, 60, {})).toMatch(/FPS/);
    expect(validateBurnInRange(30, 60, { startSec: Number.NaN })).toMatch(/指定/);
    expect(validateBurnInRange(30, 60, { startSec: 60 })).toMatch(/開始位置/);
    expect(validateBurnInRange(30, 60, { startSec: 20, endSec: 10 })).toMatch(/終了位置/);
    expect(validateBurnInRange(30, 60, { endSec: 61 })).toMatch(/終了位置/);
    expect(validateBurnInRange(30, 0, { startSec: 5 })).toBeNull();
  });
});

describe('buildNiconiOptions', () => {
  test('convert の既定 (v1 / default / scale 1 / lazy false) とフォント config', () => {
    const o = buildNiconiOptions();
    expect(o.format).toBe('v1');
    expect(o.mode).toBe('default');
    expect(o.scale).toBe(1);
    expect(o.lazy).toBe(false);
    expect(o.config).toBeDefined();
  });

  test('scale / mode を上書きできる', () => {
    const o = buildNiconiOptions({ scale: 1.5, mode: 'html5' });
    expect(o.scale).toBe(1.5);
    expect(o.mode).toBe('html5');
  });
});
