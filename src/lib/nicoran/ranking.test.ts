import { describe, expect, it } from 'vitest';
import { ExtractError } from './errors';
import { DEFAULT_EXTRACTOR_CHAIN, type Extractor } from './extractors/index';
import { extractAndParse } from './ranking';
import { buildFixtureHtml } from './fixtures/build-fixture';

const okHtml = buildFixtureHtml({
  featuredKey: '4eet3ca4',
  label: 'ゲーム',
  term: 'hour',
  itemCount: 12,
});

describe('extractAndParse', () => {
  it('parses fixture HTML successfully via first extractor', () => {
    const res = extractAndParse(okHtml);
    expect(res.extractorUsed).toBe('cheerio');
    expect(res.parsed.data.response.$getTeibanRanking.data.items).toHaveLength(12);
    expect(res.attempts).toHaveLength(0);
  });

  it('falls back when an extractor throws', () => {
    const failing: Extractor = {
      name: 'cheerio',
      extract: () => {
        throw new Error('intentionally broken');
      },
    };
    const chain = [failing, ...DEFAULT_EXTRACTOR_CHAIN.slice(1)];
    const res = extractAndParse(okHtml, chain);
    expect(res.extractorUsed).toBe('node-html-parser');
    expect(res.attempts).toHaveLength(1);
    expect(res.attempts[0]?.extractor).toBe('cheerio');
  });

  it('throws ExtractError when all extractors fail', () => {
    const all = DEFAULT_EXTRACTOR_CHAIN.map((e) => ({
      name: e.name,
      extract: () => {
        throw new Error('broken');
      },
    }));
    try {
      extractAndParse(okHtml, all);
      throw new Error('expected ExtractError');
    } catch (e) {
      expect(e).toBeInstanceOf(ExtractError);
      if (e instanceof ExtractError) {
        expect(e.attempts).toHaveLength(4);
      }
    }
  });
});
