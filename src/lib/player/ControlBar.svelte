<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import { formatDuration } from '$lib/format';
  import type { Level } from 'hls.js';
  import type { PluginPlayerAction } from '$lib/plugins/types';
  import type { Storyboard } from '$lib/api';
  import { cssUrl, storyboardFrameAt } from './storyboard';
  import { qualityLabel, rateLabel, uniqueLevelsByHeight } from './levels';

  type Props = {
    video: HTMLVideoElement | null;
    paused: boolean;
    currentTime: number;
    duration: number;
    volume: number;
    muted: boolean;
    playbackRate: number;
    commentsEnabled: boolean;
    commentOpacity: number;
    abLoop: { in: number | null; out: number | null; enabled: boolean };
    hlsLevels: Level[];
    currentLevel: number;
    loop: boolean;
    onTogglePlay: () => void;
    onSeek: (t: number) => void;
    onVolume: (v: number) => void;
    onToggleMute: () => void;
    onRate: (r: number) => void;
    onToggleComments: () => void;
    onCommentOpacity: (o: number) => void;
    onSetAbIn: () => void;
    onSetAbOut: () => void;
    onToggleAb: () => void;
    onClearAb: () => void;
    onScreenshot?: () => void;
    onFullscreen: () => void;
    onToggleLoop: () => void;
    onQuality: (levelIndex: number) => void;
    onTogglePip?: () => void;
    showPip?: boolean;
    pipActive?: boolean;
    pluginActions?: PluginPlayerAction[];
    storyboard?: Storyboard | null;
    fullscreen?: boolean;
  };

  let {
    video,
    paused,
    currentTime,
    duration,
    volume,
    muted,
    playbackRate,
    commentsEnabled,
    commentOpacity,
    abLoop,
    hlsLevels,
    currentLevel,
    loop,
    onTogglePlay,
    onSeek,
    onVolume,
    onToggleMute,
    onRate,
    onToggleComments,
    onCommentOpacity,
    onSetAbIn,
    onSetAbOut,
    onToggleAb,
    onClearAb,
    onScreenshot,
    onFullscreen,
    onToggleLoop,
    onQuality,
    onTogglePip,
    showPip = false,
    pipActive = false,
    pluginActions = [],
    storyboard = null,
    fullscreen = false,
  }: Props = $props();

  const PREVIEW_WIDTH = 160;
  let hoverTime = $state<number | null>(null);
  let hoverX = $state(0);
  let trackWidth = $state(0);

  function onSeekHover(event: PointerEvent) {
    if (!storyboard || !duration) return;
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    if (rect.width <= 0) return;
    const x = Math.min(Math.max(event.clientX - rect.left, 0), rect.width);
    hoverX = x;
    trackWidth = rect.width;
    hoverTime = (x / rect.width) * duration;
  }
  function onSeekLeave() {
    hoverTime = null;
  }

  let previewFrame = $derived(
    storyboard && hoverTime != null ? storyboardFrameAt(storyboard, hoverTime, duration) : null,
  );
  let previewScale = $derived(previewFrame ? PREVIEW_WIDTH / previewFrame.width : 1);
  let previewLeft = $derived(
    Math.min(Math.max(hoverX - PREVIEW_WIDTH / 2, 0), Math.max(trackWidth - PREVIEW_WIDTH, 0)),
  );

  $effect(() => {
    const first = storyboard?.images[0]?.url;
    if (!first) return;
    const img = new Image();
    img.decoding = 'async';
    img.src = first;
  });

  async function runPluginAction(action: PluginPlayerAction) {
    try {
      await action.handler();
    } catch (e) {
      console.error('[plugin player action] threw:', e);
    }
  }

  const speeds = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

  let rateOpen = $state(false);
  function toggleRate() {
    rateOpen = !rateOpen;
  }
  function pickRate(s: number) {
    onRate(s);
    rateOpen = false;
  }
  function onDocClickRate(e: MouseEvent) {
    if (!rateOpen) return;
    const t = e.target as HTMLElement;
    if (t.closest('.rate-picker')) return;
    rateOpen = false;
  }

  // 再生位置の表示。currentTime は timeupdate を 200ms 間引いた値なので、そのままだと
  // シークバーのつまみと時刻が 1 秒に数回しか動かずカクつく。再生中は直近の値から
  // 再生速度ぶん外挿して毎フレーム進める (最大 0.5 秒先まで。次の値で取り直す)。
  let liveTime = $state(0);
  let anchorTime = 0;
  let anchorAt = 0;
  $effect(() => {
    const t = currentTime;
    const isPaused = paused;
    anchorTime = t;
    anchorAt = performance.now();
    // liveTime は rAF で毎フレーム書き換わるので、依存に入れない (入れると基準が毎フレーム
    // 取り直されて外挿が効かなくなる)
    const shown = untrack(() => liveTime);
    if (isPaused || t < shown - 0.3 || t > shown + 0.3) liveTime = t;
  });
  $effect(() => {
    if (paused) return;
    let id = 0;
    const loop = (now: number) => {
      const rate = playbackRate > 0 ? playbackRate : 1;
      const ahead = Math.min(0.5, Math.max(0, (now - anchorAt) / 1000)) * rate;
      let t = anchorTime + ahead;
      if (duration > 0) t = Math.min(t, duration);
      if (!(t < liveTime && liveTime - t < 0.3)) liveTime = t;
      id = requestAnimationFrame(loop);
    };
    id = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(id);
  });

  // シークバーをドラッグしている間は、再生位置の更新でつまみが指の下から逃げないよう
  // 表示をドラッグ中の値に固定する。
  let scrubbing = $state(false);
  let scrubValue = $state(0);
  let shownTime = $derived(scrubbing ? scrubValue : liveTime);

  let lastSeekAt = 0;
  const SEEK_THROTTLE_MS = 120;
  function onSeekPointerDown(event: PointerEvent) {
    if (event.button !== 0) return;
    scrubbing = true;
    scrubValue = Number((event.currentTarget as HTMLInputElement).value);
  }
  function endScrub() {
    scrubbing = false;
  }
  function handleSeekBar(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const value = Number(input.value);
    if (scrubbing) scrubValue = value;
    const now = performance.now();
    if (now - lastSeekAt < SEEK_THROTTLE_MS) return;
    lastSeekAt = now;
    onSeek(value);
  }
  function handleSeekCommit(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const value = Number(input.value);
    lastSeekAt = performance.now();
    onSeek(value);
    liveTime = value;
    anchorTime = value;
    anchorAt = performance.now();
    scrubbing = false;
  }

  onMount(() => {
    document.addEventListener('mousedown', onDocClickRate);
    window.addEventListener('pointerup', endScrub);
    window.addEventListener('pointercancel', endScrub);
  });
  onDestroy(() => {
    document.removeEventListener('mousedown', onDocClickRate);
    window.removeEventListener('pointerup', endScrub);
    window.removeEventListener('pointercancel', endScrub);
  });

  function handleVolumeBar(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    onVolume(Number(input.value));
  }

  let uniqueLevels = $derived(uniqueLevelsByHeight(hlsLevels));

  let displayLevel = $derived.by(() => {
    if (currentLevel < 0 || hlsLevels.length === 0) return -1;
    const curHeight = hlsLevels[currentLevel]?.height;
    if (curHeight == null) return -1;
    const match = uniqueLevels.find((u) => u.level.height === curHeight);
    return match ? match.index : -1;
  });

  let timeMinCh = $derived(formatDuration(duration).length);
  let volumeLevel = $derived(muted || volume === 0 ? 0 : volume < 0.5 ? 1 : 2);
