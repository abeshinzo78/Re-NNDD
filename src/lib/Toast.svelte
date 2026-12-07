<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as pluginBus from '$lib/plugins/eventBus';
  import { dismissToast, listToasts, showToast } from '$lib/toastStore.svelte';

  const OWNER = '__host_toast__';

  let toasts = $derived(listToasts());

  onMount(() => {
    pluginBus.on(OWNER, 'notify:toast', (payload: unknown) => {
      if (!payload || typeof payload !== 'object') return;
      const p = payload as { pluginId?: unknown; message?: unknown; kind?: unknown };
      if (typeof p.message !== 'string') return;
      const kind = typeof p.kind === 'string' ? p.kind : 'info';
      const pluginId = typeof p.pluginId === 'string' ? p.pluginId : null;
      const normalized: 'info' | 'ok' | 'warn' | 'error' =
        kind === 'ok' || kind === 'warn' || kind === 'error' ? kind : 'info';
      showToast(p.message, normalized, { pluginId });
    });
  });

  onDestroy(() => {
    pluginBus.offAllByOwner(OWNER);
  });
</script>

{#if toasts.length > 0}
  <div class="toast-stack" role="status" aria-live="polite" aria-atomic="false">
    {#each toasts as t (t.id)}
      <div class="toast {t.kind}">
        {#if t.pluginId}
          <span class="src">プラグイン: <code>{t.pluginId}</code></span>
        {/if}
        <span class="msg">{t.message}</span>
        <button
          type="button"
          class="close"
          onclick={() => dismissToast(t.id)}
          aria-label="閉じる"
          title="閉じる">×</button
        >
      </div>
    {/each}
  </div>
{/if}

<style>
  .toast-stack {
    position: fixed;
    bottom: 24px;
    right: 24px;
    z-index: 9000;
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-width: 360px;
  }
  .toast {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border);
    color: var(--theme-text);
    box-shadow: var(--theme-menu-shadow);
    font-size: 13px;
    line-height: 1.5;
    animation: slide-in 180ms ease-out;
  }
  @keyframes slide-in {
    from {
      transform: translateY(8px);
      opacity: 0;
    }
    to {
      transform: translateY(0);
      opacity: 1;
    }
  }
  .toast.ok {
    background: var(--theme-success-bg-2);
    border-color: var(--theme-success-border);
    color: var(--theme-success-text);
  }
  .toast.warn {
    background: var(--theme-warning-bg);
    border-color: var(--theme-warning-border);
    color: var(--theme-warning-text);
  }
  .toast.error {
    background: var(--theme-danger-bg);
    border-color: var(--theme-danger-border);
    color: var(--theme-danger-text);
  }
  .src {
    font-size: 11px;
    color: var(--theme-text-muted);
    flex-shrink: 0;
    align-self: center;
  }
  .src code {
    background: var(--theme-bg);
    border: 1px solid var(--theme-border);
    border-radius: 3px;
    padding: 0 4px;
  }
  .msg {
    flex: 1;
    word-break: break-word;
  }
  .close {
    background: transparent;
    border: none;
    color: inherit;
    cursor: pointer;
    font-size: 16px;
    line-height: 1;
    padding: 0 4px;
    opacity: 0.6;
  }
  .close:hover {
    opacity: 1;
  }
</style>
