<script lang="ts">
  import {
    deleteNgRule,
    listNgRules,
    subscribeNgRules,
    updateNgRule,
    type NgMatchMode,
    type NgRule,
    type NgTagKind,
  } from '$lib/stores/ngRules';
  import {
    isNumericId,
    LINE_SEPARATED,
    LIST_SEPARATED,
    RankingNgInput,
    WORD_SEPARATED,
  } from '$lib/ranking/ngInput.svelte';
  import { onMount, onDestroy } from 'svelte';

  let rules = $state<NgRule[]>([]);
  let unsub: (() => void) | null = null;
  onMount(() => {
    rules = listNgRules();
    unsub = subscribeNgRules(() => (rules = listNgRules()));
  });
  onDestroy(() => unsub?.());

  let rankingRules = $derived(rules.filter((r) => r.scopeRanking));
  let tagRules = $derived(rankingRules.filter((r) => r.targetType === 'tag'));
  let uploaderIdRules = $derived(rankingRules.filter((r) => r.targetType === 'uploader'));
  let uploaderNameRules = $derived(rankingRules.filter((r) => r.targetType === 'uploader_name'));
  let titleRules = $derived(rankingRules.filter((r) => r.targetType === 'video_title'));
  let videoIdRules = $derived(rankingRules.filter((r) => r.targetType === 'video_id'));

  const tag = new RankingNgInput({
    targetType: 'tag',
    mode: 'partial',
    separator: LIST_SEPARATED,
    accept: Boolean,
  });
  const uploaderId = new RankingNgInput({
    targetType: 'uploader',
    mode: 'exact',
    separator: WORD_SEPARATED,
    accept: isNumericId,
  });
  const uploaderName = new RankingNgInput({
    targetType: 'uploader_name',
    mode: 'exact',
    separator: LINE_SEPARATED,
    accept: Boolean,
  });
  const title = new RankingNgInput({
    targetType: 'video_title',
    mode: 'partial',
    separator: LINE_SEPARATED,
    accept: Boolean,
  });
  const videoId = new RankingNgInput({
    targetType: 'video_id',
    mode: 'exact',
    separator: WORD_SEPARATED,
    accept: Boolean,
  });

  function removeRule(id: string) {
    const r = rules.find((x) => x.id === id);
    if (!r) return;
    if (r.scopeSearch || r.scopeComment) {
      updateNgRule(id, { scopeRanking: false });
    } else {
      deleteNgRule(id);
    }
  }

  function describeMode(m: NgMatchMode): string {
    return m === 'exact' ? '完全' : m === 'partial' ? '部分' : '正規';
  }
  function describeTagKind(k: NgTagKind | undefined): string {
    return k === 'lock' ? 'ロック' : k === 'user' ? 'ユーザー' : '両方';
  }

  let { onChange }: { onChange?: (total: number) => void } = $props();
  $effect(() => {
    onChange?.(rankingRules.length);
  });
</script>

