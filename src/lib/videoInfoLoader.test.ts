import { beforeEach, describe, expect, test, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  fetchInfoBulk: vi.fn(),
  getCachedInfo: vi.fn(),
}));
vi.mock('$lib/videoInfo', () => mocks);

import { VideoInfoLoader } from './videoInfoLoader.svelte';

const game = { tags: [{ name: 'ゲーム', isLocked: true }], genre: 'ゲーム' };

beforeEach(() => {
  mocks.fetchInfoBulk.mockReset();
  mocks.getCachedInfo.mockReset();
});

describe('VideoInfoLoader', () => {
  test('uses cached info without fetching', async () => {
    mocks.getCachedInfo.mockReturnValue(game);
    const loader = new VideoInfoLoader();
    await loader.load(['sm1', 'sm2']);
    expect(mocks.fetchInfoBulk).not.toHaveBeenCalled();
    expect(loader.info.get('sm1')).toEqual(game);
    expect(loader.fetching).toBe(false);
  });

  test('fetches missing info and reports progress', async () => {
    mocks.getCachedInfo.mockReturnValue(undefined);
    mocks.fetchInfoBulk.mockImplementation(async (ids: string[], opts) => {
      opts.onProgress(1, ids.length);
      return new Map(ids.map((id) => [id, game]));
    });
    const loader = new VideoInfoLoader();
    const p = loader.load(['sm1', 'sm2']);
    expect(loader.fetching).toBe(true);
    expect(loader.info.has('sm1')).toBe(true);
    expect(loader.info.get('sm1')).toBeUndefined();
    await p;
    expect(loader.fetching).toBe(false);
    expect(loader.done).toBe(1);
    expect(loader.total).toBe(2);
    expect(loader.info.get('sm2')).toEqual(game);
  });

  test('a newer load aborts the previous one', async () => {
    mocks.getCachedInfo.mockReturnValue(undefined);
    const signals: AbortSignal[] = [];
    mocks.fetchInfoBulk.mockImplementation(async (ids: string[], opts) => {
      signals.push(opts.signal);
      return new Map(ids.map((id) => [id, game]));
    });
    const loader = new VideoInfoLoader();
    const first = loader.load(['sm1']);
    const second = loader.load(['sm2']);
    await Promise.all([first, second]);
    expect(signals[0].aborted).toBe(true);
    expect(signals[1].aborted).toBe(false);
    expect(loader.info.get('sm1')).toBeUndefined();
    expect(loader.info.get('sm2')).toEqual(game);
  });

  test('cancel stops the fetch and hides the progress', async () => {
    mocks.getCachedInfo.mockReturnValue(undefined);
    let signal: AbortSignal | undefined;
    mocks.fetchInfoBulk.mockImplementation(async (_ids: string[], opts) => {
      signal = opts.signal;
      return new Map();
    });
    const loader = new VideoInfoLoader();
    const p = loader.load(['sm1']);
    loader.cancel();
    expect(loader.fetching).toBe(false);
    await p;
    expect(signal?.aborted).toBe(true);
  });
});
