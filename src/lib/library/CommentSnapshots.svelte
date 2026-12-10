<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { CommentSnapshotRow } from '$lib/api';
  import { formatDate } from '$lib/format';

  type Props = {
    snapshots: CommentSnapshotRow[];
    activeId: number | null;
    loading: boolean;
    message: string | null;
    editingId: number | null;
    editingText: string;
    onSwitch: (snapshotId: number) => void;
    onStartEdit: (snapshot: CommentSnapshotRow) => void;
    onSaveNote: (snapshotId: number) => void;
    onCancelEdit: () => void;
    onDelete: (snapshotId: number) => void;
    onRefetch: () => void;
    children?: Snippet;
  };

  let {
    snapshots,
    activeId,
    loading,
    message,
    editingId,
    editingText = $bindable(),
    onSwitch,
    onStartEdit,
    onSaveNote,
    onCancelEdit,
    onDelete,
    onRefetch,
    children,
  }: Props = $props();
</script>

<div class="snapshot-section">
  <h3>コメントスナップショット</h3>
  {#if message}
    <div class="snap-msg">{message}</div>
  {/if}
  {#if snapshots.length === 0}
    <div class="muted">スナップショットがありません</div>
  {:else}
    <table class="snap-table">
      <thead>
        <tr>
          <th>取得日時</th>
          <th>コメント数</th>
          <th>ノート</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#each snapshots as snap (snap.id)}
          <tr class:active={activeId === snap.id}>
            <td>
              {formatDate(new Date(snap.takenAt * 1000).toISOString())}
              {#if snap.isInitial}<span class="snap-badge">初期</span>{/if}
            </td>
            <td>{snap.commentCount}</td>
            <td class="note-cell">
              {#if editingId === snap.id}
                <input
                  type="text"
                  class="note-input"
                  bind:value={editingText}
                  placeholder="ノート…"
                  onkeydown={(e) => {
                    if (e.key === 'Enter') onSaveNote(snap.id);
                    if (e.key === 'Escape') onCancelEdit();
                  }}
                />
                <button type="button" class="snap-btn-small" onclick={() => onSaveNote(snap.id)}
                  >保存</button
                >
                <button type="button" class="snap-btn-small" onclick={onCancelEdit}>取消</button>
              {:else}
                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <span class="note-text" ondblclick={() => onStartEdit(snap)}>{snap.note ?? ''}</span
                >
              {/if}
            </td>
            <td class="actions-cell">
              {#if activeId !== snap.id}
                <button
                  type="button"
                  class="snap-btn"
                  disabled={loading}
                  onclick={() => onSwitch(snap.id)}>切替</button
                >
              {:else}
                <span class="snap-active">使用中</span>
              {/if}
              <button
                type="button"
                class="snap-btn-edit"
                title="ノート編集"
                onclick={() => onStartEdit(snap)}
                disabled={editingId !== null}>✎</button
              >
              {#if !snap.isInitial}
                <button
                  type="button"
                  class="snap-btn-del"
                  title="削除"
                  onclick={() => onDelete(snap.id)}>✕</button
                >
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <div class="snap-actions">
    <button type="button" class="snap-refetch-btn" disabled={loading} onclick={onRefetch}>
      {loading ? '再取得中…' : 'niconico からコメント再取得'}
    </button>
  </div>

  {@render children?.()}
</div>

<style>
  .muted {
    color: var(--theme-text-muted);
  }
  .snapshot-section {
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border);
    border-radius: 6px;
    padding: 12px 14px;
    min-width: 0;
  }
  :global(.page.classic) .snapshot-section {
    border-radius: 3px;
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.75) inset;
  }
  .snapshot-section h3 {
    margin: 0 0 10px 0;
    font-size: 14px;
  }
  .snap-msg {
    background: var(--theme-accent-bg);
    color: var(--theme-accent-soft);
    border: 1px solid var(--theme-accent-border);
    padding: 6px 10px;
    border-radius: 6px;
    font-size: 12px;
    margin-bottom: 8px;
  }
  .snap-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }
  .snap-table th {
    text-align: left;
    color: var(--theme-text-muted);
    font-weight: 500;
    padding: 4px 8px;
    border-bottom: 1px solid var(--theme-border);
    font-size: 11px;
  }
  .snap-table td {
    padding: 6px 8px;
    border-bottom: 1px solid var(--theme-border);
    vertical-align: middle;
  }
  .snap-table tr:hover {
    background: var(--theme-surface-hover);
  }
  .snap-table tr.active {
    background: var(--theme-accent-bg);
  }
  .snap-badge {
    background: var(--theme-success-bg);
    color: var(--theme-success-text);
    border: 1px solid var(--theme-success-border);
    padding: 1px 6px;
    border-radius: 999px;
    font-size: 10px;
    margin-left: 6px;
  }
  .note-cell {
    max-width: 200px;
  }
  .note-text {
    color: var(--theme-text-soft);
    cursor: default;
    display: inline-block;
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    line-height: 1.4;
  }
  .note-text:hover {
    color: var(--theme-text);
    text-decoration: underline;
    text-decoration-style: dotted;
  }
  .note-input {
    width: 120px;
    padding: 2px 6px;
    border: 1px solid var(--theme-accent-border);
    border-radius: 4px;
    font-size: 12px;
    background: var(--theme-input-bg);
    color: var(--theme-text);
  }
  .actions-cell {
    white-space: nowrap;
    text-align: right;
  }
  .snap-btn {
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
    border: none;
    padding: 3px 10px;
    border-radius: 4px;
    cursor: pointer;
    font-size: 11px;
  }
  .snap-btn:hover:not(:disabled) {
    background: var(--theme-accent-hover);
  }
  .snap-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .snap-active {
    color: var(--theme-accent-soft);
    font-size: 11px;
    font-weight: 600;
  }
  .snap-btn-edit {
    background: transparent;
    border: 1px solid var(--theme-border-strong);
    color: var(--theme-text-soft);
    padding: 3px 6px;
    border-radius: 4px;
    cursor: pointer;
    font-size: 11px;
    margin-left: 4px;
  }
  .snap-btn-edit:hover:not(:disabled) {
    background: var(--theme-surface-hover);
  }
  .snap-btn-edit:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  .snap-btn-del {
    background: transparent;
    border: 1px solid var(--theme-danger-border);
    color: var(--theme-danger-text);
    padding: 3px 6px;
    border-radius: 4px;
    cursor: pointer;
    font-size: 11px;
    margin-left: 4px;
  }
  .snap-btn-del:hover {
    background: var(--theme-danger-bg);
  }
  .snap-btn-small {
    background: var(--theme-surface-3);
    border: 1px solid var(--theme-border);
    color: var(--theme-text-soft);
    padding: 2px 6px;
    border-radius: 3px;
    cursor: pointer;
    font-size: 10px;
    margin-left: 3px;
  }
  .snap-btn-small:hover {
    background: var(--theme-surface-hover);
  }
  .snap-actions {
    margin-top: 10px;
  }
  .snap-refetch-btn {
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
    border: none;
    padding: 6px 16px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 12px;
    font-weight: 600;
  }
  .snap-refetch-btn:hover:not(:disabled) {
    background: var(--theme-accent-hover);
  }
  .snap-refetch-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