{#snippet modeRadios(input: RankingNgInput)}
  <div class="row">
    <label class="radio">
      <input
        type="radio"
        value="exact"
        checked={input.mode === 'exact'}
        onchange={() => (input.mode = 'exact')}
      /><span>完全一致</span>
    </label>
    <label class="radio">
      <input
        type="radio"
        value="partial"
        checked={input.mode === 'partial'}
        onchange={() => (input.mode = 'partial')}
      /><span>部分一致</span>
    </label>
  </div>
{/snippet}

{#snippet inputRows(
  input: RankingNgInput,
  text: { placeholder: string; bulkLabel: string; bulkRows: number; bulkPlaceholder: string },
)}
  <div class="row input-row">
    <input
      type="text"
      placeholder={text.placeholder}
      bind:value={input.input}
      onkeydown={(e) => e.key === 'Enter' && input.add()}
    />
    <button type="button" class="primary" onclick={() => input.add()}>追加</button>
  </div>
  <button
    type="button"
    class="toggle"
    onclick={() => (input.bulkOpen = !input.bulkOpen)}
    aria-expanded={input.bulkOpen}
  >
    <span class="caret">{input.bulkOpen ? '▼' : '▶'}</span>
    {text.bulkLabel}
  </button>
  {#if input.bulkOpen}
    <div class="bulk">
      <textarea rows={text.bulkRows} placeholder={text.bulkPlaceholder} bind:value={input.bulkText}
      ></textarea>
      <button type="button" class="primary" onclick={() => input.addBulk()}>一括追加</button>
    </div>
  {/if}
{/snippet}

{#snippet ruleList(list: NgRule[], pills: 'kind-mode' | 'mode' | 'none')}
  {#if list.length > 0}
    <ul class="rule-list">
      {#each list as r (r.id)}
        <li>
          {#if pills === 'kind-mode'}
            <span class="pill">{describeTagKind(r.tagKind)}</span>
            <span class="pill">{describeMode(r.matchMode)}</span>
          {:else if pills === 'mode'}
            <span class="pill">{describeMode(r.matchMode)}</span>
          {/if}
          <code>{r.pattern}</code>
          <button type="button" class="x" aria-label="削除" onclick={() => removeRule(r.id)}
            >×</button
          >
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

<div class="panel">
  <div class="card">
    <h3 class="card-title"><span class="prohibit">&#x1F6AB;</span>タグ</h3>
    <div class="row">
      <label class="radio">
        <input type="radio" bind:group={tag.tagKind} value="lock" /><span>ロックタグ</span>
      </label>
      <label class="radio">
        <input type="radio" bind:group={tag.tagKind} value="user" /><span>ユーザータグ</span>
      </label>
      <label class="radio">
        <input type="radio" bind:group={tag.tagKind} value="both" /><span>両方</span>
      </label>
    </div>
    {@render modeRadios(tag)}
    {@render inputRows(tag, {
      placeholder: 'タグ名を入力',
      bulkLabel: '複数タグを一括追加',
      bulkRows: 4,
      bulkPlaceholder: "1 行に 1 タグ、または ',' / '、' 区切り",
    })}
    {@render ruleList(tagRules, 'kind-mode')}
  </div>

  <div class="card">
    <h3 class="card-title"><span class="prohibit">&#x1F6AB;</span>投稿者</h3>

    <div class="sub-label">ID</div>
    {@render inputRows(uploaderId, {
      placeholder: '投稿者ID（数字）',
      bulkLabel: '複数IDを一括追加',
      bulkRows: 3,
      bulkPlaceholder: "1 行に 1 ID、または改行 / ',' / 空白区切り",
    })}
    {@render ruleList(uploaderIdRules, 'none')}

    <div class="sub-label">名前</div>
    {@render modeRadios(uploaderName)}
    {@render inputRows(uploaderName, {
      placeholder: '投稿者名',
      bulkLabel: '複数名を一括追加',
      bulkRows: 3,
      bulkPlaceholder: '1 行に 1 名前',
    })}
    {@render ruleList(uploaderNameRules, 'mode')}
  </div>

  <div class="card">
    <h3 class="card-title"><span class="prohibit">&#x1F6AB;</span>動画タイトル</h3>
    {@render modeRadios(title)}
    {@render inputRows(title, {
      placeholder: 'タイトルを入力',
      bulkLabel: '複数タイトルを一括追加',
      bulkRows: 3,
      bulkPlaceholder: '1 行に 1 タイトル',
    })}
    {@render ruleList(titleRules, 'mode')}
  </div>

  <div class="card">
    <h3 class="card-title"><span class="prohibit">&#x1F6AB;</span>動画ID</h3>
    {@render inputRows(videoId, {
      placeholder: 'sm12345678',
      bulkLabel: '複数IDを一括追加',
      bulkRows: 3,
      bulkPlaceholder: "1 行に 1 ID、または改行 / ',' / 空白区切り",
    })}
    {@render ruleList(videoIdRules, 'none')}
  </div>
</div>

<style>
  .panel {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 12px;
    margin: 12px 0;
  }
  .card {
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border);
    border-radius: 8px;
    padding: 12px;
  }
  .card-title {
    margin: 0 0 10px;
    font-size: 14px;
    font-weight: 700;
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--theme-text);
  }
  .prohibit {
    color: var(--theme-danger-text, #e0245e);
    font-size: 16px;
  }
  .sub-label {
    margin-top: 10px;
    margin-bottom: 6px;
    font-size: 12px;
    color: var(--theme-text-soft);
    font-weight: 600;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    margin-bottom: 6px;
  }
  .input-row {
    margin-top: 4px;
    margin-bottom: 6px;
  }
  .input-row input[type='text'] {
    flex: 1;
    min-width: 0;
  }
  input[type='text'] {
    background: var(--theme-input-bg);
    border: 1px solid var(--theme-border-strong);
    color: var(--theme-text);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 13px;
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    background: var(--theme-input-bg);
    border: 1px solid var(--theme-border-strong);
    color: var(--theme-text);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 13px;
    resize: vertical;
  }
  .radio {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--theme-text-soft);
    cursor: pointer;
  }
  .radio input {
    accent-color: var(--theme-accent);
  }
  button {
    background: var(--theme-border);
    border: 1px solid var(--theme-surface-hover);
    color: var(--theme-text);
    border-radius: 6px;
    padding: 6px 14px;
    font-size: 13px;
    cursor: pointer;
  }
  button:hover {
    background: var(--theme-border-strong);
  }
  button.primary {
    background: var(--theme-accent);
    border-color: var(--theme-accent);
    color: var(--theme-accent-fg);
  }
  button.primary:hover {
    background: var(--theme-accent-hover);
  }
  button.toggle {
    margin-top: 4px;
    background: var(--theme-accent-bg, rgba(99, 102, 241, 0.18));
    border: 1px solid var(--theme-accent-soft, rgba(99, 102, 241, 0.4));
    color: var(--theme-accent-soft, #a5b4fc);
    border-radius: 6px;
    padding: 4px 10px;
    font-size: 12px;
  }
  button.toggle:hover {
    background: var(--theme-accent-bg, rgba(99, 102, 241, 0.28));
  }
  .caret {
    font-size: 10px;
    margin-right: 2px;
  }
  .bulk {
    margin-top: 6px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .bulk button {
    align-self: flex-end;
  }
  .rule-list {
    list-style: none;
    margin: 8px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 220px;
    overflow-y: auto;
  }
  .rule-list li {
    display: flex;
    align-items: center;
    gap: 6px;
    background: var(--theme-surface);
    border: 1px solid var(--theme-border);
    border-radius: 4px;
    padding: 3px 6px;
    font-size: 12px;
  }
  .rule-list code {
    background: transparent;
    color: var(--theme-warning-text, #facc15);
    word-break: break-all;
    flex: 1;
  }
  .pill {
    background: var(--theme-accent-bg);
    color: var(--theme-accent-soft);
    padding: 1px 6px;
    border-radius: 999px;
    font-size: 10px;
  }
  .x {
    background: transparent;
    border: none;
    color: var(--theme-text-muted);
    padding: 0 4px;
    font-size: 14px;
    cursor: pointer;
  }
  .x:hover {
    color: var(--theme-danger-text);
    background: transparent;
  }
</style>
