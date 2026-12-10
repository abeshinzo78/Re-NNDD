<script lang="ts">
  import { convertFileSrc } from '@tauri-apps/api/core';
  import type { LibraryVideoRow } from '$lib/api';
  import { formatDuration, formatNumber } from '$lib/format';
  import { thumbFallback } from '$lib/thumbnail';
  import VideoActionMenu from '$lib/VideoActionMenu.svelte';
  import { relativeDate, shortResolution, uniqueTags } from './format';

  type Props = {
    item: LibraryVideoRow;
    /** この動画の投稿者で絞り込み中か */
    uploaderFiltered: boolean;
    deleting: boolean;
    onFilterUploader: (e: MouseEvent) => void;
    onDelete: (e: MouseEvent) => void;
  };

  let { item, uploaderFiltered, deleting, onFilterUploader, onDelete }: Props = $props();

  function thumbSrc(item: LibraryVideoRow): string | undefined {
    if (item.localThumbnailPath) return convertFileSrc(item.localThumbnailPath);
    return item.thumbnailUrl ?? undefined;
  }
</script>

<div class="card-wrap">
  <a class="card" href={`/library/${item.id}?from=library`}>
    <div class="thumb-wrap">
      {#if thumbSrc(item)}
        <img
          class="thumb"
          src={thumbSrc(item)}
          alt=""
          loading="lazy"
          use:thumbFallback={{ videoId: item.id }}
        />
      {:else}
        <div class="thumb-placeholder">?</div>
      {/if}
      {#if shortResolution(item.resolution)}
        <span class="resolution" title={item.resolution ?? ''}>
          {shortResolution(item.resolution)}
        </span>
      {/if}
      <span class="duration">{formatDuration(item.durationSec)}</span>
    </div>
    <div class="meta">
      <h3 class="title" title={item.title}>{item.title}</h3>
      <div class="row muted">
        {#if item.uploaderName}<span class="uploader">{item.uploaderName}</span>{/if}
        {#if item.viewCount != null}
          <span class="dot">·</span>
          <span>{formatNumber(item.viewCount)} 再生</span>
        {/if}
      </div>
      <div class="row muted small">
        <span>DL {relativeDate(item.downloadedAt)}</span>
        {#if item.resolution}
          <span class="dot">·</span>
          <span>{item.resolution}</span>
        {/if}
        {#if item.playCount > 0}
          <span class="dot">·</span>
          <span title="ライブラリでの再生回数">▶ {formatNumber(item.playCount)}</span>
        {/if}
      </div>
      {#if item.tags.length > 0}
        {@const tags = uniqueTags(item.tags)}
        <div class="tags">
          {#each tags.slice(0, 4) as tag (tag)}
            <span class="tag">{tag}</span>
          {/each}
          {#if tags.length > 4}
            <span class="tag muted">+{tags.length - 4}</span>
          {/if}
        </div>
      {/if}
    </div>
  </a>
  {#if item.uploaderId}
    <button
      type="button"
      class="uploader-btn"
      class:on={uploaderFiltered}
      title={uploaderFiltered
        ? '投稿者の絞り込みを外す'
        : `「${item.uploaderName ?? item.uploaderId}」の動画だけ表示`}
      onclick={onFilterUploader}>👤</button
    >
  {/if}
  <button
    type="button"
    class="del-btn"
    disabled={deleting}
    title="ライブラリから完全削除"
    onclick={onDelete}>{deleting ? '…' : '×'}</button
  >
  <div class="plugin-menu-wrap">
    <VideoActionMenu
      video={{
        contentId: item.id,
        videoId: item.id,
        title: item.title,
        thumbnailUrl: thumbSrc(item),
        lengthSeconds: item.durationSec ?? null,
        viewCounter: item.viewCount ?? null,
        source: 'library',
      }}
      compact={true}
    />
  </div>
</div>

<style>
  .muted {
    color: var(--theme-text-muted);
  }
  .small {
    font-size: 11px;
  }
  .card-wrap {
    position: relative;
  }
  .del-btn {
    position: absolute;
    top: 6px;
    right: 6px;
    z-index: 2;
    background: var(--theme-overlay-strong);
    color: var(--theme-on-overlay);
    border: 1px solid var(--theme-danger-border);
    width: 26px;
    height: 26px;
    border-radius: 50%;
    cursor: pointer;
    font-size: 14px;
    line-height: 1;
    padding: 0;
    opacity: 0;
    transition: opacity 0.1s;
  }
  .card-wrap:hover .del-btn {
    opacity: 1;
  }
  .del-btn:hover {
    background: var(--theme-danger-bg);
  }
  .del-btn:disabled {
    opacity: 0.5;
    cursor: wait;
  }
  .uploader-btn {
    position: absolute;
    top: 6px;
    left: 6px;
    z-index: 2;
    background: var(--theme-overlay-strong);
    color: var(--theme-on-overlay);
    border: 1px solid var(--theme-border-strong);
    width: 26px;
    height: 26px;
    border-radius: 50%;
    cursor: pointer;
    font-size: 12px;
    line-height: 1;
    padding: 0;
    opacity: 0;
    transition: opacity 0.1s;
  }
  .card-wrap:hover .uploader-btn,
  .uploader-btn.on {
    opacity: 1;
  }
  .uploader-btn.on {
    border-color: var(--theme-accent);
  }
  .plugin-menu-wrap {
    position: absolute;
    bottom: 6px;
    right: 6px;
    z-index: 2;
    opacity: 0;
    transition: opacity 0.1s;
  }
  .card-wrap:hover .plugin-menu-wrap {
    opacity: 1;
  }
  .card {
    display: block;
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border);
    border-radius: 8px;
    overflow: hidden;
    text-decoration: none;
    color: inherit;
    transition:
      background 0.1s,
      border-color 0.1s,
      transform 0.1s;
  }
  .card:hover {
    background: var(--theme-surface-4);
    border-color: var(--theme-border-focus);
    transform: translateY(-1px);
  }
  .thumb-wrap {
    position: relative;
    aspect-ratio: 16 / 9;
    background: var(--theme-bg);
  }
  .thumb {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .thumb-placeholder {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    color: var(--theme-text-faint);
    font-size: 32px;
  }
  .duration {
    position: absolute;
    right: 6px;
    bottom: 6px;
    background: var(--theme-overlay-strong);
    color: var(--theme-on-overlay);
    padding: 1px 6px;
    border-radius: 4px;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
  .resolution {
    position: absolute;
    left: 6px;
    bottom: 6px;
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
    padding: 1px 6px;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 500;
  }
  .meta {
    padding: 10px 12px;
  }
  .title {
    font-size: 14px;
    margin: 0 0 6px;
    line-height: 1.3;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    margin-top: 4px;
  }
  .dot {
    color: var(--theme-text-faint);
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 6px;
  }
  .tag {
    background: var(--theme-border);
    color: var(--theme-chip-text);
    padding: 1px 8px;
    border-radius: 999px;
    font-size: 11px;
  }
</style>
