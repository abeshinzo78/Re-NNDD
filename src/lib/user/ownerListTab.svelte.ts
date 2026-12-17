import type { UserVideoItem } from '$lib/api';

export class OwnerListTab<T> {
  items = $state<T[]>([]);
  loading = $state(false);
  error = $state<string | null>(null);
  loadedFor = $state<string | null>(null);

  expandedId = $state<string | null>(null);
  videos = $state<UserVideoItem[]>([]);
  videosLoading = $state(false);

  #currentUserId: () => string;
  #fetchList: (userId: string) => Promise<{ items: T[] }>;
  #fetchVideos: (id: string) => Promise<{ items: UserVideoItem[] }>;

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
    this.expandedId = null;
    this.videos = [];
  }

  async toggle(id: string) {
    if (this.expandedId === id) {
      this.collapse();
      return;
    }
    this.expandedId = id;
    this.videosLoading = true;
    try {
      const resp = await this.#fetchVideos(id);
      this.videos = resp.items;
    } catch {
      this.videos = [];
    } finally {
      this.videosLoading = false;
    }
  }
}
