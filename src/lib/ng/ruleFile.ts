import type { NgMatchMode, NgRule, NgTargetType } from '$lib/stores/ngRules';

export function parseNgRulesCsv(text: string): Partial<NgRule>[] {
  const records = parseCsvRecords(text).filter((r) => r.length > 1 || r[0].trim() !== '');
  if (records.length === 0) return [];
  const header = records[0].map((h) => h.trim());
  const idx = (k: string) => header.indexOf(k);
  const out: Partial<NgRule>[] = [];
  for (let i = 1; i < records.length; i++) {
    const cols = records[i];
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
  return parseCsvRecords(row)[0] ?? [''];
}

function parseCsvRecords(text: string): string[][] {
  const records: string[][] = [];
  let record: string[] = [];
  let cur = '';
  let inQ = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (inQ) {
      if (ch === '"' && text[i + 1] === '"') {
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
      record.push(cur);
      cur = '';
    } else if (ch === '\n' || ch === '\r') {
      if (ch === '\r' && text[i + 1] === '\n') i++;
      record.push(cur);
      records.push(record);
      record = [];
      cur = '';
    } else {
      cur += ch;
    }
  }
  if (cur !== '' || record.length > 0) {
    record.push(cur);
    records.push(record);
  }
  return records;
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
