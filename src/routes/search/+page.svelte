<script lang="ts">
  import { onMount, onDestroy, tick, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { page } from '$app/state';
  import { fetchSearchSuggestions, searchVideosOnline } from '$lib/api';
  import type { SearchEngine, SearchResponse, SearchTarget } from '$lib/api';
  import { buildSearchQuery, rerankByPopularity } from '$lib/search/request';
  import { getBool } from '$lib/stores/settings.svelte';
  import { formatNumber } from '$lib/format';
  import SearchHitCard from '$lib/SearchHitCard.svelte';
  import {
    loadSearchState,
    saveSearchState,
    sortByPopularity,
    type SortKey,
  } from '$lib/stores/searchState';
  import {
    filterSearchHits,
    listNgRules,
    subscribeNgRules,
    type NgRule,
  } from '$lib/stores/ngRules';
  import { withVideoInfo } from '$lib/videoInfo';
  import { VideoInfoLoader } from '$lib/videoInfoLoader.svelte';

  let query = $state('');
  let targets = $state(new SvelteSet(['title']) as SvelteSet<SearchTarget>);
  let sortField = $state<SortKey>('popularity');
  let sortDir = $state<'desc' | 'asc'>('desc');
  let limit = $state(20);
  let engine = $state<SearchEngine>('snapshot');

  let pending = $state(false);
  let error = $state<string | null>(null);
  let response = $state<SearchResponse | null>(null);
  let lastQuery = $state<string | null>(null);

  let ngRules = $state<NgRule[]>([]);
  let ngUnsub: (() => void) | null = null;

  const infoLoader = new VideoInfoLoader();

  let hits = $derived(
    (response?.data ?? []).map((hit) =>
      hit.contentId ? withVideoInfo(hit, infoLoader.info.get(hit.contentId)) : hit,
    ),
  );
  let displayed = $derived(
    response ? { ...response, data: filterSearchHits(ngRules, hits) } : null,
  );

  $effect(() => {
    const ids = (response?.data ?? [])
      .filter((hit) => hit.contentId && hit.tags == null)
      .map((hit) => hit.contentId as string);
    if (ids.length > 0) {
      untrack(() => void infoLoader.load(ids));
    } else if (untrack(() => infoLoader.fetching)) {
      infoLoader.cancel();
    }
  });
  let blockedCount = $derived(
    response && displayed ? response.data.length - displayed.data.length : 0,
  );

  onMount(async () => {
    ngRules = listNgRules();
    ngUnsub = subscribeNgRules(() => (ngRules = listNgRules()));

    const params = page.url.searchParams;
    const urlQ = params.get('q');
    if (urlQ) {
      query = urlQ;
      const t = params.get('targets');
      if (t) {
        const parts = t.split(',').filter(Boolean) as SearchTarget[];
        if (parts.length) targets = new SvelteSet(parts);
      }
      const sort = params.get('sort') as SortKey | null;
      if (sort) sortField = sort;
      const eng = params.get('engine');
      if (eng === 'nvapi' || eng === 'snapshot') engine = eng;
      void runSearch();
      return;
    }

    const prev = loadSearchState();
    if (!prev) return;
    query = prev.query;
    targets = new SvelteSet(prev.targets);
    sortField = prev.sortField;
    sortDir = prev.sortDir;
    limit = prev.limit;
    engine = prev.engine ?? 'snapshot';
    response = prev.response;
    lastQuery = prev.lastQuery;
    await tick();
    if (prev.scrollY) {
      const main = document.querySelector('main.content') as HTMLElement | null;
      if (main) main.scrollTop = prev.scrollY;
      else window.scrollTo(0, prev.scrollY);
    }
  });

  onDestroy(() => {
    ngUnsub?.();
    infoLoader.dispose();
  });

  const SUGGEST_DELAY_MS = 250;
  let suggestEnabled = $derived(getBool('search.suggest_enabled'));
  let suggestions = $state<string[]>([]);
  let suggestTimer: ReturnType<typeof setTimeout> | null = null;
  let suggestSeq = 0;
  let lastSuggestQuery = '';
  onDestroy(() => {
    if (suggestTimer) clearTimeout(suggestTimer);
  });

  function onQueryInput(event: Event) {
    if (!suggestEnabled) return;
    if (suggestTimer) clearTimeout(suggestTimer);
    const q = (event.currentTarget as HTMLInputElement).value.trim();
    if (!q) {
      suggestSeq += 1;
      suggestions = [];
      lastSuggestQuery = '';
      return;
    }
    suggestTimer = setTimeout(() => {
      suggestTimer = null;
      if (q === lastSuggestQuery) return;
      lastSuggestQuery = q;
      const seq = ++suggestSeq;
      fetchSearchSuggestions(q)
        .then((candidates) => {
          if (seq === suggestSeq) suggestions = candidates;
        })
        .catch((e) => {
          console.warn('search suggestion failed', e);
          if (seq === suggestSeq) suggestions = [];
        });
    }, SUGGEST_DELAY_MS);
  }

  function persist() {
    const main = document.querySelector('main.content') as HTMLElement | null;
    saveSearchState({
      query,
      targets: Array.from(targets),
      sortField,
      sortDir,
      limit,
      engine,
      response,
      lastQuery,
      scrollY: main?.scrollTop ?? window.scrollY,
    });
  }

  function rememberOnNavigate() {
    persist();
  }

  function toggleTarget(t: SearchTarget) {
    const next = new SvelteSet(targets);
    if (next.has(t)) next.delete(t);
    else next.add(t);
    if (next.size === 0) next.add(t);
    targets = next;
  }

  async function runSearch(event?: Event) {
    event?.preventDefault();
    if (!query.trim()) return;
    pending = true;
    error = null;
    try {
      const options = { query, targets, sortField, sortDir, limit, engine };
      const popularityRerank = rerankByPopularity(options);
      const apiResp = await searchVideosOnline(buildSearchQuery(options), engine);
      if (popularityRerank) {
        apiResp.data = sortByPopularity(apiResp.data).slice(0, options.limit);
      }
      response = apiResp;
      lastQuery = options.query;
      persist();
    } catch (e) {
      error = String(e);
      response = null;
    } finally {
      pending = false;
    }
  }
</script>

<section>
  <h2>オンライン検索</h2>
  <p class="muted">
    {#if engine === 'nvapi'}
      niconico nvapi（公式 Web クライアントと同じ検索
      API）を叩く。ログイン中はセッションを使って検索する。
    {:else}
      niconico スナップショット検索 API v2 を直接叩く。データは 5:00 JST に日次更新。
    {/if}
  </p>

  <form class="search-form" onsubmit={runSearch}>
    <input
      class="q"
      type="search"
      placeholder="検索キーワード"
      bind:value={query}
      autocomplete="off"
      aria-label="検索キーワード"
      list={suggestEnabled ? 'nndd-search-suggestions' : undefined}
      oninput={onQueryInput}
    />
    {#if suggestEnabled}
      <datalist id="nndd-search-suggestions">
        {#each suggestions as candidate (candidate)}
          <option value={candidate}></option>
        {/each}
      </datalist>
    {/if}
    <div class="engine-row">
      <span class="engine-label">検索エンジン</span>
      <div class="engine-seg" role="group" aria-label="検索エンジン">
        <button
          type="button"
          class:active={engine === 'snapshot'}
          aria-pressed={engine === 'snapshot'}
          onclick={() => (engine = 'snapshot')}
        >
          スナップショット
        </button>
        <button
          type="button"
          class:active={engine === 'nvapi'}
          aria-pressed={engine === 'nvapi'}
          onclick={() => (engine = 'nvapi')}
        >
          nvapi
        </button>
      </div>
    </div>
    <div class="targets" role="group" aria-label="検索対象">
      {#each [['title', 'タイトル'], ['description', '説明文'], ['tags', 'タグ'], ['tagsExact', 'タグ完全一致']] as [t, label] (t)}
        <label class="chip" class:active={targets.has(t as SearchTarget)}>
          <input
            type="checkbox"
            checked={targets.has(t as SearchTarget)}
            onchange={() => toggleTarget(t as SearchTarget)}
          />
          {label}
        </label>
      {/each}
    </div>
    <div class="row">
      <label>
        並び替え
        <select bind:value={sortField}>
          <option value="popularity">人気が高い順</option>
          <option value="viewCounter">再生数</option>
          <option value="commentCounter">コメ数</option>
          <option value="mylistCounter">マイリスト数</option>
          <option value="startTime">投稿日時</option>
          <option value="lengthSeconds">再生時間</option>
        </select>
      </label>
      <label class:disabled={sortField === 'popularity'}>
        順序
        <select bind:value={sortDir} disabled={sortField === 'popularity'}>
          <option value="desc">降順</option>
          <option value="asc">昇順</option>
        </select>
      </label>
      <label>
        件数
        <select bind:value={limit}>
          <option value={10}>10</option>
          <option value={20}>20</option>
          <option value={50}>50</option>
          <option value={100}>100</option>
        </select>
      </label>
      <button type="submit" disabled={pending || !query.trim()}>
        {pending ? '検索中…' : '検索'}
      </button>
    </div>
  </form>

  {#if error}
    <div class="error" role="alert">エラー: {error}</div>
  {/if}

  {#if infoLoader.fetching}
    <div class="tag-progress">
      タグ・ジャンルを取得中… {infoLoader.done} / {infoLoader.total}
    </div>
  {/if}

  {#if displayed}
    <div class="meta">
      <span>「{lastQuery}」</span>
      <span class="dot">·</span>
      <span>合計 {formatNumber(displayed.meta.totalCount)} 件</span>
      <span class="dot">·</span>
      <span class="muted">表示: {displayed.data.length}</span>
      {#if blockedCount > 0}
        <span class="dot">·</span>
        <span class="ng-note">NG: {blockedCount} 件除外中</span>
      {/if}
    </div>

    {#if displayed.data.length === 0}
      <p class="muted">該当なし</p>
    {:else}
      <ul class="results">
        {#each displayed.data as hit, i (hit.contentId ?? i)}
          <SearchHitCard {hit} onClick={rememberOnNavigate} />
        {/each}
      </ul>
    {/if}
  {:else if !pending}
    <p class="muted">キーワードを入力して検索してください。</p>
  {/if}
</section>

<style>
  h2 {
    margin-top: 0;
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
  .muted {
    color: var(--theme-text-muted);
  }
  .search-form {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-bottom: 16px;
  }
  .q {
    background: var(--theme-input-bg);
    border: 1px solid var(--theme-border-strong);
    color: var(--theme-text);
    border-radius: 6px;
    padding: 10px 12px;
    font-size: 15px;
  }
  .q:focus {
    outline: none;
    border-color: var(--theme-border-focus);
  }
  .engine-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .engine-label {
    font-size: 12px;
    color: var(--theme-text-soft);
  }
  .engine-seg {
    display: inline-flex;
    border: 1px solid var(--theme-border-strong);
    border-radius: 6px;
    overflow: hidden;
  }
  .engine-seg button {
    background: var(--theme-surface-2);
    color: var(--theme-text-soft);
    border: none;
    padding: 5px 14px;
    font-size: 13px;
    cursor: pointer;
  }
  .engine-seg button + button {
    border-left: 1px solid var(--theme-border-strong);
  }
  .engine-seg button:hover {
    background: var(--theme-border-strong);
  }
  .engine-seg button.active {
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
  }
  .targets {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border: 1px solid var(--theme-border-strong);
    border-radius: 999px;
    background: var(--theme-surface-2);
    font-size: 13px;
    cursor: pointer;
    user-select: none;
  }
  .chip.active {
    background: var(--theme-border-strong);
    border-color: var(--theme-border-focus);
    color: var(--theme-text);
  }
  .chip input {
    display: none;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: end;
  }
  .row label {
    display: flex;
    flex-direction: column;
    font-size: 12px;
    color: var(--theme-text-soft);
    gap: 4px;
  }
  .row label.disabled {
    opacity: 0.5;
  }
  select {
    background: var(--theme-input-bg);
    border: 1px solid var(--theme-border-strong);
    color: var(--theme-text);
    border-radius: 6px;
    padding: 6px 8px;
    font-size: 13px;
  }
  select:disabled {
    background: var(--theme-border-strong);
    color: var(--theme-text-muted);
    cursor: not-allowed;
  }
  select option {
    background: var(--theme-surface-2);
    color: var(--theme-text);
  }
  button[type='submit'] {
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
    border: none;
    border-radius: 6px;
    padding: 8px 18px;
    font-size: 14px;
    cursor: pointer;
  }
  button[type='submit']:disabled {
    opacity: 0.5;
    cursor: not-allowed;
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
  .results {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
</style>
