<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { searchShortRanking } from '$lib/api';
  import { GENRE_KEY_BY_NAME, type RankingItem } from '$lib/nicoran';
  import {
    isShortGenre,
    RANKING_GENRES,
    RANKING_TERMS,
    rankingThumbnailUrl,
    rankNumber,
    SHORT_RANKING_PAGE_SIZE,
    SHORT_RANKING_SORTS,
    shortGenreParam,
    shortRankingLabel,
    type GenreName,
    type RankingTerm,
    type ShortSortKey,
  } from '$lib/ranking/options';
  import { VideoInfoLoader } from '$lib/videoInfoLoader.svelte';
  import { fetchRankingPage } from '$lib/rankingFetch';
  import { formatNumber, formatDate, formatDuration, videoUrl } from '$lib/format';
  import { quickDownload } from '$lib/quickDownload';
  import {
    addRankingNgRule,
    isRankingItemBlocked,
    listNgRules,
    subscribeNgRules,
    type NgRule,
    type NgTagKind,
    type NgTargetType,
  } from '$lib/stores/ngRules';
  import type { VideoInfo } from '$lib/videoInfo';
  import { thumbFallback } from '$lib/thumbnail';
  import RankingNgPanel from '$lib/RankingNgPanel.svelte';
  import { showToast } from '$lib/toastStore.svelte';
  import VideoActionMenu from '$lib/VideoActionMenu.svelte';

  let genre = $state<GenreName>('all');
  let term = $state<RankingTerm>('24h');
  let page = $state(1);
  let rankShort = $state(false);
  let shortSort = $state<ShortSortKey>('hot');

  let pending = $state(false);
  let error = $state<string | null>(null);
  let items = $state<RankingItem[]>([]);
  let hasNext = $state(false);
  let label = $state('');
  let fetchedAt = $state<string | null>(null);

  let ngRules = $state<NgRule[]>([]);
  let ngUnsub: (() => void) | null = null;
  let showNgPanel = $state(false);
  let rankingRuleCount = $state(0);

  const infoLoader = new VideoInfoLoader();

  let needsInfo = $derived(
    ngRules.some(
      (r) => r.enabled && r.scopeRanking && (r.targetType === 'tag' || r.targetType === 'category'),
    ),
  );

  let displayed = $derived(applyNgFilter(items, ngRules, infoLoader.info));
  let blockedCount = $derived(items.length - displayed.length);

  function applyNgFilter(
    rankingItems: RankingItem[],
    rules: NgRule[],
    infos: ReadonlyMap<string, VideoInfo | undefined>,
  ): RankingItem[] {
    return rankingItems.filter((item) => {
      const info = infos.get(item.id);
      const r = isRankingItemBlocked(
        rules,
        {
          id: item.id,
          title: item.title,
          owner: item.owner ?? null,
        },
        info?.tags,
        info?.genre,
      );
      return !r.blocked;
    });
  }

  onMount(() => {
    ngRules = listNgRules();
    ngUnsub = subscribeNgRules(() => (ngRules = listNgRules()));
    void runFetch();

    return () => {
      ngUnsub?.();
      infoLoader.dispose();
    };
  });

  $effect(() => {
    const _ = needsInfo;
    const ids = items.map((i) => i.id);
    if (_ && ids.length > 0) {
      untrack(() => void infoLoader.load(ids));
    } else if (!_ && untrack(() => infoLoader.fetching)) {
      infoLoader.cancel();
    }
  });

  let fetchSeq = 0;

  async function runFetch() {
    const seq = ++fetchSeq;
    pending = true;
    error = null;
    try {
      if (rankShort) {
        const resp = await searchShortRanking({
          sortKey: shortSort,
          genre: shortGenreParam(genre),
          page,
          pageSize: SHORT_RANKING_PAGE_SIZE,
        });
        if (seq !== fetchSeq) return;
        items = resp.items;
        hasNext = resp.hasNext;
        label = shortRankingLabel(genre, shortSort);
      } else {
        const genreKey = GENRE_KEY_BY_NAME[genre];
        const parsed = await fetchRankingPage(genreKey, term, page);
        if (seq !== fetchSeq) return;
        const ranking = parsed.data.response.$getTeibanRanking.data;
        items = ranking.items;
        hasNext = ranking.hasNext;
        label = ranking.label;
      }
      fetchedAt = new Date().toISOString();
    } catch (e) {
      if (seq !== fetchSeq) return;
      error = String(e);
      items = [];
      hasNext = false;
    } finally {
      if (seq === fetchSeq) pending = false;
    }
  }

  function onChangeGenre(g: GenreName) {
    if (rankShort && !isShortGenre(g)) return;
    genre = g;
    page = 1;
    void runFetch();
  }

  function onChangeTerm(t: RankingTerm) {
    term = t;
    page = 1;
    void runFetch();
  }

  function onChangeShortSort(s: ShortSortKey) {
    shortSort = s;
    page = 1;
    void runFetch();
  }

  function onToggleShort() {
    rankShort = !rankShort;
    page = 1;
    if (rankShort && !isShortGenre(genre)) genre = 'all';
    void runFetch();
  }

  function goPage(p: number) {
    page = p;
    void runFetch();
  }

  let dlPending = $state<Set<string>>(new Set());

  async function onDownload(id: string) {
    dlPending = new Set([...dlPending, id]);
    const result = await quickDownload(id);
    showToast(result.message, result.ok ? 'ok' : 'error');
    dlPending = new Set([...dlPending].filter((x) => x !== id));
  }

  let ngMenuFor = $state<string | null>(null);

  function doNg(targetType: NgTargetType, pattern: string, opts: { tagKind?: NgTagKind } = {}) {
    addRankingNgRule({
      targetType,
      matchMode: targetType === 'video_title' || targetType === 'tag' ? 'partial' : 'exact',
      pattern,
      scopeRanking: true,
      scopeSearch: false,
      scopeComment: false,
      enabled: true,
      tagKind: opts.tagKind,
    });
    ngMenuFor = null;
  }

  $effect(() => {
    if (ngMenuFor != null) {
      const localMenuFor = ngMenuFor;
      setTimeout(() => {
        if (ngMenuFor === localMenuFor) {
          const handler = (e: MouseEvent) => {
            if ((e.target as HTMLElement).closest('.ng-btn') != null) return;
            if ((e.target as HTMLElement).closest('.ng-menu') != null) return;
            ngMenuFor = null;
            document.removeEventListener('click', handler);
          };
          document.addEventListener('click', handler, { once: true });
        }
      }, 0);
    }
  });
