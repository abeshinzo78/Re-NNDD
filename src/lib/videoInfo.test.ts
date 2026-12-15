import { describe, expect, it, vi } from 'vitest';
import { buildWatchHtml } from './nicoran/fixtures/build-fixture';
import { fetchVideoInfoWithFallback, withVideoInfo, type VideoInfoSources } from './videoInfo';

vi.mock('$lib/api', () => ({
  fetchVideoInfo: vi.fn(),
  fetchWatchHtml: vi.fn(),
}));

const htmlTags = [
  { name: 'VOCALOID', isLocked: true },
  { name: '初音ミク', isLocked: false },
];
const apiInfo = { tags: [{ name: 'API のタグ', isLocked: false }], genre: 'ゲーム' };

function sources(overrides: Partial<VideoInfoSources>): VideoInfoSources & { calls: string[] } {
  const calls: string[] = [];
  return {
    calls,
    fetchWatchHtml: async (id) => {
      calls.push(`html:${id}`);
      return overrides.fetchWatchHtml
        ? overrides.fetchWatchHtml(id)
        : buildWatchHtml(htmlTags, 'name-first', { key: 'music_sound', label: '音楽・サウンド' });
    },
    fetchVideoInfo: async (id) => {
      calls.push(`api:${id}`);
      return overrides.fetchVideoInfo ? overrides.fetchVideoInfo(id) : apiInfo;
    },
  };
}

describe('fetchVideoInfoWithFallback', () => {
  it('視聴ページの HTML から取れたら従来の経路を呼ばない', async () => {
    const s = sources({});
    await expect(fetchVideoInfoWithFallback('sm9', s)).resolves.toEqual({
      tags: htmlTags,
      genre: '音楽・サウンド',
    });
    expect(s.calls).toEqual(['html:sm9']);
  });

  it('視聴ページを取得できなければ従来の経路で取る', async () => {
    const s = sources({
      fetchWatchHtml: () => Promise.reject(new Error('視聴ページ取得エラー (403 Forbidden)')),
    });
    await expect(fetchVideoInfoWithFallback('sm1', s)).resolves.toEqual(apiInfo);
    expect(s.calls).toEqual(['html:sm1', 'api:sm1']);
  });

  it('視聴ページにタグ一覧が無ければ従来の経路で取る', async () => {
    const s = sources({ fetchWatchHtml: async () => '<html><body>メンテナンス中</body></html>' });
    await expect(fetchVideoInfoWithFallback('sm9', s)).resolves.toEqual(apiInfo);
    expect(s.calls).toEqual(['html:sm9', 'api:sm9']);
  });

  it('どちらの経路でも取れなければ従来の経路のエラーを返す', async () => {
    const s = sources({
      fetchWatchHtml: () => Promise.reject(new Error('network down')),
      fetchVideoInfo: () => Promise.reject(new Error('getthumbinfo failed')),
    });
    await expect(fetchVideoInfoWithFallback('sm9', s)).rejects.toThrow('getthumbinfo failed');
  });
});

describe('withVideoInfo', () => {
  type Hit = { contentId: string; tags?: string; genre?: string };
  const info = { tags: htmlTags, genre: 'ゲーム' };
  const hit = (fields: Hit): Hit => fields;

  it('検索結果に無いタグとジャンルだけを補う', () => {
    expect(withVideoInfo(hit({ contentId: 'sm9' }), info)).toEqual({
      contentId: 'sm9',
      tags: 'VOCALOID 初音ミク',
      genre: 'ゲーム',
    });
    expect(withVideoInfo(hit({ contentId: 'sm9', tags: 'A B', genre: 'アニメ' }), info)).toEqual({
      contentId: 'sm9',
      tags: 'A B',
      genre: 'アニメ',
    });
  });

  it('取得前や取得できなかった結果はそのまま返す', () => {
    const bare = hit({ contentId: 'sm9' });
    expect(withVideoInfo(bare, undefined)).toBe(bare);
    expect(withVideoInfo(bare, { tags: [], genre: null })).toEqual({ contentId: 'sm9', tags: '' });
  });
});
