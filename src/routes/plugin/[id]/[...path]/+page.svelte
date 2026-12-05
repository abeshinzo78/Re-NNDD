<script lang="ts">
  import { onDestroy } from 'svelte';
  import { page } from '$app/state';
  import { pluginPage } from '$lib/plugins/registry';

  let mountEl: HTMLDivElement | null = $state(null);
  let cleanup: (() => void) | null = null;
  let errorMessage = $state<string | null>(null);
  let mountGeneration = 0;

  $effect(() => {
    const id = page.params.id ?? '';
    const subpath = page.params.path ?? '';
    if (!mountEl) return;
    if (!id) return;
    mountGeneration += 1;
    const gen = mountGeneration;
    try {
      cleanup?.();
    } catch (e) {
      console.error('[plugin page] cleanup of previous renderer threw:', e);
    }
    cleanup = null;
    // eslint-disable-next-line svelte/no-dom-manipulating
    mountEl.replaceChildren();
    errorMessage = null;

    const renderer = pluginPage(id, subpath);
    if (!renderer) {
      errorMessage =
        `プラグイン "${id}" の "${subpath || '/'}" には ` +
        `ページが登録されていません。プラグイン側で ctx.pages.register("${subpath || '/'}", render) を呼んでください。`;
      return;
    }
    Promise.resolve()
      .then(() => renderer(mountEl!))
      .then((maybeCleanup) => {
        if (gen !== mountGeneration) {
          if (typeof maybeCleanup === 'function') {
            try {
              maybeCleanup();
            } catch (e) {
              console.error('[plugin page] stale renderer cleanup threw:', e);
            }
          }
          return;
        }
        if (typeof maybeCleanup === 'function') cleanup = maybeCleanup;
      })
      .catch((e) => {
        if (gen !== mountGeneration) return;
        console.error(`[plugin page] renderer for ${id}/${subpath} threw:`, e);
        errorMessage = `プラグインのレンダラがエラーを投げました: ${e}`;
      });
  });

  onDestroy(() => {
    mountGeneration += 1;
    try {
      cleanup?.();
    } catch (e) {
      console.error('[plugin page] cleanup on unmount threw:', e);
    }
    cleanup = null;
  });
</script>

<section class="plugin-page">
  {#if errorMessage}
    <div class="error">
      <h3>プラグインページ</h3>
      <p>{errorMessage}</p>
    </div>
  {/if}
  <div bind:this={mountEl} class="plugin-mount"></div>
</section>

<style>
  .plugin-page {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .error {
    background: var(--theme-warning-bg);
    border: 1px solid var(--theme-warning-border);
    color: var(--theme-warning-text);
    padding: 12px 16px;
    border-radius: 8px;
  }
  .error h3 {
    margin: 0 0 4px;
    font-size: 14px;
  }
  .error p {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
  }
  .plugin-mount {
    min-height: 80px;
  }
</style>
