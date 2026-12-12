<script lang="ts">
  import type { ContentsTree, ContentsTreeVideo } from '$lib/api';
  import { formatDuration, formatNumber } from '$lib/format';
  import { thumbFallback } from '$lib/thumbnail';

  type Props = {
    tree: ContentsTree | null;
    loading: boolean;
    error: string | null;
  };

  let { tree, loading, error }: Props = $props();
</script>

{#snippet treeItem(v: ContentsTreeVideo)}
  <li class="tree-item">
    <a href="/video/{v.id}" class="tree-link" title={v.title}>
      {#if v.thumbnailUrl}
        <img
          class="tree-thumb"
          class:masked={v.requireSensitiveMasking}
          src={v.thumbnailUrl}
          alt=""
          loading="lazy"
          decoding="async"
          use:thumbFallback={{ videoId: v.id }}
        />
      {:else}
        <div class="tree-thumb placeholder"></div>
      {/if}
      <span class="tree-info">
        <span class="tree-title">{v.title}</span>
        <span class="muted small">
          {v.id}{#if v.duration != null}&nbsp;· {formatDuration(
              v.duration,
            )}{/if}{#if v.viewCount != null}&nbsp;· 再生 {formatNumber(v.viewCount)}{/if}
        </span>
      </span>
    </a>
  </li>
{/snippet}

{#if loading}
  <div class="muted small">コンテンツツリーを取得中…</div>
{:else if error}
  <div class="muted small">取得失敗: {error}</div>
{:else if tree && (tree.parents.length > 0 || tree.children.length > 0)}
  {#if tree.parents.length > 0}
    <div class="tree-label muted small">親作品 ({tree.parents.length})</div>
    <ul class="tree-list">
      {#each tree.parents as v (v.id)}
        {@render treeItem(v)}
      {/each}
    </ul>
  {/if}
  {#if tree.children.length > 0}
    <div class="tree-label muted small">
      子作品 (新しい順・最大 15 件: {tree.children.length})
    </div>
    <ul class="tree-list">
      {#each tree.children as v (v.id)}
        {@render treeItem(v)}
      {/each}
    </ul>
  {/if}
{:else}
  <div class="muted small">登録された親作品・子作品はありません。</div>
{/if}

<style>
  .muted {
    color: var(--theme-text-muted);
  }
  .small {
    font-size: 12px;
  }
  .tree-label {
    margin: 6px 0 4px;
  }
  .tree-list {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .tree-link {
    display: flex;
    gap: 8px;
    align-items: center;
    color: inherit;
    text-decoration: none;
    border-radius: 6px;
    padding: 2px;
  }
  .tree-link:hover {
    background: var(--theme-surface-2);
  }
  .tree-thumb {
    width: 96px;
    aspect-ratio: 16 / 9;
    flex-shrink: 0;
    object-fit: cover;
    border-radius: 4px;
    background: var(--theme-surface-2);
  }
  .tree-thumb.masked {
    filter: blur(8px);
  }
  .tree-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 2px;
  }
  .tree-title {
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
</style>
