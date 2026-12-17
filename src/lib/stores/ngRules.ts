import { createPersistedStore } from './persistedStore';

export type NgTargetType =
  | 'video_title'
  | 'uploader'
  | 'uploader_name'
  | 'video_id'
  | 'tag'
  | 'category'
  | 'comment_body'
  | 'comment_user';

export type NgMatchMode = 'exact' | 'partial' | 'regex';

export type NgTagKind = 'lock' | 'user' | 'both';

export type NgRule = {
  id: string;
  targetType: NgTargetType;
  matchMode: NgMatchMode;
  pattern: string;
  scopeRanking: boolean;
  scopeSearch: boolean;
  scopeComment: boolean;
  enabled: boolean;
  tagKind?: NgTagKind;
  ignoreCase?: boolean;
  ignoreNewlines?: boolean;
  note?: string;
  createdAt: number;
  hitCount: number;
  lastHitAt?: number;
};

const KEY = 'nndd:ngRules';

const {
  read,
  write,
  subscribe: subscribeNgRules,
} = createPersistedStore<NgRule[]>({
  key: KEY,
  fallback: () => [],
  validate: (parsed) => (Array.isArray(parsed) ? (parsed as NgRule[]) : []),
});
export { subscribeNgRules };

export function listNgRules(): NgRule[] {
  return read();
}

export function addNgRule(rule: Omit<NgRule, 'id' | 'createdAt' | 'hitCount'>): NgRule {
  const r: NgRule = {
    ...rule,
    id: `ng_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`,
    createdAt: Date.now(),
    hitCount: 0,
  };
  const list = read();
  list.push(r);
  write(list);
  return r;
}

type NgRuleInput = Omit<NgRule, 'id' | 'createdAt' | 'hitCount'>;

function rankingTagKind(r: Pick<NgRule, 'targetType' | 'tagKind'>): NgTagKind | undefined {
  return r.targetType === 'tag' ? (r.tagKind ?? 'both') : undefined;
}

export function findRankingNgDuplicate(
  rules: readonly NgRule[],
  rule: NgRuleInput,
): NgRule | undefined {
  return rules.find(
    (r) =>
      r.enabled &&
      r.scopeRanking &&
      r.targetType === rule.targetType &&
      r.matchMode === rule.matchMode &&
      r.pattern === rule.pattern &&
      rankingTagKind(r) === rankingTagKind(rule) &&
      (r.ignoreCase === true) === (rule.ignoreCase === true) &&
      (r.ignoreNewlines === true) === (rule.ignoreNewlines === true),
  );
}

export function addRankingNgRule(rule: NgRuleInput): NgRule | null {
  if (findRankingNgDuplicate(read(), rule)) return null;
  return addNgRule(rule);
}

export function updateNgRule(id: string, patch: Partial<NgRule>): void {
  const list = read();
  const idx = list.findIndex((r) => r.id === id);
  if (idx < 0) return;
  list[idx] = { ...list[idx], ...patch, id: list[idx].id };
  write(list);
}

export function deleteNgRule(id: string): void {
  const list = read().filter((r) => r.id !== id);
  write(list);
}

export function clearAllNgRules(): void {
  write([]);
}

export function importNgRules(rules: Partial<NgRule>[]): number {
  const list = read();
  let added = 0;
  for (const r of rules) {
    if (!r.targetType || !r.matchMode || !r.pattern) continue;
    list.push({
      id: `ng_${Date.now()}_${Math.random().toString(36).slice(2, 8)}_${added}`,
      targetType: r.targetType,
      matchMode: r.matchMode,
      pattern: r.pattern,
      scopeRanking: r.scopeRanking ?? false,
      scopeSearch: r.scopeSearch ?? true,
      scopeComment: r.scopeComment ?? true,
      enabled: r.enabled ?? true,
      tagKind: r.tagKind,
      ignoreCase: r.ignoreCase === true ? true : undefined,
      ignoreNewlines: r.ignoreNewlines === true ? true : undefined,
      note: r.note,
      createdAt: Date.now(),
      hitCount: 0,
    });
    added += 1;
  }
  write(list);
  return added;
}

