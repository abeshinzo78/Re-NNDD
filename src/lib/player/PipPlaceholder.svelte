<script lang="ts">
  import type { Snippet } from 'svelte';
  import { thumbFallback } from '$lib/thumbnail';

  type Props = {
    thumbnailUrl: string | null | undefined;
    videoId: string;
    text: string;
    /** 説明文の下に並べる操作 (ボタンやリンク) */
    children: Snippet;
  };

  let { thumbnailUrl, videoId, text, children }: Props = $props();
</script>

<div class="pip-placeholder">
  <div class="pip-thumb">
    {#if thumbnailUrl}
      <img src={thumbnailUrl} alt="" use:thumbFallback={{ videoId }} />
    {/if}
    <div class="pip-overlay">
      <div class="pip-icon" aria-hidden="true">
        <svg viewBox="0 0 24 24" width="44" height="44">
          <path d="M3 5h18v14H3V5zm2 2v10h14V7H5zm7 4h6v4h-6v-4z" fill="currentColor" />
        </svg>
      </div>
      <div class="pip-text">{text}</div>
      {@render children()}
    </div>
  </div>
</div>

<style>
  .pip-placeholder {
    background: var(--theme-bg);
    border-radius: 8px;
    overflow: hidden;
    aspect-ratio: 16 / 9;
    width: 100%;
    position: relative;
  }
  .pip-thumb {
    position: relative;
    width: 100%;
    height: 100%;
  }
  .pip-thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    filter: brightness(0.45) blur(4px);
  }
  .pip-overlay {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--theme-on-overlay);
  }
  .pip-icon {
    color: var(--theme-on-overlay);
    opacity: 0.85;
  }
  .pip-text {
    font-size: 14px;
    font-weight: 600;
    text-shadow: 0 1px 4px rgba(0, 0, 0, 0.6);
  }
</style>