</script>

<div class="bar" data-player-controls>
  <div class="seek">
    <span class="time" style:min-width="{timeMinCh}ch">{formatDuration(shownTime)}</span>
    <div
      class="seek-track"
      role="presentation"
      onpointermove={onSeekHover}
      onpointerleave={onSeekLeave}
    >
      {#if previewFrame && hoverTime != null}
        <div class="seek-preview" style:left="{previewLeft}px" aria-hidden="true">
          <div
            class="seek-preview-image"
            style:width="{PREVIEW_WIDTH}px"
            style:height="{previewFrame.height * previewScale}px"
            style:background-image={cssUrl(previewFrame.url)}
            style:background-size="{previewFrame.sheetWidth * previewScale}px {previewFrame.sheetHeight *
              previewScale}px"
            style:background-position="-{previewFrame.x * previewScale}px -{previewFrame.y *
              previewScale}px"
          ></div>
          <span class="seek-preview-time">{formatDuration(hoverTime)}</span>
        </div>
      {/if}
      <input
        type="range"
        min="0"
        max={duration || 0.001}
        step="any"
        value={shownTime}
        onpointerdown={onSeekPointerDown}
        oninput={handleSeekBar}
        onchange={handleSeekCommit}
        aria-label="シーク"
        disabled={!video || !duration}
      />
      {#if abLoop.in != null}
        <span
          class="ab-marker in"
          style:left="{((abLoop.in / (duration || 1)) * 100).toFixed(2)}%"
          title="A 点"
        ></span>
      {/if}
      {#if abLoop.out != null}
        <span
          class="ab-marker out"
          style:left="{((abLoop.out / (duration || 1)) * 100).toFixed(2)}%"
          title="B 点"
        ></span>
      {/if}
    </div>
    <span class="time" style:min-width="{timeMinCh}ch">{formatDuration(duration)}</span>
  </div>

  <div class="controls">
    <div class="group">
      <button
        type="button"
        class="btn icon primary"
        onclick={onTogglePlay}
        aria-label={paused ? '再生' : '一時停止'}
        title={paused ? '再生 (Space)' : '一時停止 (Space)'}
      >
        <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
          {#if paused}
            <path d="M8 5v14l11-7z" fill="currentColor" />
          {:else}
            <path d="M7 5h3.5v14H7zM13.5 5H17v14h-3.5z" fill="currentColor" />
          {/if}
        </svg>
        <span class="classic-label">{paused ? '再生' : '一時停止'}</span>
      </button>
      <div class="volume">
        <button
          type="button"
          class="btn icon"
          onclick={onToggleMute}
          aria-label="ミュート"
          title="ミュート (M)"
        >
          <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M4 9v6h4l5 5V4L8 9H4z" fill="currentColor" />
            {#if volumeLevel === 0}
              <path
                d="M16.5 9.5l5 5m0-5l-5 5"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                fill="none"
              />
            {:else}
              <path
                d="M15.5 9a4 4 0 0 1 0 6"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                fill="none"
              />
              {#if volumeLevel === 2}
                <path
                  d="M18 6.5a7.5 7.5 0 0 1 0 11"
                  stroke="currentColor"
                  stroke-width="2"
                  stroke-linecap="round"
                  fill="none"
                />
              {/if}
            {/if}
          </svg>
          <span class="classic-label">音量</span>
        </button>
        <input
          class="slider"
          type="range"
          min="0"
          max="1"
          step="0.01"
          value={muted ? 0 : volume}
          oninput={handleVolumeBar}
          aria-label="音量"
          title="音量 (↑ / ↓)"
        />
      </div>

      <div class="rate-picker">
        <span class="rate-label">速度</span>
        <button
          type="button"
          class="rate-btn"
          aria-haspopup="listbox"
          aria-expanded={rateOpen}
          aria-label="再生速度"
          title="再生速度"
          onclick={toggleRate}>{rateLabel(playbackRate)} ▾</button
        >
        {#if rateOpen}
          <div class="rate-menu" role="listbox">
            {#each speeds as s (s)}
              <button
                type="button"
                role="option"
                aria-selected={s === playbackRate}
                class:current={s === playbackRate}
                onclick={() => pickRate(s)}>{rateLabel(s)}</button
              >
            {/each}
          </div>
        {/if}
      </div>

      {#if uniqueLevels.length > 1}
        <label class="select" title="画質">
          <span class="select-label">画質</span>
          <select
            value={displayLevel}
            aria-label="画質"
            onchange={(e) => onQuality(Number((e.currentTarget as HTMLSelectElement).value))}
          >
            {#each uniqueLevels as { index, level } (index)}
              <option value={index}>{qualityLabel(level)}</option>
            {/each}
          </select>
        </label>
      {/if}
    </div>

    <div class="group right">
      <div class="ab" role="group" aria-label="A-B リピート">
        <button type="button" class="btn small" onclick={onSetAbIn} title="A 点 (I)">A</button>
        <button type="button" class="btn small" onclick={onSetAbOut} title="B 点 (O)">B</button>
        <button
          type="button"
          class="btn small"
          class:active={abLoop.enabled}
          onclick={onToggleAb}
          title="区間リピート ON/OFF (L)"
          aria-label="区間リピート ON/OFF"
          aria-pressed={abLoop.enabled}
          disabled={abLoop.in == null || abLoop.out == null}
        >
          <svg class="ico small" viewBox="0 0 24 24" aria-hidden="true">
            <path
              d="M17 2l3 3-3 3M20 5H8a4 4 0 0 0-4 4v1M7 22l-3-3 3-3M4 19h12a4 4 0 0 0 4-4v-1"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              fill="none"
            />
          </svg>
        </button>
        <button
          type="button"
          class="btn small"
          onclick={onClearAb}
          title="A-B をクリア"
          aria-label="A-B をクリア">×</button
        >
        <span class="ab-classic-label">区間リピート</span>
      </div>

      <div class="comments-controls">
        <button
          type="button"
          class="btn comments-btn"
          class:active={commentsEnabled}
          onclick={onToggleComments}
          title="コメント表示 (C)"
          aria-label="コメント表示"
          aria-pressed={commentsEnabled}
        >
          <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
            <path
              d="M4 5h16v11H9l-5 4V5z"
              stroke="currentColor"
              stroke-width="2"
              stroke-linejoin="round"
              fill={commentsEnabled ? 'currentColor' : 'none'}
              fill-opacity="0.25"
            />
            {#if !commentsEnabled}
              <path d="M4 4l16 16" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
            {/if}
          </svg>
          <span class="text-label">コメ {commentsEnabled ? 'ON' : 'OFF'}</span>
        </button>
        <input
          class="slider"
          type="range"
          min="0.1"
          max="1"
          step="0.05"
          value={commentOpacity}
          oninput={(e) => onCommentOpacity(Number((e.currentTarget as HTMLInputElement).value))}
          aria-label="コメントの不透明度"
          title="コメントの不透明度"
        />
      </div>

      <button
        type="button"
        class="btn icon loop-btn"
        class:active={loop}
        onclick={onToggleLoop}
        title="リピート再生"
        aria-label="リピート再生"
        aria-pressed={loop}
      >
        <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
          <path
            d="M4 12a7 7 0 0 1 12-4.9L19 10M20 12a7 7 0 0 1-12 4.9L5 14M19 4v6h-6M5 20v-6h6"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            fill="none"
          />
        </svg>
        <span class="text-label">ループ</span>
      </button>
      {#if showPip}
        <button
          type="button"
          class="btn icon pip-btn"
          class:active={pipActive}
          onclick={() => onTogglePip?.()}
          title="ミニプレイヤー (P)"
          aria-label="ミニプレイヤー"
          aria-pressed={pipActive}
        >
          <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M3 5h18v14H3V5zm2 2v10h14V7H5zm7 4h6v4h-6v-4z" fill="currentColor" />
          </svg>
          <span class="classic-label">ミニプレイヤー</span>
        </button>
      {/if}
      <button
        type="button"
        class="btn icon"
        onclick={() => onScreenshot?.()}
        title="スクリーンショット"
        aria-label="スクリーンショット"
      >
        <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
          <path
            d="M9 3L7.17 5H4c-1.1 0-2 .9-2 2v11c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V7c0-1.1-.9-2-2-2h-3.17L15 3H9zm3 14.5c-2.76 0-5-2.24-5-5s2.24-5 5-5 5 2.24 5 5-2.24 5-5 5z"
            fill="currentColor"
          />
        </svg>
        <span class="classic-label">静止画</span>
      </button>
      <button
        type="button"
        class="btn icon"
        onclick={onFullscreen}
        title={fullscreen ? '全画面を終了 (F)' : '全画面 (F)'}
        aria-label={fullscreen ? '全画面を終了' : '全画面'}
      >
        <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
          {#if fullscreen}
            <path
              d="M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              fill="none"
            />
          {:else}
            <path
              d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              fill="none"
            />
          {/if}
        </svg>
        <span class="classic-label">全画面</span>
      </button>
      {#each pluginActions as action, i (i)}
        <button
          type="button"
          class="btn plugin-action-btn"
          title={action.label}
          aria-label={action.label}
          onclick={() => runPluginAction(action)}
        >
          {#if action.icon}<span class="btn-icon" aria-hidden="true">{action.icon}</span>{/if}
          <span class="text-label">{action.label}</span>
        </button>
      {/each}
    </div>
  </div>
</div>

<style>
  .bar {
    --ctl-h: 30px;
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 6px;
    background: linear-gradient(
      0deg,
      rgba(0, 0, 0, 0.85) 0%,
      rgba(0, 0, 0, 0.55) 60%,
      rgba(0, 0, 0, 0) 100%
    );
    padding: 28px 12px 10px;
    position: relative;
    z-index: 10;
    flex-shrink: 0;
  }
  .classic-label,
  .ab-classic-label,
  .rate-label,
  .select-label {
    display: none;
  }
  .seek {
    display: grid;
    grid-template-columns: max-content 1fr max-content;
    align-items: center;
    gap: 10px;
    color: var(--theme-text);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .time {
    text-align: center;
  }
  .seek-track {
    position: relative;
    display: flex;
    align-items: center;
    height: 18px;
  }
  .seek-track input[type='range'] {
    width: 100%;
    margin: 0;
    accent-color: var(--theme-accent);
  }
  .seek-preview {
    position: absolute;
    bottom: calc(100% + 8px);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    pointer-events: none;
    z-index: 5;
  }
  .seek-preview-image {
    background-color: #000;
    background-repeat: no-repeat;
    border: 1px solid rgba(255, 255, 255, 0.6);
    border-radius: 4px;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.5);
  }
  .seek-preview-time {
    padding: 0 6px;
    border-radius: 4px;
    background: rgba(0, 0, 0, 0.75);
    color: #fff;
    font-size: 12px;
  }
  .ab-marker {
    position: absolute;
    top: 50%;
    width: 4px;
    height: 14px;
    transform: translate(-50%, -50%);
    border-radius: 2px;
    pointer-events: none;
  }
  .ab-marker.in {
    background: var(--theme-success-strong);
  }
  .ab-marker.out {
    background: var(--theme-warning-text);
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 12px;
    color: var(--theme-text);
    font-size: 13px;
  }
  .group {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    row-gap: 6px;
    min-width: 0;
  }
  .group.right {
    margin-left: auto;
    justify-content: flex-end;
  }
  .btn {
    height: var(--ctl-h);
    box-sizing: border-box;
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.12);
    color: var(--theme-text);
    padding: 0 10px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 13px;
    line-height: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    flex-shrink: 0;
    white-space: nowrap;
  }
  .btn.icon {
    width: var(--ctl-h);
    padding: 0;
  }
  .btn.icon .text-label {
    display: none;
  }
  .btn.small {
    height: 26px;
    min-width: 26px;
    padding: 0 7px;
    font-size: 12px;
    border-radius: 5px;
  }
  .btn:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.16);
  }
  .btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
  .btn.primary,
  .btn.active {
    background: var(--theme-accent);
    border-color: var(--theme-accent);
    color: var(--theme-accent-fg, #fff);
  }
  .ico {
    width: 18px;
    height: 18px;
    display: block;
    flex-shrink: 0;
  }
  .ico.small {
    width: 14px;
    height: 14px;
  }
  .btn-icon {
    font-size: 14px;
    line-height: 1;
  }
  .slider {
    width: 72px;
    margin: 0;
    accent-color: var(--theme-accent);
  }
  .volume,
  .comments-controls {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }
  .comments-btn {
    min-width: 96px;
    justify-content: flex-start;
  }
  .select {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--theme-text-soft);
    flex-shrink: 0;
  }
  .select select {
    height: var(--ctl-h);
    box-sizing: border-box;
    min-width: 74px;
    background: var(--theme-surface-3);
    color: var(--theme-text);
    border: 1px solid var(--theme-border-strong);
    border-radius: 6px;
    padding: 0 6px;
    font-size: 12px;
  }
  .select select option {
    background: var(--theme-surface-2);
    color: var(--theme-text);
  }
  .rate-picker {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--theme-text-soft);
    flex-shrink: 0;
  }
  .rate-label,
  .select-label {
    font-size: 12px;
  }
  .rate-btn {
    height: var(--ctl-h);
    box-sizing: border-box;
    background: var(--theme-surface-3);
    color: var(--theme-text);
    border: 1px solid var(--theme-border-strong);
    border-radius: 6px;
    padding: 0 8px;
    font-size: 12px;
    cursor: pointer;
    min-width: 60px;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .rate-btn:hover {
    background: var(--theme-border-strong);
  }
  .rate-menu {
    position: absolute;
    bottom: calc(100% + 4px);
    right: 0;
    background: var(--theme-surface-3);
    border: 1px solid var(--theme-border-strong);
    border-radius: 6px;
    padding: 4px;
    display: flex;
    flex-direction: column;
    box-shadow: 0 -4px 12px rgba(0, 0, 0, 0.6);
    z-index: 30;
    min-width: 70px;
  }
  .rate-menu button {
    background: transparent;
    border: none;
    color: var(--theme-text);
    padding: 4px 10px;
    border-radius: 3px;
    font-size: 12px;
    cursor: pointer;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .rate-menu button:hover {
    background: var(--theme-border-strong);
  }
  .rate-menu button.current {
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
  }
  .ab {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 1px;
    border-radius: 7px;
    background: rgba(255, 255, 255, 0.05);
    flex-shrink: 0;
  }

  /* ショートなど狭いプレイヤーでは、まとまりごとはみ出さないよう控えめにする
     (区間リピートは I / O / L キーで操作できる) */
  @container (max-width: 520px) {
    .ab {
      display: none;
    }
    .slider {
      width: 56px;
    }
    .comments-btn {
      min-width: 0;
      width: var(--ctl-h);
      padding: 0;
      justify-content: center;
    }
    .comments-btn .text-label {
      display: none;
    }
  }

  :global(html[data-theme='niconico-classic']) .bar {
    gap: 10px;
    background: linear-gradient(
      180deg,
      rgba(255, 255, 255, 0.96) 0%,
      rgba(234, 225, 211, 0.98) 100%
    );
    padding: 10px 12px 12px;
    border-top: 1px solid #c4b39c;
    color: #251d17;
  }
  :global(html[data-theme='niconico-classic']) .seek {
    color: #4a4038;
    gap: 10px;
  }
  :global(html[data-theme='niconico-classic']) .seek-track input[type='range'],
  :global(html[data-theme='niconico-classic']) .slider {
    accent-color: #3f73b3;
  }
  :global(html[data-theme='niconico-classic']) .controls {
    gap: 6px 10px;
    color: #4a4038;
    font-size: 12px;
  }
  :global(html[data-theme='niconico-classic']) .group {
    flex-wrap: wrap;
    row-gap: 6px;
  }
  :global(html[data-theme='niconico-classic']) .btn {
    background: linear-gradient(180deg, #fffdf8 0%, #ebe2d4 100%);
    border: 1px solid #c4b39c;
    color: #251d17;
    border-radius: 3px;
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.85) inset;
    padding: 0 10px;
  }
  :global(html[data-theme='niconico-classic']) .btn.icon {
    width: auto;
    padding: 0 10px;
  }
  :global(html[data-theme='niconico-classic']) .btn.small {
    height: var(--ctl-h);
    min-width: 30px;
    border-radius: 3px;
  }
  :global(html[data-theme='niconico-classic']) .btn:hover:not(:disabled) {
    background: linear-gradient(180deg, #fff8ef 0%, #e6d6c2 100%);
  }
  :global(html[data-theme='niconico-classic']) .btn.primary,
  :global(html[data-theme='niconico-classic']) .btn.active {
    background: linear-gradient(180deg, #edf4ff 0%, #dbe7fb 100%);
    border-color: #b3c6e2;
    color: #2a4d78;
  }
  :global(html[data-theme='niconico-classic']) .ico {
    width: 15px;
    height: 15px;
  }
  :global(html[data-theme='niconico-classic']) .classic-label,
  :global(html[data-theme='niconico-classic']) .rate-label,
  :global(html[data-theme='niconico-classic']) .select-label,
  :global(html[data-theme='niconico-classic']) .btn.icon .text-label {
    display: inline;
    font-size: 12px;
    line-height: 1;
  }
  :global(html[data-theme='niconico-classic']) .ab-classic-label {
    display: inline;
    margin-left: 6px;
    font-size: 12px;
    color: #4a4038;
    letter-spacing: 0.04em;
  }
  :global(html[data-theme='niconico-classic']) .ab {
    gap: 4px;
    padding: 0 8px 0 0;
    border-radius: 0;
    background: none;
    border-right: 1px solid #d8ccba;
  }
  :global(html[data-theme='niconico-classic']) .volume,
  :global(html[data-theme='niconico-classic']) .rate-picker,
  :global(html[data-theme='niconico-classic']) .select,
  :global(html[data-theme='niconico-classic']) .comments-controls {
    padding-right: 8px;
    border-right: 1px solid #d8ccba;
  }
  :global(html[data-theme='niconico-classic']) .select select,
  :global(html[data-theme='niconico-classic']) .rate-btn {
    background: linear-gradient(180deg, #fffdf8 0%, #ebe2d4 100%);
    color: #251d17;
    border-color: #c4b39c;
    border-radius: 3px;
  }
  :global(html[data-theme='niconico-classic']) .rate-btn:hover {
    background: linear-gradient(180deg, #fff8ef 0%, #e6d6c2 100%);
  }
  :global(html[data-theme='niconico-classic']) .rate-menu {
    background: #fffdf8;
    border-color: #c4b39c;
    box-shadow: 0 -4px 12px rgba(75, 55, 34, 0.2);
  }
  :global(html[data-theme='niconico-classic']) .rate-menu button.current {
    background: linear-gradient(180deg, #edf4ff 0%, #dbe7fb 100%);
    color: #2a4d78;
  }
</style>