export type NiconicoNgItemLike = { type: string; source: string };

export type NiconicoNgImportResult = {
  added: number;
  duplicates: number;
  unsupported: number;
};

export const NICONICO_NG_NOTE = 'ニコニコの NG 設定から取り込み';

export function niconicoNgToRule(
  item: NiconicoNgItemLike,
): Omit<NgRule, 'id' | 'createdAt' | 'hitCount'> | null {
  if (!item.source || !item.source.trim()) return null;
  const base = {
    pattern: item.source,
    scopeComment: true,
    scopeRanking: false,
    scopeSearch: false,
    enabled: true,
    note: NICONICO_NG_NOTE,
  };
  switch (item.type) {
    case 'word':
      return {
        ...base,
        targetType: 'comment_body',
        matchMode: 'partial',
        ignoreCase: true,
        ignoreNewlines: true,
      };
    case 'id':
      return { ...base, targetType: 'comment_user', matchMode: 'exact' };
    default:
      return null;
  }
}

export function importNiconicoNg(items: readonly NiconicoNgItemLike[]): NiconicoNgImportResult {
  const list = read();
  const keyOf = (
    r: Pick<NgRule, 'targetType' | 'matchMode' | 'pattern' | 'ignoreCase' | 'ignoreNewlines'>,
  ) =>
    [
      r.targetType,
      r.matchMode,
      r.pattern,
      r.ignoreCase === true ? 'i' : '',
      r.ignoreNewlines === true ? 'n' : '',
    ].join('\u0000');
  const existing = new Set(list.map(keyOf));
  const result: NiconicoNgImportResult = { added: 0, duplicates: 0, unsupported: 0 };
  const now = Date.now();
  for (const item of items) {
    const rule = niconicoNgToRule(item);
    if (!rule) {
      result.unsupported += 1;
      continue;
    }
    const key = keyOf(rule);
    if (existing.has(key)) {
      result.duplicates += 1;
      continue;
    }
    existing.add(key);
    list.push({
      ...rule,
      id: `ng_${now}_${Math.random().toString(36).slice(2, 8)}_${result.added}`,
      createdAt: now,
      hitCount: 0,
    });
    result.added += 1;
  }
  if (result.added > 0) write(list);
  return result;
}

export function compileRule(rule: NgRule): ((value: string) => boolean) | null {
  if (!rule.enabled) return null;
  const match = compileMatcher(rule);
  if (!match || rule.ignoreNewlines !== true) return match;
  return (v) => match(v.replace(/[\r\n]/g, ''));
}

function compileMatcher(rule: NgRule): ((value: string) => boolean) | null {
  const ignoreCase = rule.ignoreCase === true;
  switch (rule.matchMode) {
    case 'exact': {
      if (!ignoreCase) return (v) => v === rule.pattern;
      const pattern = rule.pattern.toLowerCase();
      return (v) => v.toLowerCase() === pattern;
    }
    case 'partial': {
      if (!ignoreCase) return (v) => v.includes(rule.pattern);
      const pattern = rule.pattern.toLowerCase();
      return (v) => v.toLowerCase().includes(pattern);
    }
    case 'regex': {
      try {
        const re = new RegExp(rule.pattern, ignoreCase ? 'i' : '');
        return (v) => re.test(v);
      } catch {
        return null;
      }
    }
  }
}

export function isValidRegex(src: string): boolean {
  try {
    new RegExp(src);
    return true;
  } catch {
    return false;
  }
}

export type SearchHitLike = {
  contentId?: string;
  title?: string;
  tags?: string;
  userId?: number;
  channelId?: number;
  categoryTags?: string;
  genre?: string;
};

