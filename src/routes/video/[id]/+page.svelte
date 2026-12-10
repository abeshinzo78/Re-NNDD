<script lang="ts">
  import { onDestroy } from 'svelte';
  import { beforeNavigate, goto } from '$app/navigation';
  import { page } from '$app/state';
  import Player from '$lib/player/Player.svelte';
  import CommentList from '$lib/player/CommentList.svelte';
  import QueueBanner from '$lib/QueueBanner.svelte';
  import OwnerCard from '$lib/video/OwnerCard.svelte';
  import SeriesCard from '$lib/video/SeriesCard.svelte';
  import ContentsTreeList from '$lib/video/ContentsTreeList.svelte';
  import PipPlaceholder from '$lib/player/PipPlaceholder.svelte';
  import {
    fetchContentsTree,
    fetchStoryboard,
    fetchVideoComments,
    issueHlsUrl,
    preparePlayback,
    recordWatchView,
    type ContentsTree,
    type SearchHit,
    type Storyboard,
  } from '$lib/api';
  import { quickDownload } from '$lib/quickDownload';
  import { createFlash } from '$lib/flash.svelte';
  import { formatDate, formatDuration, formatNumber, videoUrl } from '$lib/format';
  import type { PlaybackPayload, PlayerComment } from '$lib/player/types';
  import { fetchRelatedVideos } from '$lib/relatedVideos';
  import SearchHitCard from '$lib/SearchHitCard.svelte';
  import MylistAddButton from '$lib/MylistAddButton.svelte';
  import { thumbFallback } from '$lib/thumbnail';
  import { filterComments, listNgRules, subscribeNgRules, type NgRule } from '$lib/stores/ngRules';
  import { addHistory } from '$lib/stores/history';
  import { getBool, getStr, loadSettings } from '$lib/stores/settings.svelte';
  import { sanitizeDescriptionHtml } from '$lib/sanitize';
  import { miniPlayer } from '$lib/player/miniPlayerStore.svelte';
  import { PositionSync, positionSyncInfoOf } from '$lib/player/positionSync';
  import { storyboardRefreshDelay } from '$lib/player/storyboard';
  import { createPanelResize } from '$lib/player/panelResize.svelte';
  import {
    isPipBusy,
    isPipPlayingHere,
    isPipPlayingOther,
    openPipOnLeave,
    pollWhileHandingOff,
    togglePipFor,
  } from '$lib/player/pipHandoff.svelte';
  import { readResumePosition, writeResumePosition } from '$lib/player/resumePosition';
  import {
    advanceQueueAfter,
    computeDefaultLoop,
    onlineBackLink,
    shouldForceAutoplay,
    tagSearchHref,
  } from '$lib/player/watchPage';
  import { setQueueIndexByVideoId, subscribeQueue } from '$lib/stores/playbackQueue';

  let payload = $state<PlaybackPayload | null>(null);
  let pending = $state(true);
  let error = $state<string | null>(null);
  let currentTime = $state(0);
  let comments = $state<PlayerComment[]>([]);
  let commentsLoading = $state(false);

  let related = $state<SearchHit[]>([]);
  let relatedLoading = $state(false);
  let relatedVisibleCount = $state(0);
  let relatedError = $state<string | null>(null);

  let storyboard = $state<Storyboard | null>(null);

  let contentsTreeEnabled = $derived(getBool('video.contents_tree_enabled'));
  let contentsTree = $state<ContentsTree | null>(null);
  let contentsTreeLoading = $state(false);
  let contentsTreeError = $state<string | null>(null);

  let ngRules = $state<NgRule[]>(listNgRules());
  const ngUnsub = subscribeNgRules(() => (ngRules = listNgRules()));
  onDestroy(() => ngUnsub());

  let visibleComments = $derived(filterComments(ngRules, comments));
  let ngFilteredCount = $derived(comments.length - visibleComments.length);

  type PlayerRef = {
    seek: (t: number) => void;
    getVideo: () => HTMLVideoElement | null;
    getCurrentTime: () => number;
    isPaused: () => boolean;
  };
  let playerRef = $state<PlayerRef | undefined>();

  let videoId = $derived(page.params.id ?? '');
  let theme = $derived(getStr('appearance.theme'));
  let isClassicTheme = $derived(theme === 'niconico-classic');
  let expandDescription = $derived(getBool('appearance.expand_description'));
  let loadingFor: string | null = null;
  let loop = $state(false);
  let loopUserSet = $state(false);

  const unsubQueueLoop = subscribeQueue(() => {
    if (loopUserSet) return;
    const id = payload?.video.id ?? videoId;
    if (!id) return;
    loop = computeDefaultLoop(page.url, id);
  });
  onDestroy(() => unsubQueueLoop());

  const panel = createPanelResize();

  let back = $derived(onlineBackLink(page.url));

  let viewRecordedFor: string | null = null;
  function maybeRecordView(p: PlaybackPayload) {
    if (viewRecordedFor === p.videoId) return;
    viewRecordedFor = p.videoId;
    if (!getBool('playback.record_niconico_view')) return;
    if (!p.actionTrackId) return;
    void recordWatchView(p.videoId, p.actionTrackId, p.isGuest).catch((e) => {
      console.warn('record watch view failed', e);
    });
  }

  const positionSync = new PositionSync();

  function onPlaybackStarted(p: PlaybackPayload) {
    positionSync.started();
    maybeRecordView(p);
  }

  beforeNavigate(() => {
    positionSync.saveAt(currentTime);
  });
  onDestroy(() => {
    positionSync.saveAt(currentTime);
    clearStoryboardRefresh();
  });

  let storyboardRefreshTimer: ReturnType<typeof setTimeout> | null = null;

  function clearStoryboardRefresh() {
    if (storyboardRefreshTimer) clearTimeout(storyboardRefreshTimer);
    storyboardRefreshTimer = null;
  }

  function loadStoryboard(id: string, p: PlaybackPayload) {
    fetchStoryboard(p.videoId, p.accessRightKey, p.actionTrackId)
      .then((sb) => {
        if (loadingFor !== id) return;
        storyboard = sb;
        clearStoryboardRefresh();
        const delay = storyboardRefreshDelay(sb?.expireTime, Date.now());
        if (delay != null) {
          storyboardRefreshTimer = setTimeout(() => {
            if (loadingFor === id) loadStoryboard(id, p);
          }, delay);
        }
      })
      .catch((e) => {
        console.warn('storyboard fetch failed', e);
      });
  }

  async function load(id: string) {
    if (!id) return;
    loadingFor = id;
    viewRecordedFor = null;
    positionSync.reset(null);
    clearStoryboardRefresh();
    pending = true;
    error = null;
    payload = null;
    comments = [];
    commentsLoading = false;
    related = [];
    relatedError = null;
    storyboard = null;
    contentsTree = null;
    contentsTreeError = null;
    contentsTreeLoading = false;
    try {
      const [, result] = await Promise.all([loadSettings(), preparePlayback(id)]);
      if (loadingFor !== id) return;
      loop = computeDefaultLoop(page.url, id);
      loopUserSet = false;
      payload = result;
      pending = false;

      addHistory({
        videoId: result.video.id,
        title: result.video.title,
        thumbnailUrl: result.video.thumbnailUrl,
        uploaderName: result.owner?.nickname,
        duration: result.video.duration,
        viewCount: result.video.viewCount,
      });

      if (result.nvComment) {
        commentsLoading = true;
        void fetchVideoComments(result.nvComment)
          .then((c) => {
            if (loadingFor !== id) return;
            comments = c;
          })
          .catch((e) => {
            console.warn('comment fetch failed', e);
          })
          .finally(() => {
            if (loadingFor === id) commentsLoading = false;
          });
      }

      positionSync.reset(result.videoId, positionSyncInfoOf(result));

      if (result.storyboardAvailable && getBool('player.storyboard_preview')) {
        setTimeout(() => {
          if (loadingFor === id) loadStoryboard(id, result);
        }, 1500);
      }

      if (getBool('video.contents_tree_enabled')) {
        contentsTreeLoading = true;
        setTimeout(() => {
          if (loadingFor !== id) return;
          fetchContentsTree(id)
            .then((tree) => {
              if (loadingFor === id) contentsTree = tree;
            })
            .catch((e) => {
              if (loadingFor === id) contentsTreeError = String(e);
            })
            .finally(() => {
              if (loadingFor === id) contentsTreeLoading = false;
            });
        }, 3000);
      }

      relatedLoading = true;
      setTimeout(() => {
        void fetchRelatedVideos(id, result.video.title, result.video.tags)
          .then((hits) => {
            if (loadingFor !== id) return;
            related = hits;
            relatedVisibleCount = 0;
            const reveal = () => {
              relatedVisibleCount += 3;
              if (relatedVisibleCount < hits.length) {
                if (window.requestIdleCallback) {
                  window.requestIdleCallback(reveal, { timeout: 200 });
                } else {
                  setTimeout(reveal, 200);
                }
              }
            };
            reveal();
          })
          .catch((e) => {
            if (loadingFor !== id) return;
            relatedError = String(e);
          })
          .finally(() => {
            if (loadingFor === id) {
              relatedLoading = false;
            }
          });
      }, 3000);
    } catch (e) {
      if (loadingFor !== id) return;
      error = String(e);
      pending = false;
    }
  }

  $effect(() => {
    void load(videoId);
  });

  $effect(() => {
    if (videoId) setQueueIndexByVideoId(videoId);
  });

  function handleSeek(t: number) {
    playerRef?.seek(t);
  }

  function handleEnded() {
    positionSync.finished();
    const next = advanceQueueAfter(payload?.videoId ?? videoId);
    if (next) void goto(next);
  }

  function getResumePosition(id: string, p?: PlaybackPayload): number {
    const pipPos = miniPlayer.consumeReturnPosition(id);
    if (pipPos > 0) return pipPos;
    if (!getBool('playback.resume_enabled')) return 0;
    const local = readResumePosition(id);
    if (local > 0) return local;
    if (p?.initialPlaybackSec && getBool('playback.sync_niconico_position')) {
      return p.initialPlaybackSec;
    }
    return 0;
  }

  function handleTimeUpdate(time: number) {
    currentTime = time;
    positionSync.timeUpdate(time);
    if (payload && time > 0) {
      writeResumePosition(payload.video.id, time);
    }
    if (
      payload &&
      miniPlayer.active &&
      !miniPlayer.audioOwned &&
      miniPlayer.source?.videoId === payload.videoId
    ) {
      miniPlayer.setHandoffTime(time);
    }
  }

  let dlPending = $state(false);
  const dlMsg = createFlash<{ kind: 'ok' | 'error'; text: string }>(4000);
  function openPipForCurrentVideo(): boolean {
    if (!payload) return false;
    if (isPipBusy(payload.videoId)) return false;
    const vid = playerRef?.getVideo();
    const t = playerRef?.getCurrentTime() ?? currentTime ?? 0;
    const wasPlaying = vid != null && playerRef?.isPaused() === false && !vid.ended;
    const snapVideoId = payload.videoId;
    const snapHlsUrl = payload.hlsUrl;
    const snapTitle = payload.video.title;
    const snapHref = page.url.pathname + (page.url.search ?? '');
    if (snapVideoId) {
      writeResumePosition(snapVideoId, t);
    }
    positionSync.saveAt(t);
    positionSync.handOff();
    miniPlayer.open({
      source: {
        kind: 'online',
        videoId: snapVideoId,
        hlsUrl: snapHlsUrl,
        refreshHlsUrl: () => issueHlsUrl(snapVideoId),
        niconicoPosition: positionSyncInfoOf(payload),
      },
      title: snapTitle,
      comments: visibleComments,
      rawComments: comments,
      resumePosition: t,
      expandHref: snapHref,
      loop,
      wasPlaying,
    });
    return true;
  }

  function togglePip() {
    togglePipFor(payload?.videoId ?? '', openPipForCurrentVideo);
  }

  let pipActiveForThis = $derived(isPipPlayingHere(payload?.videoId ?? ''));
  let pipActiveForOther = $derived(isPipPlayingOther(payload?.videoId ?? ''));
  let pipExpandHref = $derived(miniPlayer.expandHref || '/');
  let pipOtherTitle = $derived(miniPlayer.title || 'ミニプレイヤー');

  $effect(() => {
    if (pipActiveForThis && payload) {
      miniPlayer.updateComments(payload.videoId, visibleComments, comments);
    }
  });

  pollWhileHandingOff(
    () => payload?.videoId,
    () => {
      const v = playerRef?.getVideo();
      if (v) miniPlayer.setSourcePaused((playerRef?.isPaused() ?? v.paused) || v.ended);
    },
  );

  openPipOnLeave(openPipForCurrentVideo);

  async function onDownload(id: string) {
    dlPending = true;
    try {
      const r = await quickDownload(id);
      dlMsg.show({ kind: r.ok ? 'ok' : 'error', text: r.message });
    } finally {
      dlPending = false;
    }
  }
