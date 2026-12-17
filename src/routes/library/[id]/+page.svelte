<script lang="ts">
  import { onDestroy } from 'svelte';
  import { confirmDialog } from '$lib/dialogs';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import Player from '$lib/player/Player.svelte';
  import CommentList from '$lib/player/CommentList.svelte';
  import QueueBanner from '$lib/QueueBanner.svelte';
  import LockIcon from '$lib/LockIcon.svelte';
  import PipPlaceholder from '$lib/player/PipPlaceholder.svelte';
  import CommentSnapshots from '$lib/library/CommentSnapshots.svelte';
  import BurnInExportPanel from '$lib/burnin/BurnInExportPanel.svelte';
  import { BurnInExportController } from '$lib/burnin/exportController.svelte';
  import {
    deleteLibraryVideo,
    dtoToPlayerComment,
    localAudioUrl,
    localVideoUrl,
    prepareLocalPlayback,
    remuxLocalVideo,
    type LocalPlaybackPayload,
    listCommentSnapshots,
    loadSnapshotComments,
    deleteCommentSnapshot,
    updateSnapshotNote,
    refetchVideoComments,
    type CommentSnapshotRow,
  } from '$lib/api';
  import { formatDate, formatDuration, formatNumber, videoUrl } from '$lib/format';
  import type { PlayerComment } from '$lib/player/types';
  import { filterComments, listNgRules, subscribeNgRules, type NgRule } from '$lib/stores/ngRules';
  import { parseStartTime } from '$lib/stores/libraryQuery';
  import { addHistory } from '$lib/stores/history';
  import { getBool, getStr, loadSettings } from '$lib/stores/settings.svelte';
  import { sanitizeDescriptionHtml } from '$lib/sanitize';
  import { miniPlayer } from '$lib/player/miniPlayerStore.svelte';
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
    localBackLink,
    shouldForceAutoplay,
    tagSearchHref,
  } from '$lib/player/watchPage';
  import { setQueueIndexByVideoId, subscribeQueue } from '$lib/stores/playbackQueue';

  let local = $state<LocalPlaybackPayload | null>(null);
  let localSrc = $state<string | null>(null);
  let localAudioSrc = $state<string | null>(null);
  let pending = $state(true);
  let error = $state<string | null>(null);
  let currentTime = $state(0);
  let comments = $state<PlayerComment[]>([]);
  let commentsSettled = $state(false);

  let ngRules = $state<NgRule[]>(listNgRules());
  const ngUnsub = subscribeNgRules(() => (ngRules = listNgRules()));

  let visibleComments = $derived(filterComments(ngRules, comments));
  let ngFilteredCount = $derived(comments.length - visibleComments.length);

  let snapshots = $state<CommentSnapshotRow[]>([]);
  let activeSnapshotId = $state<number | null>(null);
  let snapshotLoading = $state(false);
  let snapshotMessage = $state<string | null>(null);
  let editingNoteId = $state<number | null>(null);
  let editingNoteText = $state('');
  let playerKey = $state(0);
  let _pendingResumeTime: number | null = null;

  type PlayerRef = { seek: (t: number) => void; getVideo: () => HTMLVideoElement | null };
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
    const id = local?.videoId ?? videoId;
    if (!id) return;
    loop = computeDefaultLoop(page.url, id);
  });

  const panel = createPanelResize();

  let back = $derived(localBackLink(page.url));

  async function load(id: string) {
    if (!id) return;
    loadingFor = id;
    consumedStartAt = null;
    pending = true;
    error = null;
    local = null;
    localSrc = null;
    localAudioSrc = null;
    comments = [];
    commentsSettled = false;

    try {
      const [, result] = await Promise.all([loadSettings(), prepareLocalPlayback(id)]);
      loop = computeDefaultLoop(page.url, id);
      loopUserSet = false;
      if (loadingFor !== id) return;
      if (!result) {
        error = `${id} はライブラリに無い、または video.mp4 が見つかりません。`;
        pending = false;
        return;
      }
      local = result;
      await loadSnapshots(id);
      if (snapshots.length > 0) {
        activeSnapshotId = snapshots[0].id;
      }
      try {
        localSrc = await localVideoUrl(id);
        if (result.localAudioPath) {
          localAudioSrc = await localAudioUrl(id);
        }
      } catch (e) {
        error = `ローカル URL 解決失敗: ${e}`;
        pending = false;
        return;
      }
      if (loadingFor !== id) return;
      comments = result.comments.map(dtoToPlayerComment);
      commentsSettled = true;
      addHistory({
        videoId: result.videoId,
        title: result.title,
        thumbnailUrl: result.thumbnailUrl ?? undefined,
        uploaderName: result.uploaderName ?? undefined,
        duration: result.durationSec,
        viewCount: result.viewCount ?? undefined,
        source: 'local',
      });
      pending = false;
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

  let startAtSec = $derived(parseStartTime(page.url.searchParams.get('t')));
  let consumedStartAt: string | null = null;

  $effect(() => {
    const t = startAtSec;
    const id = videoId;
    if (t == null || !id) return;
    const key = `${id}@${t}`;
    if (consumedStartAt === key) return;
    if (!playerRef) return;
    consumedStartAt = key;
    playerRef.seek(t);
  });

  function handleSeek(t: number) {
    playerRef?.seek(t);
  }

  function handleEnded() {
    const next = advanceQueueAfter(local?.videoId ?? videoId);
    if (next) void goto(next);
  }

  function getResumePosition(id: string): number {
    if (_pendingResumeTime != null) {
      const t = _pendingResumeTime;
      _pendingResumeTime = null;
      return t;
    }
    const pipPos = miniPlayer.consumeReturnPosition(id);
    if (pipPos > 0) return pipPos;
    if (!getBool('playback.resume_enabled')) return 0;
    return readResumePosition(id);
  }

  function handleTimeUpdate(time: number) {
    currentTime = time;
    if (local && time > 0) {
      writeResumePosition(local.videoId, time);
    }
    if (
      local &&
      miniPlayer.active &&
      !miniPlayer.audioOwned &&
      miniPlayer.source?.videoId === local.videoId
    ) {
      miniPlayer.setHandoffTime(time);
    }
  }

  let remuxing = $state(false);
  let remuxMessage = $state<string | null>(null);
  async function onRemux(id: string) {
    remuxing = true;
    remuxMessage = null;
    try {
      const msg = await remuxLocalVideo(id);
      remuxMessage = msg + ' — リロードします';
      await load(id);
    } catch (e) {
      remuxMessage = `失敗: ${e}`;
    } finally {
      remuxing = false;
    }
  }

  function openPipForCurrentVideo(): boolean {
    if (!local || !localSrc) return false;
    if (isPipBusy(local.videoId)) return false;
    const vid = playerRef?.getVideo();
    const t = vid?.currentTime ?? currentTime ?? 0;
    const wasPlaying = vid != null && !vid.paused && !vid.ended;
    const snapVideoId = local.videoId;
    const snapTitle = local.title;
    const snapSrc = localSrc;
    const snapAudio = localAudioSrc ?? undefined;
    const snapHref = page.url.pathname + (page.url.search ?? '');
    if (snapVideoId) {
      writeResumePosition(snapVideoId, t);
    }
    miniPlayer.open({
      source: {
        kind: 'local',
        videoId: snapVideoId,
        localSrc: snapSrc,
        localAudioSrc: snapAudio,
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
    togglePipFor(local?.videoId ?? '', openPipForCurrentVideo);
  }

  let pipActiveForThis = $derived(isPipPlayingHere(local?.videoId ?? ''));
  let pipActiveForOther = $derived(isPipPlayingOther(local?.videoId ?? ''));
  let pipExpandHref = $derived(miniPlayer.expandHref || '/');
  let pipOtherTitle = $derived(miniPlayer.title || 'ミニプレイヤー');
  $effect(() => {
    if (pipActiveForThis && local && commentsSettled) {
      miniPlayer.updateComments(local.videoId, visibleComments, comments);
    }
  });

  pollWhileHandingOff(
    () => local?.videoId,
    () => {
      const v = playerRef?.getVideo();
      if (v) miniPlayer.setSourcePaused(v.paused || v.ended);
    },
  );

  openPipOnLeave(openPipForCurrentVideo);

  async function onDelete(id: string) {
    if (!(await confirmDialog('ライブラリから完全削除しますか？'))) return;
    try {
      await deleteLibraryVideo(id);
      window.location.href = '/library';
    } catch (e) {
      error = `削除失敗: ${e}`;
    }
  }

  async function loadSnapshots(vid: string) {
    try {
      snapshots = await listCommentSnapshots(vid);
    } catch {
      snapshots = [];
    }
  }

  async function switchSnapshot(snapId: number) {
    if (snapshotLoading) return;
    snapshotLoading = true;
    snapshotMessage = null;
    try {
      const cs = await loadSnapshotComments(snapId);
      const newComments = cs.map(dtoToPlayerComment);
      const vid = playerRef?.getVideo();
      const t = vid ? vid.currentTime : currentTime;
      _pendingResumeTime = t;
      comments = newComments;
      commentsSettled = true;
      activeSnapshotId = snapId;
      playerKey++;
      void loadSnapshots(videoId);
    } catch (e) {
      snapshotMessage = `コメント読込失敗: ${e}`;
      void loadSnapshots(videoId);
    } finally {
      snapshotLoading = false;
    }
  }

  async function onRefetch(vid: string) {
    if (!(await confirmDialog('niconico から最新のコメントを再取得しますか？'))) return;
    snapshotLoading = true;
    snapshotMessage = null;
    try {
      const newId = await refetchVideoComments(vid);
      await loadSnapshots(vid);
      snapshotMessage = `再取得完了 (新スナップショット #${newId})`;
      activeSnapshotId = newId;
    } catch (e) {
      snapshotMessage = `再取得失敗: ${e}`;
    } finally {
      snapshotLoading = false;
    }
  }

  async function onDeleteSnapshot(snapId: number) {
    if (!(await confirmDialog('このスナップショットを削除しますか？'))) return;
    try {
      await deleteCommentSnapshot(snapId);
      await loadSnapshots(videoId);
      if (activeSnapshotId === snapId) {
        activeSnapshotId = null;
        if (snapshots.length > 0) {
          await switchSnapshot(snapshots[0].id);
        } else {
          comments = [];
          commentsSettled = true;
        }
      }
    } catch (e) {
      snapshotMessage = `削除失敗: ${e}`;
    }
  }

  function startEditNote(snap: CommentSnapshotRow) {
    editingNoteId = snap.id;
    editingNoteText = snap.note ?? '';
  }

  function cancelEditNote() {
    editingNoteId = null;
    editingNoteText = '';
  }

  async function saveNote(snapId: number) {
    try {
      await updateSnapshotNote(snapId, editingNoteText || null);
      await loadSnapshots(videoId);
      editingNoteId = null;
      editingNoteText = '';
    } catch (e) {
      snapshotMessage = `ノート保存失敗: ${e}`;
    }
  }

  const burnIn = new BurnInExportController();

  onDestroy(() => {
    ngUnsub();
    unsubQueueLoop();
    burnIn.cancel();
  });
</script>

<svelte:window onmousemove={panel.move} onmouseup={panel.stop} />

<section class="page" class:classic={isClassicTheme}>
  <div class="head">
    <a class="back" href={back.href}>{back.label}</a>
    <h2>{local?.title ?? videoId}</h2>
    {#if local}
      <span class="local-badge">ローカル再生</span>
      <button
        type="button"
        class="ghost-btn"
        title="WebKit 互換 MP4 へ ffmpeg で作り直す"
        disabled={remuxing}
        onclick={() => onRemux(local!.videoId)}>{remuxing ? 'remux 中…' : '再 mux'}</button
      >
      <button
        type="button"
        class="danger-btn"
        title="ライブラリから完全削除"
        onclick={() => onDelete(local!.videoId)}>削除</button
      >
    {/if}
  </div>

  <QueueBanner videoId={local?.videoId ?? videoId} />

  {#if remuxMessage}
    <div class="info">{remuxMessage}</div>
  {/if}

  {#if pending}
    <div class="muted">読み込み中…</div>
  {:else if error}
    <div class="error">{error}</div>
    <p class="muted">
      オンラインで見るなら <a href={`/video/${videoId}`}>/video/{videoId}</a> へ。
    </p>
  {:else if local && localSrc}
    {@const lp = local}
    {@const ls = localSrc}
    {@const las = localAudioSrc}

    <div class="local-banner">
      <span class="local-marker" aria-hidden="true">LOCAL</span>
      <div class="local-banner-text">
        <strong>ローカル再生中</strong>
        <span class="local-banner-sub">
          ネット接続不要 / コメントは DL 時点のスナップショット
          {#if las}<span class="dot">·</span>映像 + 音声 別ファイル同期再生{/if}
        </span>
      </div>
      <a class="local-banner-online" href={`/video/${lp.videoId}`} title="オンラインで開く">
        オンラインで見る ↗
      </a>
    </div>

    <div class="player-frame">
      <div class="viewer-toolbar">
        <div class="viewer-toolbar-meta">
          <span class="toolbar-id">{lp.videoId}</span>
          <span class="toolbar-sep">|</span>
          <span>{formatDuration(lp.durationSec)}</span>
          {#if lp.postedAt}
            <span class="toolbar-sep">|</span>
            <span>{formatDate(new Date(lp.postedAt * 1000).toISOString())}</span>
          {/if}
        </div>
        <div class="viewer-toolbar-actions">
          <a class="toolbar-link" href={`/video/${lp.videoId}`}>ニコニコで再生</a>
        </div>
      </div>
      <div class="player-row" class:dragging={panel.dragging}>
        <div class="player-col">
          {#if pipActiveForThis}
            <PipPlaceholder
              thumbnailUrl={lp.thumbnailUrl}
              videoId={lp.videoId}
              text="ミニプレイヤーで再生中"
            >
              <button type="button" class="pip-resume" onclick={() => miniPlayer.close()}>
                ここで再生に戻す
              </button>
            </PipPlaceholder>
          {:else if pipActiveForOther}
            <PipPlaceholder
              thumbnailUrl={lp.thumbnailUrl}
              videoId={lp.videoId}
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
            {#key playerKey}
              <Player
                bind:this={playerRef}
                hlsUrl=""
                localSrc={ls}
                localAudioSrc={las ?? undefined}
                comments={visibleComments}
                videoTitle={lp.title}
                videoId={lp.videoId}
                onTime={handleTimeUpdate}
                onEnded={handleEnded}
                resumePosition={getResumePosition(lp.videoId)}
                {loop}
                onLoopChange={(v) => {
                  loop = v;
                  loopUserSet = true;
                }}
                onTogglePip={togglePip}
                pipActive={false}
                forceAutoplay={shouldForceAutoplay(page.url, lp.videoId)}
                short={lp.isShort}
              />
            {/key}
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
              <span>{formatNumber(visibleComments.length)} 件</span>
              <label class="side-toggle">
                <input type="checkbox" checked={loop} onchange={() => (loop = !loop)} />
                <span>連続再生</span>
              </label>
            </div>
          {/if}
          <CommentList comments={visibleComments} {currentTime} onSeek={handleSeek} />
        </div>
      </div>
    </div>

    <div class="below">
      <div class="meta">
        <div class="row">
          <span>{lp.videoId}</span>
          <span class="dot">·</span>
          <span>{formatDuration(lp.durationSec)}</span>
          {#if lp.postedAt}
            <span class="dot">·</span>
            <span>{formatDate(new Date(lp.postedAt * 1000).toISOString())}</span>
          {/if}
          <span class="dot">·</span>
          <span>コメ {formatNumber(comments.length)}</span>
          <a class="external" href={videoUrl(lp.videoId)} target="_blank" rel="noreferrer noopener"
            >ニコニコで開く ↗</a
          >
        </div>
        {#if lp.uploaderName}
          <div class="row owner">
            {#if lp.uploaderId}
              <a
                href={`/user/${lp.uploaderId}?kind=${lp.uploaderType ?? 'user'}&name=${encodeURIComponent(lp.uploaderName)}`}
                class="owner-link"
              >
                <span>{lp.uploaderName}</span>
              </a>
            {:else}
              <span>{lp.uploaderName}</span>
            {/if}
            {#if lp.uploaderType}<span class="muted">({lp.uploaderType})</span>{/if}
          </div>
        {/if}
        {#if lp.tags.length > 0}
          <div class="tags" aria-label="タグ">
            {#each lp.tags as tag (tag.name)}
              <a
                class="tag"
                class:locked={tag.isLocked}
                href={tagSearchHref(tag.name)}
                title="このタグで検索"
              >
                {#if tag.isLocked}<LockIcon />{/if}
                {tag.name}
              </a>
            {/each}
          </div>
        {/if}
        {#if lp.description}
          <details open={expandDescription}>
            <summary>説明文</summary>
            <!-- eslint-disable-next-line svelte/no-at-html-tags -->
            <p class="desc">{@html sanitizeDescriptionHtml(lp.description)}</p>
          </details>
        {/if}
      </div>

      <CommentSnapshots
        {snapshots}
        activeId={activeSnapshotId}
        loading={snapshotLoading}
        message={snapshotMessage}
        editingId={editingNoteId}
        bind:editingText={editingNoteText}
        onSwitch={switchSnapshot}
        onStartEdit={startEditNote}
        onSaveNote={saveNote}
        onCancelEdit={cancelEditNote}
        onDelete={onDeleteSnapshot}
        onRefetch={() => onRefetch(lp.videoId)}
      >
        <BurnInExportPanel
          {burnIn}
          videoId={lp.videoId}
          snapshotId={activeSnapshotId}
          durationSec={lp.durationSec}
        />
      </CommentSnapshots>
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
  .back {
    color: var(--theme-accent-soft);
    text-decoration: none;
    font-size: 13px;
    flex-shrink: 0;
  }
  .back:hover {
    text-decoration: underline;
  }
  .local-badge {
    background: var(--theme-success-bg);
    color: var(--theme-success-text);
    border: 1px solid var(--theme-success-border);
    padding: 2px 10px;
    border-radius: 999px;
    font-size: 11px;
    flex-shrink: 0;
  }
  .ghost-btn {
    background: transparent;
    border: 1px solid var(--theme-accent-border);
    color: var(--theme-accent-soft);
    padding: 2px 10px;
    border-radius: 999px;
    font-size: 11px;
    cursor: pointer;
  }
  .ghost-btn:hover:not(:disabled) {
    background: var(--theme-accent-bg);
  }
  .ghost-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .danger-btn {
    background: transparent;
    border: 1px solid var(--theme-danger-border);
    color: var(--theme-danger-text);
    padding: 2px 10px;
    border-radius: 999px;
    font-size: 11px;
    cursor: pointer;
  }
  .danger-btn:hover {
    background: var(--theme-danger-bg);
  }
  .page.classic .local-badge {
    border-radius: 3px;
    background: linear-gradient(180deg, #fffdf9 0%, #e9f0e3 100%);
    border: 1px solid #bfd0b3;
    color: #355f2e;
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.85) inset;
    padding: 3px 10px;
  }
  .page.classic .ghost-btn {
    background: linear-gradient(180deg, #ffffff 0%, #ebe2d4 100%);
    border: 1px solid var(--theme-border-strong);
    color: var(--theme-text);
    border-radius: 3px;
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.85) inset;
    padding: 3px 10px;
  }
  .page.classic .ghost-btn:hover:not(:disabled) {
    background: linear-gradient(180deg, #fff8ef 0%, #e6d6c2 100%);
  }
  .page.classic .danger-btn {
    background: linear-gradient(180deg, #fffafa 0%, #f6e0e0 100%);
    border: 1px solid #d8b1b1;
    color: #7e2020;
    border-radius: 3px;
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.85) inset;
    padding: 3px 10px;
  }
  .page.classic .danger-btn:hover {
    background: linear-gradient(180deg, #fff0f0 0%, #efc8c8 100%);
  }
  .muted {
    color: var(--theme-text-muted);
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
  .info {
    background: var(--theme-accent-bg);
    color: var(--theme-accent-soft);
    border: 1px solid var(--theme-accent-border);
    padding: 8px 12px;
    border-radius: 6px;
    font-size: 12px;
    margin-bottom: 8px;
  }
  .local-banner {
    display: flex;
    align-items: center;
    gap: 12px;
    background: linear-gradient(90deg, var(--theme-success-bg-2) 0%, var(--theme-success-bg) 100%);
    border: 1px solid var(--theme-success-border);
    border-left: 4px solid var(--theme-success-strong);
    color: var(--theme-success-text);
    padding: 10px 16px;
    border-radius: 6px;
    margin-bottom: 10px;
  }
  .local-marker {
    background: var(--theme-success-strong);
    color: var(--theme-success-bg-2);
    font-weight: 700;
    font-size: 11px;
    letter-spacing: 0.05em;
    padding: 4px 8px;
    border-radius: 4px;
    flex-shrink: 0;
  }
  .local-banner-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .local-banner-text strong {
    font-size: 14px;
    color: var(--theme-success-text);
  }
  .local-banner-sub {
    font-size: 11px;
    color: var(--theme-success-text);
  }
  .local-banner-online {
    color: var(--theme-accent-soft);
    text-decoration: none;
    font-size: 12px;
    padding: 4px 10px;
    border: 1px solid var(--theme-accent-border);
    border-radius: 999px;
    flex-shrink: 0;
  }
  .local-banner-online:hover {
    background: var(--theme-accent-bg);
  }
  .page.classic .local-banner {
    border-radius: 3px;
    background: linear-gradient(180deg, #fffdf7 0%, #e9f0e3 100%);
  }
  .player-frame {
    display: flex;
    flex-direction: column;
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
  .toolbar-link {
    display: inline-flex;
    align-items: center;
    padding: 7px 12px;
    border: 1px solid var(--theme-border-strong);
    border-radius: 3px;
    text-decoration: none;
    color: var(--theme-text);
    background: linear-gradient(180deg, #ffffff 0%, #ebe2d4 100%);
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.85) inset;
  }
  .toolbar-link:hover {
    background: linear-gradient(180deg, #fff8ef 0%, #e6d6c2 100%);
  }
  .player-row {
    display: flex;
    align-items: stretch;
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
  .below {
    display: grid;
    grid-template-columns: 1fr;
    gap: 16px;
    margin-top: 12px;
  }
  .meta {
    color: var(--theme-text-soft);
    font-size: 13px;
    min-width: 0;
    overflow: hidden;
  }
  .page.classic .meta {
    background: var(--theme-surface-2);
    border: 1px solid var(--theme-border);
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.75) inset;
    padding: 12px 14px;
  }
  .page.classic .row:first-child {
    margin-top: 0;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--theme-border);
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
  .external {
    margin-left: auto;
    color: var(--theme-accent-soft);
    text-decoration: none;
  }
  .external:hover {
    text-decoration: underline;
  }
  .owner-link {
    color: var(--theme-text);
    text-decoration: none;
  }
  .owner-link:hover {
    text-decoration: underline;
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
  .pip-resume {
    margin-top: 4px;
    background: var(--theme-accent);
    color: var(--theme-on-overlay);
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
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 8px;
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
  }
  .page.classic .tag {
    border-radius: 3px;
    background: linear-gradient(180deg, #f6efe4 0%, #e7dccb 100%);
    border: 1px solid var(--theme-border);
    color: var(--theme-text-soft);
  }
  .tag:hover {
    background: var(--theme-border-strong);
    color: var(--theme-text);
  }
  .tag.locked {
    background: var(--theme-accent-bg);
    color: var(--theme-accent-soft);
  }
  :global(body:has(:fullscreen)) .head,
  :global(body:has(:fullscreen)) .divider,
  :global(body:has(:fullscreen)) .comment-panel,
  :global(body:has(:fullscreen)) .below {
    display: none !important;
  }
</style>