export function isHitBlocked(
  rules: NgRule[],
  hit: SearchHitLike,
): { blocked: boolean; ruleId?: string } {
  for (const r of rules) {
    if (!r.enabled || !r.scopeSearch) continue;
    const match = compileRule(r);
    if (!match) continue;
    let value: string | undefined;
    switch (r.targetType) {
      case 'video_title':
        value = hit.title;
        break;
      case 'video_id':
        value = hit.contentId;
        break;
      case 'tag':
        if (hit.tags) {
          for (const tag of hit.tags.split(/\s+/).filter(Boolean)) {
            if (match(tag)) return { blocked: true, ruleId: r.id };
          }
        }
        continue;
      case 'category':
        value = hit.categoryTags ?? hit.genre;
        break;
      case 'uploader':
        value =
          hit.userId != null
            ? `user/${hit.userId}`
            : hit.channelId != null
              ? `channel/${hit.channelId}`
              : undefined;
        break;
      default:
        continue;
    }
    if (value != null && match(value)) return { blocked: true, ruleId: r.id };
  }
  return { blocked: false };
}

export type CommentLike = {
  content: string;
  userId?: string;
};

export function isCommentBlocked(
  rules: NgRule[],
  c: CommentLike,
): { blocked: boolean; ruleId?: string } {
  for (const r of rules) {
    if (!r.enabled || !r.scopeComment) continue;
    const match = compileRule(r);
    if (!match) continue;
    if (r.targetType === 'comment_body') {
      if (match(c.content)) return { blocked: true, ruleId: r.id };
    } else if (r.targetType === 'comment_user') {
      if (c.userId && match(c.userId)) return { blocked: true, ruleId: r.id };
    }
  }
  return { blocked: false };
}

export function filterSearchHits<T extends SearchHitLike>(rules: NgRule[], hits: T[]): T[] {
  return hits.filter((h) => !isHitBlocked(rules, h).blocked);
}

export function filterComments<T extends CommentLike>(rules: NgRule[], comments: T[]): T[] {
  return comments.filter((c) => !isCommentBlocked(rules, c).blocked);
}

export type RankingItemLike = {
  id: string;
  title: string;
  owner?: {
    id?: string | null;
    name?: string | null;
    ownerType?: string | null;
  } | null;
};

export type RankingTagInfo = {
  name: string;
  isLocked: boolean;
};

export function isRankingItemBlocked(
  rules: NgRule[],
  item: RankingItemLike,
  tags?: ReadonlyArray<RankingTagInfo>,
  genre?: string | null,
): { blocked: boolean; ruleId?: string } {
  for (const r of rules) {
    if (!r.enabled || !r.scopeRanking) continue;
    const match = compileRule(r);
    if (!match) continue;

    switch (r.targetType) {
      case 'video_id':
        if (match(item.id)) return { blocked: true, ruleId: r.id };
        break;
      case 'video_title':
        if (match(item.title)) return { blocked: true, ruleId: r.id };
        break;
      case 'uploader': {
        const ownerId = item.owner?.id;
        if (!ownerId) break;
        const ownerType = item.owner?.ownerType ?? 'user';
        const candidates = [ownerId, `${ownerType}/${ownerId}`, `user/${ownerId}`];
        if (candidates.some((c) => match(c))) return { blocked: true, ruleId: r.id };
        break;
      }
      case 'uploader_name': {
        const name = item.owner?.name;
        if (name && match(name)) return { blocked: true, ruleId: r.id };
        break;
      }
      case 'tag': {
        if (!tags) break;
        const kind: NgTagKind = r.tagKind ?? 'both';
        for (const t of tags) {
          if (kind === 'lock' && !t.isLocked) continue;
          if (kind === 'user' && t.isLocked) continue;
          if (match(t.name)) return { blocked: true, ruleId: r.id };
        }
        break;
      }
      case 'category':
        if (genre && match(genre)) return { blocked: true, ruleId: r.id };
        break;
      default:
        break;
    }
  }
  return { blocked: false };
}
