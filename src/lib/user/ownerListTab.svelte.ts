import type { UserVideoItem } from '$lib/api';

/**
 * ユーザーページの「マイリスト」「シリーズ」タブの状態。
 * 一覧の読み込みと、開いた 1 件の動画一覧の読み込みを受け持つ。
 */
export class OwnerListTab<T> {
  items = $state<T[]>([]);
  loading = $state(false);
  error = $state<string | null>(null);
  /** 一覧を読み込み済みのユーザー ID (失敗した場合も含む) */
  loadedFor = $state<string | null>(null);

  expandedId = $state<string | null>(null);
  videos = $state<UserVideoItem[]>([]);
  videosLoading = $state(false);

  #currentUserId: () => string;
  #fetchList: (userId: string) => Promise<{ items: T[] }>;
  #fetchVideos: (id: string) => Promise<{ items: UserVideoItem[] }>;

  /**
   * @param currentUserId 表示中のユーザー ID。読み込み中に別ユーザーへ移ったら結果を捨てる
   * @param fetchList ユーザーの一覧を取得する
   * @param fetchVideos 一覧の 1 件に含まれる動画を取得する
   */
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

  /** 開いている項目を閉じる */
  collapse() {
    this.expandedId = null;
    this.videos = [];
  }

  /** 項目を開いて動画一覧を読み込む。既に開いていれば閉じる */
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
