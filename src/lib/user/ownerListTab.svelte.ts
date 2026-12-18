import type { UserVideoItem } from '$lib/api';

export class OwnerListTab<T> {
  items = $state<T[]>([]);
  loading = $state(false);
  error = $state<string | null>(null);
  loadedFor = $state<string | null>(null);

  expandedId = $state<string | null>(null);
  videos = $state<UserVideoItem[]>([]);
  videosLoading = $state(false);
  videosError = $state<string | null>(null);

  #currentUserId: () => string;
  #fetchList: (userId: string) => Promise<{ items: T[] }>;
  #fetchVideos: (id: string) => Promise<{ items: UserVideoItem[] }>;
  #videosRequest = 0;

  constructor(
    currentUserId: () => string,
    fetchList: (userId: string) => Promise<{ items: T[] }>,
    fetchVideos: (id: string) => Promise<{ items: UserVideoItem[] }>,
  ) {
    this.#currentUserId = currentUserId;
    this.#fetchList = fetchList;
    this.#fetchVideos = fetchVideos;
  }

  async load() {
    const target = this.#currentUserId();
    this.loading = true;
    this.error = null;
    try {
      const resp = await this.#fetchList(target);
      if (target !== this.#currentUserId()) return;
      this.items = resp.items;
      this.loadedFor = target;
    } catch (e) {
      if (target !== this.#currentUserId()) return;
      this.error = String(e);
      this.loadedFor = target;
    } finally {
      this.loading = false;
    }
  }

  collapse() {
    this.#videosRequest += 1;
    this.expandedId = null;
    this.videos = [];
    this.videosLoading = false;
    this.videosError = null;
  }

  async toggle(id: string) {
    if (this.expandedId === id) {
      this.collapse();
      return;
    }
    const request = ++this.#videosRequest;
    this.expandedId = id;
    this.videos = [];
    this.videosError = null;
    this.videosLoading = true;
    try {
      const resp = await this.#fetchVideos(id);
      if (request !== this.#videosRequest) return;
      this.videos = resp.items;
    } catch (e) {
      if (request !== this.#videosRequest) return;
      this.videosError = String(e);
    } finally {
      if (request === this.#videosRequest) this.videosLoading = false;
    }
  }
}