</script>

<section>
  <h2>ランキング</h2>
  <p class="muted">ジャンル別のニコニコ動画ランキングを表示。</p>

  <div class="controls">
    <div class="genre-chips">
      {#each RANKING_GENRES as g (g.value)}
        <button
          class="chip"
          class:active={genre === g.value}
          class:disabled={rankShort && !isShortGenre(g.value)}
          disabled={rankShort && !isShortGenre(g.value)}
          title={rankShort && !isShortGenre(g.value)
            ? 'このジャンルはショートで指定できません'
            : ''}
          onclick={() => onChangeGenre(g.value)}
        >
          {g.label}
        </button>
      {/each}
    </div>

    <div class="row">
      {#if rankShort}
        <div class="term-tabs">
          {#each SHORT_RANKING_SORTS as s (s.value)}
            <button
              class="tab"
              class:active={shortSort === s.value}
              onclick={() => onChangeShortSort(s.value)}
            >
              {s.label}
            </button>
          {/each}
        </div>
      {:else}
        <div class="term-tabs">
          {#each RANKING_TERMS as t (t.value)}
            <button
              class="tab"
              class:active={term === t.value}
              onclick={() => onChangeTerm(t.value)}
            >
              {t.label}
            </button>
          {/each}
        </div>
      {/if}
      <label class="short-rank-toggle">
        <input type="checkbox" checked={rankShort} onchange={onToggleShort} />
        <span>ショート</span>
      </label>
      <button
        type="button"
        class="ng-panel-toggle"
        class:active={showNgPanel}
        onclick={() => (showNgPanel = !showNgPanel)}
        aria-expanded={showNgPanel}
      >
        <span class="caret">{showNgPanel ? '▼' : '▶'}</span>
        ランキングNG設定 ({rankingRuleCount})
      </button>
    </div>
  </div>

  {#if showNgPanel}
    <RankingNgPanel onChange={(n) => (rankingRuleCount = n)} />
  {/if}

  {#if error}
    <div class="error" role="alert">エラー: {error}</div>
  {/if}

  {#if infoLoader.fetching}
    <div class="tag-progress">
      タグ・ジャンルを取得中… {infoLoader.done} / {infoLoader.total}
    </div>
  {/if}

  {#if items.length > 0}
    <div class="meta">
      <span>{label}</span>
      <span class="dot">&middot;</span>
      <span>{displayed.length} 件</span>
      {#if blockedCount > 0}
        <span class="dot">&middot;</span>
        <span class="ng-note">NG: {blockedCount} 件除外中</span>
      {/if}
      {#if fetchedAt}
        <span class="dot">&middot;</span>
        <span class="muted">{formatDate(fetchedAt)} 取得</span>
      {/if}
    </div>

    {#if displayed.length === 0}
      <p class="muted">このページの動画はすべて NG で除外されています。</p>
    {/if}

    <ol class="ranking">
      {#each displayed as item, i (item.id)}
        {@const thumbUrl = rankingThumbnailUrl(item)}
        <li class="rank-item">
          <span class="rank-num">{rankNumber(i, page, rankShort)}</span>

          {#if thumbUrl}
            <a href="/video/{item.id}?from=ranking">
              <img
                class="thumb"
                src={thumbUrl ?? ''}
                alt=""
                loading="lazy"
                decoding="async"
                use:thumbFallback={{ videoId: item.id }}
              />
            </a>
          {:else}
            <div class="thumb placeholder"></div>
          {/if}

          <div class="info">
            <div class="title">
              <a href="/video/{item.id}?from=ranking">{item.title}</a>
              <a
                class="external"
                href={videoUrl(item.id)}
                target="_blank"
                rel="noreferrer noopener"
                title="ニコニコで開く">&nearr;</a
              >
            </div>
            <div class="row-meta muted">
              <span>{item.id}</span>
              {#if item.duration != null}
                <span class="dot">&middot;</span>
                <span>{formatDuration(item.duration)}</span>
              {/if}
              {#if item.registeredAt}
                <span class="dot">&middot;</span>
                <span>{formatDate(item.registeredAt!)}</span>
              {/if}
              {#if item.owner?.name}
                <span class="dot">&middot;</span>
                <span>{item.owner.name}</span>
              {/if}
            </div>
            <div class="row-meta">
              {#if item.count?.view != null}
                <span>再生 {formatNumber(item.count.view)}</span>
              {/if}
              {#if item.count?.comment != null}
                <span class="dot">&middot;</span>
                <span>コメ {formatNumber(item.count.comment)}</span>
              {/if}
              {#if item.count?.mylist != null}
                <span class="dot">&middot;</span>
                <span>マイリスト {formatNumber(item.count.mylist)}</span>
              {/if}
              {#if item.count?.like != null}
                <span class="dot">&middot;</span>
                <span>いいね {formatNumber(item.count.like)}</span>
              {/if}
            </div>
          </div>

          <div class="actions">
            <button
              type="button"
              class="ng-btn"
              onclick={() => (ngMenuFor = ngMenuFor === item.id ? null : item.id)}
              aria-label="NG に追加"
              title="NG に追加">&#x1F6AB;</button
            >
            {#if ngMenuFor === item.id}
              <div class="ng-menu" role="menu">
                <button
                  type="button"
                  class="ng-menu-item"
                  onclick={() => doNg('video_id', item.id)}
                >
                  この動画を NG
                </button>
                <button
                  type="button"
                  class="ng-menu-item"
                  onclick={() => doNg('video_title', item.title)}
                >
                  このタイトルで NG（部分一致）
                </button>
                {#if item.owner?.id}
                  <button
                    type="button"
                    class="ng-menu-item"
                    onclick={() =>
                      doNg('uploader', `${item.owner!.ownerType ?? 'user'}/${item.owner!.id}`)}
                  >
                    この投稿者 ({item.owner!.name ?? item.owner!.id}) を NG
                  </button>
                {/if}
                {#if item.owner?.name}
                  <button
                    type="button"
                    class="ng-menu-item"
                    onclick={() => doNg('uploader_name', item.owner!.name!)}
                  >
                    投稿者名「{item.owner!.name}」を NG（完全一致）
                  </button>
                {/if}
              </div>
            {/if}
            <button
              type="button"
              class="dl-btn"
              disabled={dlPending.has(item.id)}
              onclick={() => onDownload(item.id)}
              aria-label="DL"
              title="ライブラリにダウンロード"
              >{dlPending.has(item.id) ? '\u23F3' : '\u2B07'}</button
            >
            <VideoActionMenu
              video={{
                contentId: item.id,
                videoId: item.id,
                title: item.title,
                thumbnailUrl: thumbUrl ?? null,
                lengthSeconds: item.duration ?? null,
                viewCounter: item.count?.view ?? null,
                source: 'ranking',
              }}
              compact={true}
            />
          </div>
        </li>
      {/each}
    </ol>
  {:else if !pending}
    <p class="muted">結果なし</p>
  {/if}

  {#if items.length > 0 || page > 1}
    <div class="pagination">
      {#if page > 1}
        <button type="button" onclick={() => goPage(page - 1)}>&larr; 前へ</button>
      {/if}
      <span class="muted">ページ {page}</span>
      {#if hasNext}
        <button type="button" onclick={() => goPage(page + 1)}>次へ &rarr;</button>
      {/if}
    </div>
  {/if}

  {#if pending && items.length === 0}
    <p class="muted">読み込み中…</p>
  {/if}
</section>

<style>
  h2 {
    margin-top: 0;
  }
  .muted {
    color: var(--theme-text-muted);
  }
  .controls {
    margin-bottom: 16px;
  }
  .genre-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 10px;
  }
  .chip {
    padding: 4px 10px;
    border: 1px solid var(--theme-border-strong);
    border-radius: 999px;
    background: var(--theme-surface-2);
    color: var(--theme-text-soft);
    font-size: 13px;
    cursor: pointer;
  }
  .chip:hover {
    background: var(--theme-border-strong);
    border-color: var(--theme-border-focus);
  }
  .chip.active {
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
    border-color: var(--theme-accent);
  }
  .chip.disabled,
  .chip:disabled {
    opacity: 0.35;
    cursor: not-allowed;
    background: var(--theme-surface-2);
    color: var(--theme-text-muted);
  }
  .short-rank-toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 13px;
    color: var(--theme-text-soft);
    cursor: pointer;
    user-select: none;
    padding: 4px 8px;
    border: 1px solid var(--theme-border-strong);
    border-radius: 6px;
    background: var(--theme-surface-2);
  }
  .short-rank-toggle:hover {
    background: var(--theme-border-strong);
  }
  .short-rank-toggle input {
    accent-color: var(--theme-accent);
    margin: 0;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }
  .term-tabs {
    display: flex;
    gap: 4px;
  }
  .tab {
    padding: 5px 12px;
    border: 1px solid var(--theme-border-strong);
    border-radius: 6px;
    background: var(--theme-surface-2);
    color: var(--theme-text-soft);
    font-size: 13px;
    cursor: pointer;
  }
  .tab:hover {
    background: var(--theme-border-strong);
  }
  .tab.active {
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
    border-color: var(--theme-accent);
  }
  .ng-panel-toggle {
    margin-left: auto;
    padding: 5px 12px;
    border: 1px solid var(--theme-accent-soft, rgba(99, 102, 241, 0.4));
    border-radius: 6px;
    background: var(--theme-accent-bg, rgba(99, 102, 241, 0.18));
    color: var(--theme-accent-soft, #a5b4fc);
    font-size: 13px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .ng-panel-toggle:hover {
    background: var(--theme-accent-bg, rgba(99, 102, 241, 0.28));
  }
  .ng-panel-toggle.active {
    background: var(--theme-accent);
    border-color: var(--theme-accent);
    color: var(--theme-accent-fg);
  }
  .ng-panel-toggle .caret {
    font-size: 10px;
  }
  .tag-progress {
    background: var(--theme-accent-bg, rgba(99, 102, 241, 0.18));
    border: 1px solid var(--theme-accent-soft, rgba(99, 102, 241, 0.4));
    color: var(--theme-accent-soft, #a5b4fc);
    padding: 6px 10px;
    border-radius: 6px;
    margin: 8px 0;
    font-size: 12px;
  }
  .error {
    background: var(--theme-danger-bg);
    border: 1px solid var(--theme-danger-border);
    color: var(--theme-danger-text);
    padding: 10px 12px;
    border-radius: 6px;
    margin-bottom: 12px;
    font-size: 13px;
    white-space: pre-wrap;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    margin: 12px 0;
    font-size: 13px;
  }
  .dot {
    color: var(--theme-text-faint);
  }
  .ng-note {
    background: var(--theme-danger-bg-2);
    color: var(--theme-danger-text);
    padding: 1px 8px;
    border-radius: 999px;
    font-size: 11px;
  }
  .ranking {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    counter-reset: none;
  }
  .rank-item {
    position: relative;
    display: grid;
    grid-template-columns: 36px 160px 1fr;
    gap: 8px 10px;
    padding: 8px;
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border);
    border-radius: 8px;
    align-items: start;
  }
  .rank-num {
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 16px;
    font-weight: 700;
    color: var(--theme-text-muted);
    min-height: 90px;
  }
  .rank-item:nth-child(1) .rank-num {
    color: var(--theme-medal-gold);
  }
  .rank-item:nth-child(2) .rank-num {
    color: var(--theme-medal-silver);
  }
  .rank-item:nth-child(3) .rank-num {
    color: var(--theme-medal-bronze);
  }
  .thumb {
    width: 160px;
    height: 90px;
    object-fit: cover;
    background: var(--theme-bg);
    border-radius: 4px;
  }
  .thumb.placeholder {
    border: 1px dashed var(--theme-border-strong);
  }
  .info {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .title {
    padding-right: 68px;
  }
  .title a {
    color: var(--theme-text);
    text-decoration: none;
    font-weight: 600;
  }
  .title a:hover {
    text-decoration: underline;
  }
  .title .external {
    color: var(--theme-accent-soft);
    margin-left: 6px;
    font-weight: 400;
    text-decoration: none;
  }
  .title .external:hover {
    text-decoration: underline;
  }
  .row-meta {
    font-size: 12px;
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
  }
  .actions {
    position: absolute;
    top: 6px;
    right: 6px;
    display: flex;
    gap: 6px;
    align-items: flex-start;
  }
  .dl-btn {
    background: var(--theme-success-bg);
    color: var(--theme-success-text);
    border: 1px solid var(--theme-success-border);
    border-radius: 6px;
    padding: 0 8px;
    font-size: 14px;
    line-height: 22px;
    cursor: pointer;
  }
  .dl-btn:hover:not(:disabled) {
    background: var(--theme-success-border);
    color: var(--theme-text);
  }
  .dl-btn:disabled {
    opacity: 0.6;
    cursor: wait;
  }
  .ng-btn {
    background: none;
    color: var(--theme-text-muted);
    border: none;
    padding: 0;
    font-size: 14px;
    line-height: 22px;
    cursor: pointer;
    width: 28px;
    text-align: center;
  }
  .ng-btn:hover {
    color: var(--theme-danger-text);
  }
  .ng-menu {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    z-index: 20;
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border-strong);
    border-radius: 8px;
    padding: 4px;
    min-width: 200px;
    box-shadow: var(--theme-menu-shadow);
  }
  .ng-menu-item {
    display: block;
    width: 100%;
    text-align: left;
    background: none;
    border: none;
    color: var(--theme-text);
    font-size: 12px;
    padding: 6px 8px;
    border-radius: 4px;
    cursor: pointer;
  }
  .ng-menu-item:hover {
    background: var(--theme-border-strong);
  }
  .pagination {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-top: 16px;
  }
  .pagination button {
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
    border: none;
    border-radius: 6px;
    padding: 6px 14px;
    font-size: 13px;
    cursor: pointer;
  }
  .pagination button:hover {
    background: var(--theme-accent-hover);
  }
</style>
