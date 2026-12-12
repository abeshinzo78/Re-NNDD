<script lang="ts">
  import type { WatchOwner } from '$lib/player/types';
  import { ownerPageHref } from '$lib/player/watchPage';

  let { owner }: { owner: WatchOwner } = $props();
</script>

<div class="owner-card">
  {#if owner.iconUrl}
    <a href={owner.id ? ownerPageHref(owner) : undefined} class="owner-icon-link">
      <img class="owner-icon" src={owner.iconUrl} alt="" loading="lazy" />
    </a>
  {:else}
    <div class="owner-icon placeholder">
      {owner.kind === 'channel' ? 'CH' : 'U'}
    </div>
  {/if}
  <div class="owner-info">
    <div class="owner-name-row">
      {#if owner.id}
        <a href={ownerPageHref(owner)} class="owner-link">
          <span class="owner-name">{owner.nickname ?? '不明'}</span>
        </a>
      {:else}
        <span class="owner-name">{owner.nickname ?? '不明'}</span>
      {/if}
      <span class="owner-kind-badge">{owner.kind === 'channel' ? 'チャンネル' : 'ユーザー'}</span>
    </div>
    {#if owner.id}
      <a href={ownerPageHref(owner)} class="owner-videos-link"> 投稿動画一覧を見る </a>
    {/if}
  </div>
</div>

<style>
  .owner-card {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 10px;
    padding: 10px 12px;
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border);
    border-radius: 8px;
  }
  :global(.page.classic) .owner-card {
    border-radius: 3px;
    background: linear-gradient(180deg, #fffdf9 0%, #f7f1e8 100%);
  }
  .owner-icon {
    width: 40px;
    height: 40px;
    border-radius: 999px;
    object-fit: cover;
    background: var(--theme-surface-3);
    flex-shrink: 0;
  }
  .owner-icon.placeholder {
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--theme-text-faint);
    font-weight: 600;
    font-size: 14px;
    border: 1px solid var(--theme-border-strong);
  }
  .owner-icon-link {
    flex-shrink: 0;
    line-height: 0;
  }
  .owner-info {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }
  .owner-name-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .owner-name {
    font-weight: 600;
    font-size: 14px;
    color: var(--theme-text);
  }
  .owner-link {
    color: var(--theme-text);
    text-decoration: none;
  }
  .owner-link:hover {
    text-decoration: underline;
  }
  .owner-kind-badge {
    background: var(--theme-accent-bg);
    color: var(--theme-accent-soft);
    padding: 1px 8px;
    border-radius: 999px;
    font-size: 10px;
    flex-shrink: 0;
  }
  :global(.page.classic) .owner-kind-badge {
    border-radius: 3px;
    border: 1px solid var(--theme-accent-border);
  }
  .owner-videos-link {
    color: var(--theme-accent-soft);
    text-decoration: none;
    font-size: 12px;
  }
  .owner-videos-link:hover {
    text-decoration: underline;
  }
</style>
