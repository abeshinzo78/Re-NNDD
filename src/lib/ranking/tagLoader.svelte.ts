import { SvelteMap } from 'svelte/reactivity';
import { fetchTagsBulk, getCachedTags } from '$lib/rankingTags';
import type { RankingTagInfo } from '$lib/stores/ngRules';

/** タグ NG を判定するために、ランキング項目のタグを取得しておく */
export class RankingTagLoader {
  /** 動画 ID → タグ。取得待ちの間は undefined */
  readonly tags: SvelteMap<string, RankingTagInfo[] | undefined> = new SvelteMap();
  fetching = $state(false);
  done = $state(0);
  total = $state(0);
  #abort: AbortController | null = null;

  /** キャッシュに無いタグをまとめて取得する。前回の取得は中断する */
  async load(ids: string[]) {
    let needsFetch = false;
    for (const id of ids) {
      const cached = getCachedTags(id);
      if (cached) {
        this.tags.set(id, cached);
      } else {
        if (!this.tags.has(id)) this.tags.set(id, undefined);
        needsFetch = true;
      }
    }
    if (!needsFetch) return;

    this.#abort?.abort();
    const ctrl = new AbortController();
    this.#abort = ctrl;
    this.fetching = true;
    this.done = 0;
    this.total = ids.length;
    try {
      const result = await fetchTagsBulk(ids, {
        concurrency: 8,
        signal: ctrl.signal,
        onProgress: (done, total) => {
          if (this.#abort !== ctrl) return;
          this.done = done;
          this.total = total;
        },
      });
      if (ctrl.signal.aborted) return;
      for (const [id, tags] of result) this.tags.set(id, tags);
    } finally {
      if (this.#abort === ctrl) {
        this.#abort = null;
        this.fetching = false;
      }
    }
  }

  /** 取得中なら中断して進捗表示を消す */
  cancel() {
    this.#abort?.abort();
    this.#abort = null;
    this.fetching = false;
  }

  /** ページ離脱時: 取得中なら中断する */
  dispose() {
    this.#abort?.abort();
  }
}