</script>

<svelte:window onmousemove={panel.move} onmouseup={panel.stop} />

<section class="page" class:classic={isClassicTheme}>
  <div class="head">
    <a class="back" href={back.href}>{back.label}</a>
    <h2>{payload?.video.title ?? videoId}</h2>
    {#if payload}
      <div class="head-actions">
        <button
          type="button"
          class="dl-btn"
          disabled={dlPending}
          onclick={() => onDownload(payload!.video.id)}
          title="この動画をライブラリに DL"
        >
          {dlPending ? '⏳ DL 起動中…' : '⬇ ライブラリに DL'}
        </button>
        <MylistAddButton
          video={{
            videoId: payload.video.id,
            title: payload.video.title,
            thumbnailUrl: payload.video.thumbnailUrl,
            lengthSeconds: payload.video.duration,
            viewCounter: payload.video.viewCount,
            uploaderName: payload.owner?.nickname,
          }}
        />
      </div>
    {/if}
  </div>
  {#if dlMsg.value}
    <div class="dl-msg {dlMsg.value.kind}">{dlMsg.value.text}</div>
  {/if}

  <QueueBanner videoId={payload?.video.id ?? videoId} />

  {#if pending}
    <div class="player-row">
      <div class="player-col">
        <div class="loading-skeleton">
          <img
            src={`https://nicovideo.cdn.nimg.jp/thumbnails/${videoId.replace(
              /^[a-z]+/,
              '',
            )}/${videoId.replace(/^[a-z]+/, '')}`}
            alt=""
            class="skeleton-thumb"
            use:thumbFallback={{ videoId }}
          />
          <div class="skeleton-overlay">
            <div class="skeleton-spinner"></div>
            <div class="skeleton-text">読み込み中…</div>
          </div>
        </div>
      </div>
    </div>
  {:else if error}
    <div class="error">エラー: {error}</div>
    <p class="muted">
      ログインが必要な動画の場合は <a href="/settings">設定</a> からログインしてください。 DL
      済みなら
      <a href={`/library/${videoId}`}>ローカル再生</a> に切り替えてください。
    </p>
  {:else if payload}
    {@const p = payload}
    {#if payload.sessionExpired}
      <div class="session-note" role="status">
        ログインの有効期限が切れているため、ゲストとして再生しています。
        <a href="/settings">設定</a> からログインし直してください。
      </div>
    {/if}
    <div class="player-frame">
      <div class="viewer-toolbar">
        <div class="viewer-toolbar-meta">
          <span class="toolbar-id">{payload.video.id}</span>
          <span class="toolbar-sep">|</span>
          <span>{formatDuration(payload.video.duration)}</span>
          {#if payload.video.registeredAt}
            <span class="toolbar-sep">|</span>
            <span>{formatDate(payload.video.registeredAt)}</span>
          {/if}
        </div>
        <div class="viewer-toolbar-actions">
          <button
            type="button"
            class="toolbar-btn"
            disabled={dlPending}
            onclick={() => onDownload(payload!.video.id)}
          >
            {dlPending ? 'DL 中…' : 'ライブラリに DL'}
          </button>
        </div>
      </div>
      <div class="player-row" class:dragging={panel.dragging}>
        <div class="player-col">
          {#if pipActiveForThis}
            <PipPlaceholder
              thumbnailUrl={p.video.thumbnailUrl}
              videoId={p.video.id}
              text="ミニプレイヤーで再生中"
            >
              <button type="button" class="pip-resume" onclick={() => miniPlayer.close()}>
                ここで再生に戻す
              </button>
            </PipPlaceholder>
          {:else if pipActiveForOther}
            <PipPlaceholder
              thumbnailUrl={p.video.thumbnailUrl}
              videoId={p.video.id}
              text="別の動画がミニプレイヤーで再生中"
            >
              <div class="pip-other-title">{pipOtherTitle}</div>
              <div class="pip-actions">
                <button
                  type="button"
                  class="pip-resume"
                  onclick={() => miniPlayer.close()}
                  title="PiP を閉じてこのページの動画を再生"
                >
                  PiP を閉じてここで再生
                </button>
                <a
                  class="pip-link"
                  href={pipExpandHref}
                  title="ミニプレイヤーで再生中の動画ページへ"
                >
                  PiP の動画を開く
                </a>
              </div>
            </PipPlaceholder>
          {:else}
            <Player
              bind:this={playerRef}
              hlsUrl={p.hlsUrl}
              comments={visibleComments}
              videoTitle={p.video.title}
              videoId={p.video.id}
              short={p.isShort}
              refreshHlsUrl={() => issueHlsUrl(p.videoId)}
              onTime={handleTimeUpdate}
              onEnded={handleEnded}
              onPlaybackStart={() => onPlaybackStarted(p)}
              onPause={(t) => positionSync.saveAt(t)}
              {storyboard}
              resumePosition={getResumePosition(p.videoId, p)}
              {loop}
              onLoopChange={(v) => {
                loop = v;
                loopUserSet = true;
              }}
              onTogglePip={togglePip}
              pipActive={false}
              forceAutoplay={shouldForceAutoplay(page.url, p.video.id)}
            />
          {/if}
          {#if ngFilteredCount > 0}
            <div class="ng-banner">NG: {ngFilteredCount} 件のコメを除外中</div>
          {/if}
        </div>
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <div
          class="divider"
          role="separator"
          aria-label="コメントパネル幅調整"
          onmousedown={panel.start}
        ></div>
        <div class="comment-panel" style:width="{panel.width}px" style:min-width="{panel.width}px">
          {#if isClassicTheme}
            <div class="side-header">
              <span
                >{commentsLoading
                  ? 'コメント読込中'
                  : `${formatNumber(visibleComments.length)} 件`}</span
              >
              <label class="side-toggle">
                <input type="checkbox" checked={loop} onchange={() => (loop = !loop)} />
                <span>連続再生</span>
              </label>
            </div>
          {/if}
          {#if commentsLoading}
            <div class="comment-loading">コメント取得中…</div>
          {/if}
          <CommentList comments={visibleComments} {currentTime} onSeek={handleSeek} />
        </div>
      </div>
    </div>

    <div class="below">
      <div class="meta">
        <div class="row">
          <span>{payload.video.id}</span>
          <span class="dot">·</span>
          <span>{formatDuration(payload.video.duration)}</span>
          {#if payload.video.registeredAt}
            <span class="dot">·</span><span>{formatDate(payload.video.registeredAt)}</span>
          {/if}
          {#if payload.pickedQuality.label}
            <span class="dot">·</span>
            <span class="quality">{payload.pickedQuality.label}</span>
          {/if}
          <span class="dot">·</span>
          <span>コメ {commentsLoading ? '…' : formatNumber(comments.length)}</span>
          <a
            class="external"
            href={videoUrl(payload.video.id)}
            target="_blank"
            rel="noreferrer noopener">ニコニコで開く ↗</a
          >
        </div>
        {#if payload.owner}
          <OwnerCard owner={payload.owner} />
        {/if}
        {#if payload.series}
          <SeriesCard series={payload.series} />
        {/if}
        {#if payload.video.tags && payload.video.tags.length > 0}
          <div class="tags" aria-label="タグ">
            {#each payload.video.tags as tag (tag.name)}
              <a
                class="tag"
                class:locked={tag.isLocked}
                href={tagSearchHref(tag.name)}
                title="このタグで検索"
              >
                {#if tag.isLocked}<span class="lock" aria-hidden="true">🔒</span>{/if}
                {tag.name}
              </a>
            {/each}
          </div>
        {/if}
        {#if payload.video.description}
          <details open={expandDescription}>
            <summary>説明文</summary>
            <!-- eslint-disable-next-line svelte/no-at-html-tags -->
            <p class="desc">{@html sanitizeDescriptionHtml(payload.video.description)}</p>
          </details>
        {/if}
      </div>

      <aside class="related">
        {#if contentsTreeEnabled}
          <section class="contents-tree" aria-label="コンテンツツリー">
            <h3>コンテンツツリー</h3>
            <ContentsTreeList
              tree={contentsTree}
              loading={contentsTreeLoading}
              error={contentsTreeError}
            />
          </section>
        {/if}
        <h3>関連動画</h3>
        {#if relatedLoading}
          <div class="muted small">関連動画を取得中…</div>
        {:else if relatedError}
          <div class="muted small">取得失敗: {relatedError}</div>
        {:else if related.length === 0}
          <div class="muted small">関連動画は見つかりませんでした。</div>
        {:else}
          <ul class="related-list">
            {#each related.slice(0, relatedVisibleCount) as hit (hit.contentId)}
              <SearchHitCard {hit} compact />
            {/each}
          </ul>
        {/if}
      </aside>
    </div>
  {/if}
</section>

<style>
  .page {
    max-width: 1600px;
  }
  .page.classic {
    max-width: 1760px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 12px;
    flex-wrap: wrap;
  }
  .page.classic .head {
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border);
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.65) inset;
    padding: 12px 14px;
  }
  .head h2 {
    margin: 0;
    font-size: 18px;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .head-actions {
    flex-shrink: 0;
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .dl-btn {
    background: var(--theme-success-bg);
    color: var(--theme-success-text);
    border: 1px solid var(--theme-success-border);
    padding: 6px 14px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 13px;
  }
  .dl-btn:hover:not(:disabled) {
    background: var(--theme-success-border);
    color: var(--theme-text);
  }
  .dl-btn:disabled {
    opacity: 0.6;
    cursor: wait;
  }
  .page.classic .dl-btn,
  .page.classic .toolbar-btn,
  .page.classic :global(.head-actions .mylist-add-btn),
  .page.classic :global(.head-actions .mylist-create-btn) {
    background: linear-gradient(180deg, #ffffff 0%, #ebe2d4 100%);
    border: 1px solid var(--theme-border-strong);
    color: var(--theme-text);
    border-radius: 3px;
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.85) inset;
  }
  .page.classic .dl-btn:hover:not(:disabled),
  .page.classic .toolbar-btn:hover:not(:disabled) {
    background: linear-gradient(180deg, #fff8ef 0%, #e6d6c2 100%);
    color: var(--theme-text);
  }
  .dl-msg {
    padding: 8px 12px;
    border-radius: 6px;
    font-size: 12px;
    margin-bottom: 8px;
  }
  .dl-msg.ok {
    background: var(--theme-success-bg-2);
    border: 1px solid var(--theme-success-border);
    color: var(--theme-success-text);
  }
  .dl-msg.error {
    background: var(--theme-danger-bg);
    border: 1px solid var(--theme-danger-border);
    color: var(--theme-danger-text);
  }
  .back {
    color: var(--theme-accent-soft);
    text-decoration: none;
    font-size: 13px;
    flex-shrink: 0;
  }
  .back:hover {
    text-decoration: underline;
  }
  .muted {
    color: var(--theme-text-muted);
  }
  .small {
    font-size: 12px;
  }
  .error {
    background: var(--theme-danger-bg);
    border: 1px solid var(--theme-danger-border);
    color: var(--theme-danger-text);
    padding: 10px 12px;
    border-radius: 6px;
    font-size: 13px;
    white-space: pre-wrap;
  }
  .player-row {
    display: flex;
    align-items: stretch;
  }
  .player-frame {
    display: flex;
    flex-direction: column;
    gap: 0;
  }
  .page.classic .player-frame {
    border: 1px solid var(--theme-border);
    background: var(--theme-surface-2);
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.75) inset;
  }
  .viewer-toolbar {
    display: none;
  }
  .page.classic .viewer-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 10px 12px;
    background: linear-gradient(180deg, #fffdf9 0%, #efe6d9 100%);
    border-bottom: 1px solid var(--theme-border);
    color: var(--theme-text-soft);
    font-size: 13px;
  }
  .viewer-toolbar-meta,
  .viewer-toolbar-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .toolbar-id {
    font-weight: 700;
  }
  .toolbar-sep {
    color: var(--theme-text-faint);
  }
  .toolbar-btn {
    padding: 7px 12px;
    cursor: pointer;
    font-size: 12px;
  }
  .player-row.dragging {
    user-select: none;
    cursor: col-resize;
  }
  .player-col {
    flex: 1 1 auto;
    min-width: 0;
    contain: layout style paint;
  }
  .divider {
    width: 5px;
    cursor: col-resize;
    background: var(--theme-surface-3);
    border-left: 1px solid var(--theme-border-strong);
    border-right: 1px solid var(--theme-border-strong);
    flex-shrink: 0;
    transition: background 0.1s;
  }
  .divider:hover {
    background: var(--theme-surface-hover);
  }
  .dragging .divider {
    background: var(--theme-accent);
  }
  .page.classic .divider {
    width: 7px;
    background: linear-gradient(180deg, #f4efe6 0%, #e3d9ca 100%);
    border-left: 1px solid var(--theme-border);
    border-right: 1px solid var(--theme-border);
  }
  .comment-panel {
    flex-shrink: 0;
    overflow: hidden;
    position: relative;
  }
  .page.classic .comment-panel {
    background: var(--theme-surface-2);
    border-left: 1px solid var(--theme-border);
  }
  .side-header {
    display: none;
  }
  .page.classic .side-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--theme-border);
    background: linear-gradient(180deg, #fffdf9 0%, #f2e8db 100%);
    color: var(--theme-text);
    font-size: 13px;
    font-weight: 700;
  }
  .side-toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-weight: 400;
    font-size: 12px;
    color: var(--theme-text-soft);
  }
  .comment-loading {
    position: absolute;
    top: 42px;
    left: 12px;
    z-index: 1;
    color: var(--theme-text-muted);
    font-size: 12px;
  }
  .below {
    display: grid;
    grid-template-columns: 1fr 360px;
    gap: 16px;
    margin-top: 12px;
    contain: layout style;
  }
  .page.classic .below {
    grid-template-columns: minmax(0, 1fr) 360px;
    gap: 12px;
  }
  @media (max-width: 1100px) {
    .below {
      grid-template-columns: 1fr;
    }
  }
  .meta {
    color: var(--theme-text-soft);
    font-size: 13px;
    min-width: 0;
    overflow: hidden;
  }
  .page.classic .meta,
  .page.classic .related {
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border);
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.75) inset;
    padding: 12px 14px;
  }
  .row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 6px;
  }
  .dot {
    color: var(--theme-text-faint);
  }
  .page.classic .row:first-child {
    margin-top: 0;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--theme-border);
  }
  .quality {
    background: var(--theme-accent-bg);
    color: var(--theme-accent-soft);
    border-radius: 999px;
    padding: 0 8px;
    font-size: 11px;
  }
  .page.classic .quality {
    border-radius: 3px;
    border: 1px solid var(--theme-accent-border);
    background: linear-gradient(180deg, #fff8ef 0%, #f1e1d2 100%);
    color: var(--theme-accent);
  }
  .external {
    margin-left: auto;
    color: var(--theme-accent-soft);
    text-decoration: none;
  }
  .external:hover {
    text-decoration: underline;
  }
  .session-note {
    margin: 0 0 8px;
    padding: 6px 10px;
    font-size: 12px;
    border: 1px solid var(--theme-accent-border);
    border-radius: 6px;
    background: var(--theme-accent-bg);
  }
  details {
    margin-top: 12px;
    color: var(--theme-text-soft);
  }
  details > summary {
    cursor: pointer;
    color: var(--theme-text-soft);
    margin-bottom: 6px;
  }
  .desc {
    white-space: pre-wrap;
    line-height: 1.6;
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border);
    padding: 10px 12px;
    border-radius: 6px;
    overflow: hidden;
    min-width: 0;
    word-break: break-word;
  }
  .page.classic .desc {
    border-radius: 3px;
    background: #fffcf7;
  }
  .ng-banner {
    background: var(--theme-danger-bg-2);
    color: var(--theme-danger-text);
    border: 1px solid var(--theme-danger-border);
    padding: 4px 10px;
    border-radius: 6px;
    font-size: 12px;
    margin-top: 6px;
    display: inline-block;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 8px;
    min-width: 0;
  }
  .tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: var(--theme-border);
    color: var(--theme-chip-text);
    padding: 3px 10px;
    border-radius: 999px;
    font-size: 12px;
    text-decoration: none;
    border: 1px solid transparent;
  }
  .page.classic .tag {
    border-radius: 3px;
    background: linear-gradient(180deg, #f6efe4 0%, #e7dccb 100%);
    border-color: var(--theme-border);
    color: var(--theme-text-soft);
  }
  .tag:hover {
    background: var(--theme-border-strong);
    color: var(--theme-text);
    border-color: var(--theme-border-focus);
  }
  .tag.locked {
    background: var(--theme-accent-bg);
    color: var(--theme-accent-soft);
  }
  .tag.locked:hover {
    background: var(--theme-accent-border);
    color: var(--theme-text);
  }
  .lock {
    font-size: 9px;
    opacity: 0.7;
  }
  .related h3 {
    margin: 0 0 8px;
    font-size: 14px;
    color: var(--theme-text-soft);
  }
  .page.classic .related h3 {
    margin-bottom: 10px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--theme-border);
    color: var(--theme-text);
  }
  .related-list {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .contents-tree {
    margin-bottom: 16px;
  }

  .pip-resume {
    margin-top: 4px;
    background: var(--theme-accent);
    color: var(--theme-accent-fg);
    border: none;
    padding: 8px 16px;
    border-radius: 8px;
    cursor: pointer;
    font-size: 13px;
    font-weight: 600;
  }
  .pip-resume:hover {
    background: var(--theme-accent-hover);
  }
  .pip-other-title {
    font-size: 12px;
    color: var(--theme-on-overlay);
    opacity: 0.85;
    max-width: 80%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: center;
    text-shadow: 0 1px 3px rgba(0, 0, 0, 0.6);
  }
  .pip-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 10px;
    margin-top: 4px;
  }
  .pip-link {
    color: var(--theme-on-overlay);
    opacity: 0.9;
    font-size: 12px;
    text-decoration: underline;
    padding: 4px 8px;
  }
  .pip-link:hover {
    opacity: 1;
  }

  .loading-skeleton {
    background: var(--theme-bg);
    border-radius: 8px;
    overflow: hidden;
    aspect-ratio: 16 / 9;
    width: 100%;
    position: relative;
  }
  .skeleton-thumb {
    width: 100%;
    height: 100%;
    object-fit: cover;
    filter: brightness(0.3) blur(2px);
  }
  .skeleton-overlay {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
  }
  .skeleton-spinner {
    width: 36px;
    height: 36px;
    border: 3px solid rgba(255, 255, 255, 0.2);
    border-top-color: #fff;
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .skeleton-text {
    color: var(--theme-text);
    font-size: 13px;
    text-shadow: 0 1px 4px rgba(0, 0, 0, 0.6);
  }

  :global(body:has(:fullscreen)) .head,
  :global(body:has(:fullscreen)) .divider,
  :global(body:has(:fullscreen)) .comment-panel,
  :global(body:has(:fullscreen)) .below {
    display: none !important;
  }
</style>
