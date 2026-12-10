import { describe, expect, test } from 'vitest';
import {
  ngRulesExportFileName,
  ngRulesExportJson,
  parseNgRulesCsv,
  parseNgRulesFile,
  splitCsvRow,
} from './ruleFile';

describe('splitCsvRow', () => {
  test('handles quotes, escaped quotes and commas', () => {
    expect(splitCsvRow('a,b,c')).toEqual(['a', 'b', 'c']);
    expect(splitCsvRow('"a,b","say ""hi""",')).toEqual(['a,b', 'say "hi"', '']);
    expect(splitCsvRow('')).toEqual(['']);
  });
});

describe('parseNgRulesCsv', () => {
  test('reads columns by header name', () => {
    const csv = [
      'pattern,target_type,match_mode,scope_ranking,scope_search,scope_comment,note',
      'ネタバレ,video_title,partial,true,1,false,メモ',
      '"a,b",comment_body,exact,0,false,1,',
      '',
    ].join('\r\n');
    expect(parseNgRulesCsv(csv)).toEqual([
      {
        targetType: 'video_title',
        matchMode: 'partial',
        pattern: 'ネタバレ',
        scopeRanking: true,
        scopeSearch: true,
        scopeComment: false,
        note: 'メモ',
      },
      {
        targetType: 'comment_body',
        matchMode: 'exact',
        pattern: 'a,b',
        scopeRanking: false,
        scopeSearch: false,
        scopeComment: true,
        note: undefined,
      },
    ]);
  });

  test('empty input', () => {
    expect(parseNgRulesCsv('\n \n')).toEqual([]);
    expect(parseNgRulesCsv('pattern,target_type')).toEqual([]);
  });
});

describe('parseNgRulesFile', () => {
  test('chooses the format by extension', () => {
    expect(parseNgRulesFile('rules.CSV', 'pattern\nx')).toEqual([
      {
        targetType: undefined,
        matchMode: undefined,
        pattern: 'x',
        scopeRanking: false,
        scopeSearch: false,
        scopeComment: false,
        note: undefined,
      },
    ]);
    expect(parseNgRulesFile('rules.json', '[{"pattern":"y"}]')).toEqual([{ pattern: 'y' }]);
    expect(() => parseNgRulesFile('rules.json', 'not json')).toThrow();
  });
});

describe('export', () => {
  test('pretty JSON and a timestamped file name', () => {
    expect(ngRulesExportJson([])).toBe('[]');
    expect(ngRulesExportFileName(1700000000000)).toBe('nndd-ng-rules-1700000000000.json');
  });
});
