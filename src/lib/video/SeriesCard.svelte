<script lang="ts">
  import type { SeriesInfo } from '$lib/player/types';
  import { seriesVideoHref } from '$lib/player/watchPage';
  import { thumbFallback } from '$lib/thumbnail';

  let { series }: { series: SeriesInfo } = $props();
</script>

<a class="series-card" href={`/series/${series.id}`}>
  <div class="series-thumb-wrap">
    {#if series.thumbnailUrl}
      <img class="series-thumb" src={series.thumbnailUrl} alt="" loading="lazy" use:thumbFallback />
    {:else}
      <div class="series-thumb placeholder">
        <svg viewBox="0 0 24 24" width="28" height="28">
          <path
            d="M4 6H2v14c0 1.1.9 2 2 2h14v-2H4V6zm16-4H8c-1.1 0-2 .9-2 2v12c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zm0 14H8V4h12v12zm-8-2l6-4-6-4v8z"
            fill="currentColor"
          />
        </svg>
      </div>
    {/if}
  </div>
  <div class="series-info">
    <div class="series-label">シリーズ</div>
    <div class="series-title">{series.title}</div>
    {#if series.description}
      <div class="series-desc">{series.description}</div>
    {/if}
    {#if series.itemsCount != null}
      <div class="series-count">{series.itemsCount} 本の動画</div>
    {/if}
  </div>
  <span class="series-arrow" aria-hidden="true">›</span>
</a>
{#if series.prevVideo || series.nextVideo}
  <nav class="series-nav" aria-label="シリーズの前後の動画">
    {#if series.prevVideo}
      <a
        class="series-nav-link"
        href={seriesVideoHref(series.prevVideo.id, series.id, series.title)}
        title={series.prevVideo.title}
      >
        <span class="series-nav-dir">‹ 前の動画</span>
        <span class="series-nav-title">{series.prevVideo.title}</span>
      </a>
    {:else}
      <span class="series-nav-link empty" aria-hidden="true"></span>
    {/if}
    {#if series.nextVideo}
      <a
        class="series-nav-link next"
        href={seriesVideoHref(series.nextVideo.id, series.id, series.title)}
        title={series.nextVideo.title}
      >
        <span class="series-nav-dir">次の動画 ›</span>
        <span class="series-nav-title">{series.nextVideo.title}</span>
      </a>
    {/if}
  </nav>
{/if}

<style>
  .series-card {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 10px;
    padding: 10px 12px;
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-accent-border);
    border-radius: 8px;
    text-decoration: none;
    color: inherit;
    transition:
      background 0.15s,
      border-color 0.15s;
  }
  :global(.page.classic) .series-card {
    border-radius: 3px;
    background: linear-gradient(180deg, #fffdfa 0%, #f5ede2 100%);
  }
  .series-card:hover {
    background: var(--theme-accent-bg);
    border-color: var(--theme-accent-border);
  }
  .series-thumb-wrap {
    flex-shrink: 0;
    line-height: 0;
  }
  .series-thumb {
    width: 64px;
    height: 36px;
    object-fit: cover;
    border-radius: 4px;
    background: var(--theme-bg);
  }
  .series-thumb.placeholder {
    width: 64px;
    height: 36px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--theme-accent-bg);
    border: 1px dashed var(--theme-accent-border);
    border-radius: 4px;
    color: var(--theme-accent-soft);
  }
  .series-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .series-label {
    font-size: 10px;
    color: var(--theme-accent-soft);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    font-weight: 600;
  }
  .series-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--theme-text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .series-desc {
    font-size: 11px;
    color: var(--theme-text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .series-count {
    font-size: 11px;
    color: var(--theme-text-muted);
  }
  .series-arrow {
    flex-shrink: 0;
    font-size: 20px;
    color: var(--theme-text-faint);
    margin-left: 4px;
  }
  .series-card:hover .series-arrow {
    color: var(--theme-accent-soft);
  }
  .series-nav {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 6px;
  }
  .series-nav-link {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    padding: 6px 10px;
    border: 1px solid var(--theme-border-strong);
    border-radius: 6px;
    text-decoration: none;
    color: inherit;
    background: var(--theme-surface-2);
  }
  .series-nav-link.next {
    text-align: right;
  }
  .series-nav-link.empty {
    visibility: hidden;
  }
  .series-nav-link:hover {
    border-color: var(--theme-accent-border);
    background: var(--theme-accent-bg);
  }
  .series-nav-dir {
    font-size: 11px;
    color: var(--theme-accent-soft);
    font-weight: 600;
  }
  .series-nav-title {
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
