<script lang="ts">
  import {
    BURN_IN_FPS_PRESETS,
    BURN_IN_MODES,
    BURN_IN_WIDTH_PRESETS,
    type BurnInExportController,
  } from './exportController.svelte';

  type Props = {
    burnIn: BurnInExportController;
    videoId: string;
    snapshotId: number | null;
    durationSec?: number;
  };

  let { burnIn, videoId, snapshotId, durationSec = 0 }: Props = $props();
</script>

<div class="burnin-section">
  <button
    type="button"
    class="burnin-toggle"
    disabled={snapshotId == null}
    aria-expanded={burnIn.open}
    onclick={() => (burnIn.open = !burnIn.open)}
  >
    🎬 コメントを焼き込んでエクスポート
  </button>
  {#if burnIn.open}
    <div class="burnin-form">
      <label class="burnin-opt">
        <span>フォント倍率</span>
        <input
          type="range"
          min="0.5"
          max="1.5"
          step="0.1"
          bind:value={burnIn.fontScale}
          disabled={burnIn.running}
        />
        <span class="burnin-val">{burnIn.fontScale.toFixed(1)}×</span>
      </label>
      <label class="burnin-opt">
        <span>不透明度</span>
        <input
          type="range"
          min="0.1"
          max="1"
          step="0.05"
          bind:value={burnIn.opacity}
          disabled={burnIn.running}
        />
        <span class="burnin-val">{Math.round(burnIn.opacity * 100)}%</span>
      </label>
      <label class="burnin-opt">
        <span>解像度</span>
        <select bind:value={burnIn.width} disabled={burnIn.running}>
          {#each BURN_IN_WIDTH_PRESETS as p (p.label)}
            <option value={p.value}>{p.label}</option>
          {/each}
        </select>
        <span class="burnin-val">16:9</span>
      </label>
      <label class="burnin-opt">
        <span>FPS</span>
        <select bind:value={burnIn.fps} disabled={burnIn.running}>
          {#each BURN_IN_FPS_PRESETS as f (f)}
            <option value={f}>{f}</option>
          {/each}
        </select>
        <span class="burnin-val">fps</span>
      </label>
      <label class="burnin-opt">
        <span>描画モード</span>
        <select bind:value={burnIn.mode} disabled={burnIn.running}>
          {#each BURN_IN_MODES as m (m.value)}
            <option value={m.value}>{m.label}</option>
          {/each}
        </select>
      </label>
      <div class="burnin-opt">
        <span>切り抜き</span>
        <input
          class="burnin-time"
          type="text"
          inputmode="decimal"
          placeholder="開始 --:--.--"
          aria-label="切り抜きの開始位置"
          bind:value={burnIn.clipStart}
          disabled={burnIn.running}
        />
        <span class="burnin-sep">〜</span>
        <input
          class="burnin-time"
          type="text"
          inputmode="decimal"
          placeholder="終了 --:--.--"
          aria-label="切り抜きの終了位置"
          bind:value={burnIn.clipEnd}
          disabled={burnIn.running}
        />
      </div>
      <div class="burnin-checks">
        <label>
          <input type="checkbox" bind:checked={burnIn.includeOwner} disabled={burnIn.running} />
          投稿者コメントを含める
        </label>
        <label>
          <input type="checkbox" bind:checked={burnIn.applyNg} disabled={burnIn.running} />
          NG ルールを適用
        </label>
        <label title="コメントアートを投稿したと推定されるユーザーのコメントを別の層で配置する">
          <input type="checkbox" bind:checked={burnIn.keepCA} disabled={burnIn.running} />
          コメントアートの崩れを抑える
        </label>
      </div>
      <details class="burnin-debug">
        <summary>デバッグ表示</summary>
        <div class="burnin-checks">
          <label>
            <input type="checkbox" bind:checked={burnIn.showCollision} disabled={burnIn.running} />
            当たり判定を描く
          </label>
          <label>
            <input
              type="checkbox"
              bind:checked={burnIn.showCommentCount}
              disabled={burnIn.running}
            />
            描画中のコメント数を描く
          </label>
        </div>
      </details>
      <label class="burnin-opt">
        <span>出力先</span>
        <button
          type="button"
          class="burnin-dir-btn"
          onclick={() => burnIn.pickOutputDir()}
          disabled={burnIn.running}
        >
          {burnIn.outputDir ?? '既定の exports/ フォルダ'}
        </button>
      </label>
      <div class="burnin-actions">
        <button
          type="button"
          class="burnin-go"
          disabled={burnIn.running || snapshotId == null}
          onclick={() => burnIn.start(videoId, snapshotId, durationSec)}
        >
          {burnIn.running
            ? `${burnIn.phase === 'encode' ? '仕上げ中' : '焼き込み中'}… ${Math.round(burnIn.percent * 100)}%`
            : 'エクスポート開始'}
        </button>
        {#if burnIn.running}
          <button type="button" class="burnin-cancel" onclick={() => burnIn.cancel()}>
            キャンセル
          </button>
        {/if}
      </div>
      {#if burnIn.running}
        <div class="burnin-bar">
          <div class="burnin-bar-fill" style:width={`${Math.round(burnIn.percent * 100)}%`}></div>
        </div>
      {/if}
      <p class="burnin-hint muted">
        niconicomments で本物どおりに描画したコメントを ffmpeg
        で合成します。映像を再エンコードするため時間がかかります。
      </p>
    </div>
  {/if}
  {#if burnIn.message}
    <div class="snap-msg">{burnIn.message}</div>
  {/if}
  {#if burnIn.resultPath}
    <div class="burnin-result">
      <code class="burnin-path">{burnIn.resultPath}</code>
      <button type="button" class="snap-btn-small" onclick={() => burnIn.revealResult()}>
        フォルダを開く
      </button>
    </div>
  {/if}
</div>

<style>
  .muted {
    color: var(--theme-text-muted);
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
  .burnin-section {
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--theme-border, rgba(128, 128, 128, 0.25));
  }
  .burnin-toggle {
    background: transparent;
    color: var(--theme-accent);
    border: 1px solid var(--theme-accent);
    padding: 6px 14px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 12px;
    font-weight: 600;
  }
  .burnin-toggle:hover:not(:disabled) {
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
  }
  .burnin-toggle:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .burnin-form {
    margin-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-width: 420px;
  }
  .burnin-opt {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }
  .burnin-opt > span:first-child {
    width: 72px;
    flex-shrink: 0;
  }
  .burnin-opt input[type='range'] {
    flex: 1;
  }
  .burnin-val {
    width: 44px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .burnin-opt select {
    flex: 1;
    min-width: 0;
  }
  .burnin-time {
    flex: 1;
    min-width: 0;
    background: var(--theme-surface-3);
    color: var(--theme-text);
    border: 1px solid var(--theme-border);
    border-radius: 4px;
    padding: 3px 6px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .burnin-sep {
    color: var(--theme-text-muted);
  }
  .burnin-checks {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    font-size: 12px;
    padding-left: 80px;
  }
  .burnin-checks label {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
  }
  .burnin-debug {
    font-size: 12px;
  }
  .burnin-debug summary {
    cursor: pointer;
    color: var(--theme-text-muted);
    padding-left: 80px;
  }
  .burnin-debug .burnin-checks {
    margin-top: 4px;
  }
  .burnin-dir-btn {
    flex: 1;
    background: none;
    border: 1px solid var(--theme-border);
    color: var(--theme-fg);
    padding: 3px 8px;
    border-radius: 4px;
    cursor: pointer;
    font-size: 11px;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .burnin-dir-btn:hover {
    background: rgba(128, 128, 128, 0.1);
  }
  .burnin-dir-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .burnin-go {
    align-self: flex-start;
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
    border: none;
    padding: 6px 16px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 12px;
    font-weight: 600;
  }
  .burnin-go:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }
  .burnin-bar {
    height: 6px;
    border-radius: 3px;
    background: rgba(128, 128, 128, 0.3);
    overflow: hidden;
  }
  .burnin-bar-fill {
    height: 100%;
    background: var(--theme-accent);
    transition: width 0.2s linear;
  }
  .burnin-hint {
    font-size: 11px;
    margin: 2px 0 0;
  }
  .burnin-result {
    margin-top: 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .burnin-path {
    font-size: 11px;
    word-break: break-all;
    background: rgba(128, 128, 128, 0.15);
    padding: 2px 6px;
    border-radius: 4px;
  }
</style>
