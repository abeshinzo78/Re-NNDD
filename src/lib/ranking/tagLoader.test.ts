import { beforeEach, describe, expect, test, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  fetchTagsBulk: vi.fn(),
  getCachedTags: vi.fn(),
}));
vi.mock('$lib/rankingTags', () => mocks);

import { RankingTagLoader } from './tagLoader.svelte';

const game = [{ name: 'ゲーム', isLocked: true }];

beforeEach(() => {
  mocks.fetchTagsBulk.mockReset();
  mocks.getCachedTags.mockReset();
});

describe('RankingTagLoader', () => {
  test('uses cached tags without fetching', async () => {
    mocks.getCachedTags.mockReturnValue(game);
    const loader = new RankingTagLoader();
    await loader.load(['sm1', 'sm2']);
    expect(mocks.fetchTagsBulk).not.toHaveBeenCalled();
    expect(loader.tags.get('sm1')).toEqual(game);
    expect(loader.fetching).toBe(false);
  });

  test('fetches missing tags and reports progress', async () => {
    mocks.getCachedTags.mockReturnValue(undefined);
    mocks.fetchTagsBulk.mockImplementation(async (ids: string[], opts) => {
      opts.onProgress(1, ids.length);
      return new Map(ids.map((id) => [id, game]));
    });
    const loader = new RankingTagLoader();
    const p = loader.load(['sm1', 'sm2']);
    expect(loader.fetching).toBe(true);
    expect(loader.tags.has('sm1')).toBe(true);
    expect(loader.tags.get('sm1')).toBeUndefined();
    await p;
    expect(loader.fetching).toBe(false);
    expect(loader.done).toBe(1);
    expect(loader.total).toBe(2);
    expect(loader.tags.get('sm2')).toEqual(game);
  });

  test('a newer load aborts the previous one', async () => {
    mocks.getCachedTags.mockReturnValue(undefined);
    const signals: AbortSignal[] = [];
    mocks.fetchTagsBulk.mockImplementation(async (ids: string[], opts) => {
      signals.push(opts.signal);
      return new Map(ids.map((id) => [id, game]));
    });
    const loader = new RankingTagLoader();
    const first = loader.load(['sm1']);
    const second = loader.load(['sm2']);
    await Promise.all([first, second]);
    expect(signals[0].aborted).toBe(true);
    expect(signals[1].aborted).toBe(false);
    expect(loader.tags.get('sm1')).toBeUndefined();
    expect(loader.tags.get('sm2')).toEqual(game);
  });

  test('cancel stops the fetch and hides the progress', async () => {
    mocks.getCachedTags.mockReturnValue(undefined);
    let signal: AbortSignal | undefined;
    mocks.fetchTagsBulk.mockImplementation(async (_ids: string[], opts) => {
      signal = opts.signal;
      return new Map();
    });
    const loader = new RankingTagLoader();
    const p = loader.load(['sm1']);
    loader.cancel();
    expect(loader.fetching).toBe(false);
    await p;
    expect(signal?.aborted).toBe(true);
  });
});
