import type { NgMatchMode, NgRule, NgTargetType } from '$lib/stores/ngRules';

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

export function parseNgRulesFile(fileName: string, text: string): Partial<NgRule>[] {
  return fileName.toLowerCase().endsWith('.csv')
    ? parseNgRulesCsv(text)
    : (JSON.parse(text) as Partial<NgRule>[]);
}

export function ngRulesExportJson(rules: NgRule[]): string {
  return JSON.stringify(rules, null, 2);
}

export function ngRulesExportFileName(nowMs: number): string {
  return `nndd-ng-rules-${nowMs}.json`;
}
