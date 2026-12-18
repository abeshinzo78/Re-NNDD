import {
  addRankingNgRule,
  type NgMatchMode,
  type NgTagKind,
  type NgTargetType,
} from '$lib/stores/ngRules';

export const LINE_SEPARATED = /\r?\n/;
export const LIST_SEPARATED = /\r?\n|,|、/;
export const WORD_SEPARATED = /\r?\n|,|、|\s+/;

export function isNumericId(s: string): boolean {
  return /^\d+$/.test(s);
}

export function splitBulkInput(
  text: string,
  separator: RegExp,
  accept: (s: string) => boolean,
): string[] {
  return text
    .split(separator)
    .map((s) => s.trim())
    .filter((s) => accept(s));
}

type RankingNgInputOptions = {
  targetType: NgTargetType;
  mode: NgMatchMode;
  separator: RegExp;
  accept: (s: string) => boolean;
};

export class RankingNgInput {
  input = $state('');
  bulkOpen = $state(false);
  bulkText = $state('');
  mode = $state<NgMatchMode>('exact');
  tagKind = $state<NgTagKind>('both');
  #opts: RankingNgInputOptions;

  constructor(opts: RankingNgInputOptions) {
    this.#opts = opts;
    this.mode = opts.mode;
  }

  #addRule(pattern: string) {
    const rule = {
      targetType: this.#opts.targetType,
      matchMode: this.mode,
      pattern,
      scopeRanking: true,
      scopeSearch: false,
      scopeComment: false,
      enabled: true,
    };
    addRankingNgRule(this.#opts.targetType === 'tag' ? { ...rule, tagKind: this.tagKind } : rule);
  }

  add() {
    const p = this.input.trim();
    if (!this.#opts.accept(p)) return;
    this.#addRule(p);
    this.input = '';
  }

  addBulk() {
    const lines = splitBulkInput(this.bulkText, this.#opts.separator, this.#opts.accept);
    if (lines.length === 0) return;
    for (const p of lines) this.#addRule(p);
    this.bulkText = '';
    this.bulkOpen = false;
  }
}
