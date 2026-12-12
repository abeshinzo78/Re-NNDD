<script lang="ts">
  import type { SmartPlaylistDraft } from './smartPlaylistDraft';

  type Props = {
    draft: SmartPlaylistDraft;
    /** 既存のスマートプレイリストの編集か (false なら新規作成) */
    editing: boolean;
    onSave: () => void;
    onClose: () => void;
  };

  let { draft = $bindable(), editing, onSave, onClose }: Props = $props();
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="modal-backdrop" onclick={onClose}>
  <div
    class="modal"
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <header class="modal-head">
      <h3>{editing ? '編集' : '新規作成'} — スマートプレイリスト</h3>
      <button type="button" class="modal-close" onclick={onClose}>×</button>
    </header>

    <div class="modal-body">
      <label class="field">
        <span>名前 <span class="req">*</span></span>
        <input type="text" bind:value={draft.name} maxlength="60" />
      </label>

      <label class="field">
        <span>メモ (任意)</span>
        <input type="text" bind:value={draft.description} maxlength="200" />
      </label>

      <fieldset class="filter-set">
        <legend>フィルタ条件</legend>

        <label class="field">
          <span>キーワード</span>
          <input type="text" bind:value={draft.q} placeholder="タイトル / タグ / コメント" />
        </label>

        <label class="field">
          <span>タグ AND (カンマ区切り、全タグを含む)</span>
          <input type="text" bind:value={draft.tagsAnd} placeholder="例: ボカロ, 名作" />
        </label>

        <label class="field">
          <span>タグ OR (カンマ区切り、いずれか)</span>
          <input type="text" bind:value={draft.tagsOr} placeholder="例: 替え歌, 弾いてみた" />
        </label>

        <label class="field">
          <span>投稿者 ID</span>
          <input type="text" bind:value={draft.uploaderId} placeholder="数字 ID" />
        </label>

        <label class="field">
          <span>投稿者の種別</span>
          <select bind:value={draft.uploaderType} disabled={!draft.uploaderId.trim()}>
            <option value="user">ユーザー (userId)</option>
            <option value="channel">チャンネル (channelId)</option>
          </select>
        </label>

        <div class="row-2">
          <label class="field">
            <span>長さ最小 (秒)</span>
            <input type="number" min="0" bind:value={draft.minDuration} />
          </label>
          <label class="field">
            <span>長さ最大 (秒)</span>
            <input type="number" min="0" bind:value={draft.maxDuration} />
          </label>
        </div>

        <div class="row-2">
          <label class="field">
            <span>並び順</span>
            <select bind:value={draft.sortBy}>
              <option value="posted_at">投稿日時</option>
              <option value="view_count">再生回数</option>
              <option value="comment_count">コメ数</option>
              <option value="mylist_count">マイリス数</option>
              <option value="duration_sec">長さ</option>
            </select>
          </label>
          <label class="field">
            <span>方向</span>
            <select bind:value={draft.sortOrder}>
              <option value="desc">降順</option>
              <option value="asc">昇順</option>
            </select>
          </label>
        </div>

        <label class="field">
          <span>上限件数 (空欄=制限なし)</span>
          <input type="number" min="1" bind:value={draft.limit} />
        </label>
      </fieldset>
    </div>

    <footer class="modal-foot">
      <button type="button" onclick={onClose}>キャンセル</button>
      <button type="button" class="primary" onclick={onSave}>保存</button>
    </footer>
  </div>
</div>

<style>
  .modal-foot .primary {
    background: var(--theme-accent);
    border-color: var(--theme-accent);
    color: var(--theme-accent-fg);
    font-weight: 600;
  }
  .modal-foot .primary:hover {
    background: var(--theme-accent-hover);
  }
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: var(--theme-overlay-medium);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
  }
  .modal {
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border-strong);
    border-radius: 8px;
    width: min(560px, 92vw);
    max-height: 90vh;
    display: flex;
    flex-direction: column;
    color: var(--theme-text);
  }
  .modal-head {
    padding: 12px 16px;
    border-bottom: 1px solid var(--theme-border);
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .modal-head h3 {
    margin: 0;
    font-size: 14px;
  }
  .modal-close {
    background: transparent;
    border: 0;
    color: var(--theme-text-muted);
    font-size: 22px;
    cursor: pointer;
    line-height: 1;
    padding: 0 4px;
  }
  .modal-close:hover {
    color: var(--theme-text);
  }
  .modal-body {
    padding: 16px;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .modal-foot {
    padding: 12px 16px;
    border-top: 1px solid var(--theme-border);
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .modal-foot button {
    background: var(--theme-border);
    border: 1px solid var(--theme-surface-hover);
    color: var(--theme-text);
    border-radius: 6px;
    padding: 6px 14px;
    font-size: 13px;
    cursor: pointer;
  }
  .modal-foot button:hover {
    background: var(--theme-border-strong);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
  }
  .field span {
    color: var(--theme-text-soft);
  }
  .req {
    color: var(--theme-danger-text);
  }
  .field input,
  .field select {
    background: var(--theme-input-bg);
    border: 1px solid var(--theme-border-strong);
    color: var(--theme-text);
    border-radius: 4px;
    padding: 6px 8px;
    font-size: 13px;
  }
  .row-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .filter-set {
    border: 1px solid var(--theme-border);
    border-radius: 6px;
    padding: 10px 12px;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .filter-set legend {
    padding: 0 6px;
    color: var(--theme-text-soft);
    font-size: 12px;
  }
</style>
