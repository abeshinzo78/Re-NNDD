import { SvelteMap } from 'svelte/reactivity';
import { fetchInfoBulk, getCachedInfo, type VideoInfo } from '$lib/videoInfo';

export class VideoInfoLoader {
  readonly info: SvelteMap<string, VideoInfo | undefined> = new SvelteMap();
  fetching = $state(false);
  done = $state(0);
  total = $state(0);
  #abort: AbortController | null = null;

  async load(ids: string[]) {
    let needsFetch = false;
    for (const id of ids) {
      const cached = getCachedInfo(id);
      if (cached) {
        this.info.set(id, cached);
      } else {
        if (!this.info.has(id)) this.info.set(id, undefined);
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
      const result = await fetchInfoBulk(ids, {
        concurrency: 8,
        signal: ctrl.signal,
        onProgress: (done, total) => {
          if (this.#abort !== ctrl) return;
          this.done = done;
          this.total = total;
        },
      });
      if (ctrl.signal.aborted) return;
      for (const [id, info] of result) this.info.set(id, info);
    } finally {
      if (this.#abort === ctrl) {
        this.#abort = null;
        this.fetching = false;
      }
    }
  }

  cancel() {
    this.#abort?.abort();
    this.#abort = null;
    this.fetching = false;
  }

  dispose() {
    this.#abort?.abort();
  }
}
