import { describe, expect, it } from 'vitest';
import { fetchRankingPage, type RankingFetchDeps } from './rankingFetch';
import { buildFixtureHtml, buildServerResponseJson } from './nicoran/fixtures/build-fixture';

const okHtml = buildFixtureHtml({
  featuredKey: '4eet3ca4',
  label: 'ゲーム',
  term: 'hour',
  itemCount: 12,
});
const okJson = buildServerResponseJson({
  featuredKey: '4eet3ca4',
  label: 'ゲーム',
  term: 'hour',
  itemCount: 12,
});

function makeDeps(
  handler: (url: string, call: number) => Promise<string>,
): RankingFetchDeps & { calls: string[]; sleeps: number[] } {
  const calls: string[] = [];
  const sleeps: number[] = [];
  return {
    calls,
    sleeps,
    fetchText: (url) => {
      calls.push(url);
      return handler(url, calls.length);
    },
    sleep: (ms) => {
      sleeps.push(ms);
      return Promise.resolve();
    },
    maxAttempts: 3,
    retryDelayMs: 100,
  };
}

const isJsonUrl = (url: string) => url.includes('responseType=json');

describe('fetchRankingPage', () => {
  it('returns the HTML route result without touching the JSON route', async () => {
    const deps = makeDeps(async () => okHtml);
    const parsed = await fetchRankingPage('4eet3ca4', 'hour', 1, deps);
    expect(parsed.data.response.$getTeibanRanking.data.items).toHaveLength(12);
    expect(deps.calls).toHaveLength(1);
    expect(isJsonUrl(deps.calls[0]!)).toBe(false);
  });

  it('falls back to the JSON route when HTML parsing fails', async () => {
    const deps = makeDeps(async (url) => (isJsonUrl(url) ? okJson : '<html>no data</html>'));
    const parsed = await fetchRankingPage('4eet3ca4', 'hour', 1, deps);
    expect(parsed.data.response.$getTeibanRanking.data.items).toHaveLength(12);
    expect(deps.calls).toHaveLength(2);
    expect(isJsonUrl(deps.calls[1]!)).toBe(true);
  });

  it('falls back to the JSON route when the HTML fetch fails', async () => {
    const deps = makeDeps(async (url) => {
      if (!isJsonUrl(url)) throw new Error('HTTP 503');
      return okJson;
    });
    const parsed = await fetchRankingPage('4eet3ca4', 'hour', 1, deps);
    expect(parsed.data.response.$getTeibanRanking.data.items).toHaveLength(12);
    expect(deps.calls).toHaveLength(2);
  });

  it('throws immediately without retrying when both routes fail to parse', async () => {
    const deps = makeDeps(async () => 'not a ranking page');
    await expect(fetchRankingPage('4eet3ca4', 'hour', 1, deps)).rejects.toThrow();
    expect(deps.calls).toHaveLength(2);
    expect(deps.sleeps).toHaveLength(0);
  });

  it('retries transient fetch failures and eventually throws', async () => {
    const deps = makeDeps(async () => {
      throw new Error('network down');
    });
    await expect(fetchRankingPage('4eet3ca4', 'hour', 1, deps)).rejects.toThrow('network down');
    expect(deps.calls).toHaveLength(6);
    expect(deps.sleeps).toEqual([100, 200]);
  });

  it('recovers when a later attempt succeeds', async () => {
    const deps = makeDeps(async (url, call) => {
      if (call <= 2) throw new Error('HTTP 502');
      return okHtml;
    });
    const parsed = await fetchRankingPage('4eet3ca4', 'hour', 1, deps);
    expect(parsed.data.response.$getTeibanRanking.data.items).toHaveLength(12);
    expect(deps.calls).toHaveLength(3);
    expect(deps.sleeps).toEqual([100]);
  });

  it('builds the same page URL the ranking view used, plus responseType=json', async () => {
    const deps = makeDeps(async (url) => (isJsonUrl(url) ? okJson : '<html>no data</html>'));
    await fetchRankingPage('zc49b03a', 'week', 2, deps);
    expect(deps.calls[0]).toBe('https://www.nicovideo.jp/ranking/genre/zc49b03a?term=week&page=2');
    expect(deps.calls[1]).toBe(
      'https://www.nicovideo.jp/ranking/genre/zc49b03a?term=week&page=2&responseType=json',
    );
  });
});
