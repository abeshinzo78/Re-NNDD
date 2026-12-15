import type { NgMatchMode, NgRule, NgTargetType } from '$lib/stores/ngRules';

// NG ルールのインポート / エクスポート用ファイル形式。

/**
 * ヘッダー行付きの CSV を読む。列は target_type, match_mode, pattern, scope_ranking,
 * scope_search, scope_comment, note (順不同)。真偽値は "true" か "1"。
 */
export function parseNgRulesCsv(text: string): Partial<NgRule>[] {
  const lines = text.split(/\r?\n/).filter((l) => l.trim());
  if (lines.length === 0) return [];
  const header = lines[0].split(',').map((h) => h.trim());
  const idx = (k: string) => header.indexOf(k);
  const out: Partial<NgRule>[] = [];
  for (let i = 1; i < lines.length; i++) {
    const cols = splitCsvRow(lines[i]);
    const rule: Partial<NgRule> = {
      targetType: cols[idx('target_type')] as NgTargetType,
      matchMode: cols[idx('match_mode')] as NgMatchMode,
      pattern: cols[idx('pattern')],
      scopeRanking: cols[idx('scope_ranking')] === 'true' || cols[idx('scope_ranking')] === '1',
      scopeSearch: cols[idx('scope_search')] === 'true' || cols[idx('scope_search')] === '1',
      scopeComment: cols[idx('scope_comment')] === 'true' || cols[idx('scope_comment')] === '1',
      note: cols[idx('note')] || undefined,
    };
    out.push(rule);
  }
  return out;
}

/** CSV の 1 行を列に分ける。"..." の中のカンマと "" (二重引用符) を扱う */
export function splitCsvRow(row: string): string[] {
  const out: string[] = [];
  let cur = '';
  let inQ = false;
  for (let i = 0; i < row.length; i++) {
    const ch = row[i];
    if (inQ) {
      if (ch === '"' && row[i + 1] === '"') {
        cur += '"';
        i++;
      } else if (ch === '"') {
        inQ = false;
      } else {
        cur += ch;
      }
    } else if (ch === '"') {
      inQ = true;
    } else if (ch === ',') {
      out.push(cur);
      cur = '';
    } else {
      cur += ch;
    }
  }
  out.push(cur);
  return out;
}

/** インポートするファイルを読む。拡張子が .csv なら CSV、それ以外は JSON 配列として扱う */
export function parseNgRulesFile(fileName: string, text: string): Partial<NgRule>[] {
  return fileName.toLowerCase().endsWith('.csv')
    ? parseNgRulesCsv(text)
    : (JSON.parse(text) as Partial<NgRule>[]);
}

/** エクスポートする JSON */
export function ngRulesExportJson(rules: NgRule[]): string {
  return JSON.stringify(rules, null, 2);
}

/** エクスポートファイル名 */
export function ngRulesExportFileName(nowMs: number): string {
  return `nndd-ng-rules-${nowMs}.json`;
}
