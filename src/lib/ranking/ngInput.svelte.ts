import {
  addRankingNgRule,
  type NgMatchMode,
  type NgTagKind,
  type NgTargetType,
} from '$lib/stores/ngRules';

/** 改行区切り */
export const LINE_SEPARATED = /\r?\n/;
/** 改行・カンマ・読点区切り */
export const LIST_SEPARATED = /\r?\n|,|、/;
/** 改行・カンマ・読点・空白区切り */
export const WORD_SEPARATED = /\r?\n|,|、|\s+/;

export function isNumericId(s: string): boolean {
  return /^\d+$/.test(s);
}

/** 一括入力を区切って前後の空白を除き、受け付ける値だけを返す */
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
  /** 一致方法の初期値 */
  mode: NgMatchMode;
  /** 一括入力の区切り */
  separator: RegExp;
  /** 追加できる値か (空文字などを弾く) */
  accept: (s: string) => boolean;
};

/** ランキング NG 設定パネルの 1 種類分の入力欄 (単体追加と一括追加) */
export class RankingNgInput {
  input = $state('');
  bulkOpen = $state(false);
  bulkText = $state('');
  mode = $state<NgMatchMode>('exact');
  /** タグ NG でのみ使う */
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
