import { describe, expect, it } from 'vitest';
import { ParseError, ValidationError } from './errors';
import { parseServerResponseJson } from './parsers/server-response';
import { buildServerResponseJson } from './fixtures/build-fixture';

describe('parseServerResponseJson', () => {
  it('returns a well-formed ServerResponse with items', () => {
    const json = buildServerResponseJson({
      featuredKey: 'zc49b03a',
      label: 'アニメ',
      term: '24h',
      itemCount: 7,
    });
    const out = parseServerResponseJson(json);
    expect(out.meta.status).toBe(200);
    expect(out.data.response.$getTeibanRanking.data.label).toBe('アニメ');
    expect(out.data.response.$getTeibanRanking.data.items).toHaveLength(7);
    expect(out.data.response.page?.currentTerm).toBe('24h');
  });

  it('preserves unknown fields via passthrough', () => {
    const obj = JSON.parse(
      buildServerResponseJson({
        featuredKey: 'zc49b03a',
        label: 'アニメ',
        term: '24h',
        itemCount: 1,
      }),
    ) as Record<string, unknown> & {
      data: {
        response: { $getTeibanRanking: { data: { items: Array<Record<string, unknown>> } } };
      };
    };
    const firstItem = obj.data.response.$getTeibanRanking.data.items[0];
    if (firstItem === undefined) throw new Error('expected at least one item');
    firstItem['someUnknownFlag'] = true;
    firstItem['9d091f87'] = false;
    const out = parseServerResponseJson(JSON.stringify(obj));
    const item = out.data.response.$getTeibanRanking.data.items[0] as
      | (Record<string, unknown> & { id: string })
      | undefined;
    expect(item?.someUnknownFlag).toBe(true);
    expect(item?.['9d091f87']).toBe(false);
  });

  it('throws ParseError for invalid JSON', () => {
    expect(() => parseServerResponseJson('{not json')).toThrowError(ParseError);
  });

  it('throws ValidationError for schema mismatch', () => {
    const bad = JSON.stringify({ meta: { status: 'oops' }, data: {} });
    expect(() => parseServerResponseJson(bad)).toThrowError(ValidationError);
  });
});
