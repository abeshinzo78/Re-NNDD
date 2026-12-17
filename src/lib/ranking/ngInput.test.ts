import { beforeEach, describe, expect, test, vi } from 'vitest';

const mocks = vi.hoisted(() => ({ addRankingNgRule: vi.fn() }));
vi.mock('$lib/stores/ngRules', () => mocks);

import {
  isNumericId,
  LINE_SEPARATED,
  LIST_SEPARATED,
  RankingNgInput,
  splitBulkInput,
  WORD_SEPARATED,
} from './ngInput.svelte';

beforeEach(() => {
  mocks.addRankingNgRule.mockReset();
});

describe('splitBulkInput', () => {
  test('separators', () => {
    expect(splitBulkInput('a、b,\nc\r\nd e', LIST_SEPARATED, Boolean)).toEqual([
      'a',
      'b',
      'c',
      'd e',
    ]);
    expect(splitBulkInput('1 2,3\n x', WORD_SEPARATED, isNumericId)).toEqual(['1', '2', '3']);
    expect(splitBulkInput(' a, b \n\n c ', LINE_SEPARATED, Boolean)).toEqual(['a, b', 'c']);
  });

  test('isNumericId', () => {
    expect(isNumericId('123')).toBe(true);
    expect(isNumericId('')).toBe(false);
    expect(isNumericId('12a')).toBe(false);
  });
});

describe('RankingNgInput', () => {
  test('adds a ranking-only tag rule with the tag kind', () => {
    const input = new RankingNgInput({
      targetType: 'tag',
      mode: 'partial',
      separator: LIST_SEPARATED,
      accept: Boolean,
    });
    input.tagKind = 'lock';
    input.input = '  ゲーム ';
    input.add();
    expect(mocks.addRankingNgRule).toHaveBeenCalledTimes(1);
    const rule = mocks.addRankingNgRule.mock.calls[0][0];
    expect(rule).toEqual({
      targetType: 'tag',
      matchMode: 'partial',
      pattern: 'ゲーム',
      scopeRanking: true,
      scopeSearch: false,
      scopeComment: false,
      enabled: true,
      tagKind: 'lock',
    });
    expect(Object.keys(rule).at(-1)).toBe('tagKind');
    expect(input.input).toBe('');
  });

  test('other rules have no tag kind', () => {
    const input = new RankingNgInput({
      targetType: 'video_title',
      mode: 'partial',
      separator: LINE_SEPARATED,
      accept: Boolean,
    });
    input.mode = 'exact';
    input.input = 'タイトル';
    input.add();
    expect(mocks.addRankingNgRule.mock.calls[0][0]).not.toHaveProperty('tagKind');
    expect(mocks.addRankingNgRule.mock.calls[0][0].matchMode).toBe('exact');
  });

  test('rejected input is kept', () => {
    const input = new RankingNgInput({
      targetType: 'uploader',
      mode: 'exact',
      separator: WORD_SEPARATED,
      accept: isNumericId,
    });
    input.input = 'abc';
    input.add();
    expect(mocks.addRankingNgRule).not.toHaveBeenCalled();
    expect(input.input).toBe('abc');
  });

  test('bulk add adds every accepted value and closes the form', () => {
    const input = new RankingNgInput({
      targetType: 'uploader',
      mode: 'exact',
      separator: WORD_SEPARATED,
      accept: isNumericId,
    });
    input.bulkOpen = true;
    input.bulkText = '1 x 2,3';
    input.addBulk();
    expect(mocks.addRankingNgRule.mock.calls.map((c) => c[0].pattern)).toEqual(['1', '2', '3']);
    expect(input.bulkText).toBe('');
    expect(input.bulkOpen).toBe(false);
  });

  test('bulk add with nothing accepted keeps the form open', () => {
    const input = new RankingNgInput({
      targetType: 'video_id',
      mode: 'exact',
      separator: WORD_SEPARATED,
      accept: Boolean,
    });
    input.bulkOpen = true;
    input.bulkText = ' \n ';
    input.addBulk();
    expect(mocks.addRankingNgRule).not.toHaveBeenCalled();
    expect(input.bulkOpen).toBe(true);
    expect(input.bulkText).toBe(' \n ');
  });
});
