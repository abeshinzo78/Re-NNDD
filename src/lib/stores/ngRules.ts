import type { VideoTagInfo } from '$lib/api';
import { createPersistedStore, rand36 } from './persistedStore';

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
export { subscribeNgRules, read as listNgRules };

type NgRuleInput = Omit<NgRule, 'id' | 'createdAt' | 'hitCount'>;

const ngId = (t: number, n?: number) => `ng_${t}_${rand36()}${n === undefined ? '' : `_${n}`}`;

export function addNgRule(rule: NgRuleInput): NgRule {
  const r: NgRule = { ...rule, id: ngId(Date.now()), createdAt: Date.now(), hitCount: 0 };
  const list = read();
  list.push(r);
  write(list);
  return r;
}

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
      id: ngId(Date.now(), added),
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

export function niconicoNgToRule(item: NiconicoNgItemLike): NgRuleInput | null {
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
      id: ngId(now, result.added),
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
  const norm = (s: string) => (ignoreCase ? s.toLowerCase() : s);
  switch (rule.matchMode) {
    case 'exact':
    case 'partial': {
      const p = norm(rule.pattern);
      return rule.matchMode === 'exact' ? (v) => norm(v) === p : (v) => norm(v).includes(p);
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

type BlockResult = { blocked: boolean; ruleId?: string };

function firstBlocking(
  rules: NgRule[],
  scope: 'scopeSearch' | 'scopeComment' | 'scopeRanking',
  hits: (r: NgRule, match: (value: string) => boolean) => boolean,
): BlockResult {
  for (const r of rules) {
    if (!r.enabled || !r[scope]) continue;
    const match = compileRule(r);
    if (match && hits(r, match)) return { blocked: true, ruleId: r.id };
  }
  return { blocked: false };
}

export const isHitBlocked = (rules: NgRule[], hit: SearchHitLike): BlockResult =>
  firstBlocking(rules, 'scopeSearch', (r, match) => {
    let value: string | undefined;
    switch (r.targetType) {
      case 'video_title':
        value = hit.title;
        break;
      case 'video_id':
        value = hit.contentId;
        break;
      case 'tag':
        return (
          !!hit.tags &&
          hit.tags
            .split(/\s+/)
            .filter(Boolean)
            .some((t) => match(t))
        );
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
    }
    return value != null && match(value);
  });

export type CommentLike = {
  content: string;
  userId?: string;
};

export const isCommentBlocked = (rules: NgRule[], c: CommentLike): BlockResult =>
  firstBlocking(rules, 'scopeComment', (r, match) =>
    r.targetType === 'comment_body'
      ? match(c.content)
      : r.targetType === 'comment_user' && !!c.userId && match(c.userId),
  );

export const filterSearchHits = <T extends SearchHitLike>(rules: NgRule[], hits: T[]): T[] =>
  hits.filter((h) => !isHitBlocked(rules, h).blocked);

export const filterComments = <T extends CommentLike>(rules: NgRule[], comments: T[]): T[] =>
  comments.filter((c) => !isCommentBlocked(rules, c).blocked);

export type RankingItemLike = {
  id: string;
  title: string;
  owner?: {
    id?: string | null;
    name?: string | null;
    ownerType?: string | null;
  } | null;
};

export type RankingTagInfo = VideoTagInfo;

export const isRankingItemBlocked = (
  rules: NgRule[],
  item: RankingItemLike,
  tags?: ReadonlyArray<RankingTagInfo>,
  genre?: string | null,
): BlockResult =>
  firstBlocking(rules, 'scopeRanking', (r, match) => {
    switch (r.targetType) {
      case 'video_id':
        return match(item.id);
      case 'video_title':
        return match(item.title);
      case 'uploader': {
        const ownerId = item.owner?.id;
        const ownerType = item.owner?.ownerType ?? 'user';
        return (
          !!ownerId && [ownerId, `${ownerType}/${ownerId}`, `user/${ownerId}`].some((c) => match(c))
        );
      }
      case 'uploader_name':
        return !!item.owner?.name && match(item.owner.name);
      case 'tag': {
        const kind: NgTagKind = r.tagKind ?? 'both';
        return !!tags?.some(
          (t) =>
            !(kind === 'lock' && !t.isLocked) && !(kind === 'user' && t.isLocked) && match(t.name),
        );
      }
      case 'category':
        return !!genre && match(genre);
      default:
        return false;
    }
  });
