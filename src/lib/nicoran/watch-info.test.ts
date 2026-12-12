// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { ExtractError } from './errors';
import { DEFAULT_EXTRACTOR_CHAIN } from './extractors/index';
import { buildFixtureHtml, buildWatchHtml } from './fixtures/build-fixture';
import { extractWatchInfo } from './watch-info';

const realWatchPage = readFileSync(
  new URL(
    '../../../src-tauri/tests/fixtures/niconico/watch_page_v4_guest_sm9.html',
    import.meta.url,
  ),
  'utf8',
);

function expectExtractError(run: () => unknown, attempts = DEFAULT_EXTRACTOR_CHAIN.length) {
  try {
    run();
  } catch (error) {
    expect(error).toBeInstanceOf(ExtractError);
    if (error instanceof ExtractError) expect(error.attempts).toHaveLength(attempts);
    return;
  }
  throw new Error('expected ExtractError');
}

describe('extractWatchInfo', () => {
  it('実際の視聴ページからタグとロック状態を読む', () => {
    const { info, extractorUsed, attempts } = extractWatchInfo(realWatchPage);
    expect(extractorUsed).toBe('cheerio');
    expect(attempts).toHaveLength(0);
    expect(info.tags).toHaveLength(11);
    expect(info.tags[0]).toEqual({ name: '陰陽師', isLocked: true });
    expect(info.tags).toContainEqual({ name: 'sm9', isLocked: false });
    expect(info.tags.filter((tag) => tag.isLocked)).toHaveLength(5);
  });

  for (const extractor of DEFAULT_EXTRACTOR_CHAIN) {
    it(`${extractor.name} だけでも同じ内容を読める`, () => {
      const { info, extractorUsed } = extractWatchInfo(realWatchPage, [extractor]);
      expect(extractorUsed).toBe(extractor.name);
      expect(info).toEqual(extractWatchInfo(realWatchPage).info);
    });
  }

  it('ジャンルは表示名を返し、未設定なら null にする', () => {
    const tags = [{ name: 'VOCALOID', isLocked: true }];
    const genre = (g: Parameters<typeof buildWatchHtml>[2]) =>
      extractWatchInfo(buildWatchHtml(tags, 'name-first', g)).info.genre;
    expect(genre({ key: 'game', label: 'ゲーム', isNotSet: false })).toBe('ゲーム');
    expect(genre({ key: 'anime' })).toBe('anime');
    expect(genre({ key: 'none', label: '未設定' })).toBeNull();
    expect(genre({ key: 'game', label: 'ゲーム', isNotSet: true })).toBeNull();
    expect(genre(null)).toBeNull();
  });

  it('タグ名の実体参照を戻す (属性の順序によらない)', () => {
    const special = [
      { name: 'A&B "引用" <tag>', isLocked: true },
      { name: "it's 💯", isLocked: false },
    ];
    for (const order of ['name-first', 'content-first'] as const) {
      expect(extractWatchInfo(buildWatchHtml(special, order)).info.tags).toEqual(special);
    }
  });

  it('タグの無い動画は空の一覧を返し、名前の無いタグは捨てる', () => {
    expect(extractWatchInfo(buildWatchHtml([])).info.tags).toEqual([]);
    const { tags } = extractWatchInfo(
      buildWatchHtml([
        { name: '', isLocked: false },
        { name: 'VOCALOID', isLocked: true },
      ]),
    ).info;
    expect(tags).toEqual([{ name: 'VOCALOID', isLocked: true }]);
  });

  it('タグ一覧の無い server-response (ランキングのページなど) は失敗にする', () => {
    const ranking = buildFixtureHtml({
      featuredKey: 'all',
      label: '総合',
      term: '24h',
      itemCount: 2,
    });
    expectExtractError(() => extractWatchInfo(ranking));
  });

  it('ロック状態の無いタグは失敗にする', () => {
    const html = buildWatchHtml([
      { name: 'VOCALOID' } as unknown as { name: string; isLocked: boolean },
    ]);
    expectExtractError(() => extractWatchInfo(html));
  });

  it('server-response の無いページは失敗にする', () => {
    expectExtractError(() => extractWatchInfo('<html><head><title>エラー</title></head></html>'));
  });
});
