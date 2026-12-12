<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Hls from 'hls.js';
  import type { Level } from 'hls.js';
  import hlsWorkerUrl from 'hls.js/dist/hls.worker.js?url';
  import CommentLayer from './CommentLayer.svelte';
  import ControlBar from './ControlBar.svelte';
  import { bindShortcuts, type PlayerActions } from './shortcuts';
  import { disableSubtleCryptoOnce } from './disableSubtleCrypto';
  import { TauriHlsLoader } from './tauriHlsLoader';
  import { isWebKitEngine } from './niconiComments';
  import { pickBestLevelIndex } from './levels';
  import { canvasHasRenderedVideoPixels, containSize, screenshotFileName } from './screenshot';
  import type { PlayerComment } from './types';
  import { extractOnlineFrame, extractVideoFrame, type Storyboard } from '$lib/api';
  import { getBool, getNum } from '$lib/stores/settings.svelte';
  import { readSavedMuted, readSavedVolume, saveMuted, saveVolume } from './volumePersistence';
  import * as pluginBus from '$lib/plugins/eventBus';
  import { pluginPlayerActions } from '$lib/plugins/registry';
  import { clearPlayerState, updatePlayerState } from '$lib/plugins/playerState.svelte';

  type Props = {
    hlsUrl: string;
    localSrc?: string;
    localAudioSrc?: string;
    comments: PlayerComment[];
    refreshHlsUrl?: () => Promise<string>;
    onTime?: (time: number) => void;
    initialQualityLabel?: string;
    resumePosition?: number;
    loop?: boolean;
    compact?: boolean;
    short?: boolean;
    onTogglePip?: () => void;
    pipActive?: boolean;
    onLoopChange?: (value: boolean) => void;
    videoTitle?: string;
    videoId?: string;
    initialMuted?: boolean;
    onReadyForAudio?: () => void;
    onEnded?: () => void;
    onPlaybackStart?: () => void;
    forceAutoplay?: boolean;
    onPause?: (time: number) => void;
    storyboard?: Storyboard | null;
  };

  let {
    hlsUrl,
    localSrc,
    localAudioSrc,
    comments,
    refreshHlsUrl,
    onTime,
    initialQualityLabel,
    resumePosition = 0,
    loop = false,
    compact = false,
    short = false,
    onTogglePip,
    pipActive = false,
    onLoopChange,
    initialMuted = false,
    onReadyForAudio,
    onEnded: onEndedExternal,
    onPlaybackStart,
    forceAutoplay = false,
    videoTitle = '',
    videoId = '',
    onPause,
    storyboard = null,
  }: Props = $props();

  let stage = $state<HTMLDivElement | null>(null);
  let video = $state<HTMLVideoElement | null>(null);
  let commentLayer = $state<CommentLayer | undefined>();
  // WebKit (GStreamer) ではシーク中にデコード途中のフレームが見えるので映像を隠す。
  // Chromium (WebView2) は直前のフレームを保ったままシークするため、隠すとシークや
  // シークバーのドラッグのたびに黒く点滅するだけなので隠さない。
  const maskWhileSeeking = isWebKitEngine();
  // hls.js の ESM 版は workerPath を渡さないと Worker を使わず、セグメントの復号と
  // トランスマックスをメインスレッドで行う (取得のたびに数十 ms 固まり、映像やコメントが
  // カクつく)。Chromium (WebView2) では同梱の Worker と WebCrypto に任せる。
  // WebKitGTK は SubtleCrypto の AES-CBC が壊れているため、従来どおり crypto.subtle を
  // 隠してメインスレッドの JS AES を使う (Worker の中の crypto.subtle は隠せない)。
  const hlsWorkerPath = isWebKitEngine() ? null : hlsWorkerUrl;
  let audioEl = $state<HTMLAudioElement | null>(null);
  let hls: Hls | null = null;
  let isSeeking = $state(false);
  let seekUnhideTimer: ReturnType<typeof setTimeout> | null = null;
  let pendingVideoErrorTimer: ReturnType<typeof setTimeout> | null = null;
  function clearPendingVideoError() {
    if (pendingVideoErrorTimer) {
      clearTimeout(pendingVideoErrorTimer);
      pendingVideoErrorTimer = null;
    }
  }

  let paused = $state(true);
  let currentTime = $state(0);
  let duration = $state(0);
  let volume = $state(1);
  let muted = $state(false);
  let playbackRate = $state(1);
  let commentsEnabled = $state(compact || getBool('comment.default_enabled'));
  let commentOpacity = $state(getNum('comment.default_opacity'));
  let abLoop = $state<{ in: number | null; out: number | null; enabled: boolean }>({
    in: null,
    out: null,
    enabled: false,
  });
  let errorMessage = $state<string | null>(null);
  let loadingMessage = $state<string | null>(null);
  let isFullscreen = $state(false);
  let controlsVisible = $state(true);
  let screenshotMsg = $state<string | null>(null);
  let hideTimer: ReturnType<typeof setTimeout> | null = null;
  let hlsLevels = $state<Level[]>([]);
  let currentLevel = $state(-1);
  let lastTimeUpdateTs = 0;
  let userPickedLevel = -1;
  let desiredHeight: number | null = null;
  let restoreAfterReattach: {
    play: boolean;
    rate: number;
    rateExplicit?: boolean;
    silentPlay?: boolean;
  } | null = null;
  let suppressPlayEventOnce = false;
  let pendingSeek: number | null = null;
  let activeHlsUrl = '';
  let reattaching = $state(false);
  let playbackStarted = false;
  let initialized = false;
  let userPaused = false;
  let restoreSeeking = $state(false);
  let restoreSeekTimer: ReturnType<typeof setTimeout> | null = null;
  let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  let reattachFailed = false;

  const MAX_HLS_REISSUE_RETRIES = 3;
  const MAX_RECOVERY_ATTEMPTS = 3;
  const RESET_AFTER_LOADED_FRAGS = 3;
  let reissueAttempts = 0;
  let mediaRecoveryAttempts = 0;
  let networkRecoveryAttempts = 0;
  let stallRecoveryAttempts = 0;
  let consecutiveLoadedFrags = 0;
  let nonFatalTimer: ReturnType<typeof setTimeout> | null = null;
  let nonFatalCount = 0;
  let stallNudgeTimer: ReturnType<typeof setTimeout> | null = null;

  function showNonFatal(msg: string) {
    nonFatalCount++;
    loadingMessage = msg;
    if (nonFatalTimer) clearTimeout(nonFatalTimer);
    nonFatalTimer = setTimeout(() => {
      nonFatalCount = 0;
      if (loadingMessage === msg) loadingMessage = null;
      nonFatalTimer = null;
    }, 3000);
  }

  function showControls() {
    controlsVisible = true;
    if (hideTimer) clearTimeout(hideTimer);
    if (!paused) {
      hideTimer = setTimeout(() => {
        controlsVisible = false;
      }, 3000);
    }
  }

  async function takeScreenshot() {
    const container = stage;
    const captureComments = commentsEnabled;
    const t = currentLogicalTime();
    if (!container) return;
    screenshotMsg = 'スクリーンショット準備中…';
    const rect = container.getBoundingClientRect();
    let w = Math.round(rect.width);
    let h = Math.round(rect.height);
    if (w === 0 || h === 0) return;

    let frame: ImageBitmap | null = null;
    let b64: string | null = null;
    if (videoId) {
      try {
        b64 = await extractVideoFrame(videoId, t);
      } catch {
        /* ignore */
      }
    }
    if (!b64 && hlsUrl) {
      try {
        b64 = await extractOnlineFrame(hlsUrl, t);
      } catch {
        /* ignore */
      }
    }
    if (b64) {
      try {
        const resp = await fetch(`data:image/png;base64,${b64}`);
        frame = await createImageBitmap(await resp.blob());
      } catch {
        /* ignore */
      }
    }

    let videoFallbackDrawn = false;
    const canUseVideoFallback =
      !!video && video.readyState >= 2 && video.videoWidth > 0 && video.videoHeight > 0;
    if (!frame && canUseVideoFallback && video) {
      w = video.videoWidth;
      h = video.videoHeight;
    }

    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    const ctx = c.getContext('2d');
    if (!ctx) return;
    if (frame) {
      const { dw, dh } = containSize(frame.width, frame.height, w, h);
      ctx.drawImage(frame, (w - dw) / 2, (h - dh) / 2, dw, dh);
      frame.close();
    } else if (canUseVideoFallback && video) {
      try {
        ctx.drawImage(video, 0, 0, w, h);
        videoFallbackDrawn = canvasHasRenderedVideoPixels(c);
        if (!videoFallbackDrawn) {
          console.warn('[Player] screenshot: video drawImage produced a blank canvas');
        }
      } catch (e) {
        console.warn('[Player] screenshot: video drawImage failed', e);
      }
    }

    // 縦横比の違う映像の余白は、プレイヤーの見た目どおり黒にする。映像が描けたかの判定
    // (透明かどうか) の後で、描いた映像の背面に敷く。
    ctx.save();
    ctx.globalCompositeOperation = 'destination-over';
    ctx.fillStyle = '#000';
    ctx.fillRect(0, 0, w, h);
    ctx.restore();

    if (captureComments) {
      const snap = commentLayer?.renderSnapshot(w, h, t);
      if (snap) {
        ctx.save();
        ctx.globalAlpha = Math.max(0, Math.min(1, commentOpacity));
        ctx.drawImage(
          snap.canvas,
          snap.rect.left,
          snap.rect.top,
          snap.rect.width,
          snap.rect.height,
        );
        ctx.restore();
      }
    }

    if (!frame && !videoFallbackDrawn) {
      screenshotMsg = 'スクリーンショット取得に失敗しました';
      setTimeout(() => (screenshotMsg = null), 2500);
      return;
    }

    c.toBlob((blob) => {
      if (!blob) {
        screenshotMsg = 'スクリーンショット取得に失敗しました';
        setTimeout(() => (screenshotMsg = null), 2500);
        return;
      }
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.download = screenshotFileName(videoTitle, videoId, t);
      a.href = url;
      a.click();
      URL.revokeObjectURL(url);
      screenshotMsg = 'スクリーンショットを保存しました';
      setTimeout(() => (screenshotMsg = null), 2500);
    });
  }

  async function loadFreshSource(forceRefresh = false) {
    const inflight = hls;
    if (!inflight) return;
    let url = activeHlsUrl || hlsUrl;
    if (forceRefresh && refreshHlsUrl) {
      try {
        url = await refreshHlsUrl();
      } catch (e) {
        if (hls !== inflight) return;
        errorMessage = `HLS URL 再発行失敗: ${e}`;
        loadingMessage = null;
        cancelReattach();
        return;
      }
    }
    if (hls !== inflight) return;
    activeHlsUrl = url;
    inflight.loadSource(url);
  }

  function attachHls() {
    if (!video || !hlsUrl) return;
    detachHls();
    clearPendingVideoError();
    if (reconnectTimer) {
      clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
    errorMessage = null;
    loadingMessage = 'HLS を初期化中…';
    reissueAttempts = 0;
    mediaRecoveryAttempts = 0;
    networkRecoveryAttempts = 0;
    stallRecoveryAttempts = 0;
    consecutiveLoadedFrags = 0;
    if (Hls.isSupported()) {
      if (!hlsWorkerPath) disableSubtleCryptoOnce();
      hls = new Hls({
        enableWorker: true,
        workerPath: hlsWorkerPath,
        debug: false,
        loader: TauriHlsLoader,
        enableSoftwareAES: true,
        lowLatencyMode: false,
        maxBufferHole: 0.5,
        maxFragLookUpTolerance: 0.5,
        maxBufferLength: 30,
        maxMaxBufferLength: 300,
        highBufferWatchdogPeriod: 3,
        nudgeMaxRetry: 8,
        backBufferLength: 30,
        capLevelToPlayerSize: false,
        startLevel: -1,
        abrEwmaDefaultEstimate: 10_000_000,
        startFragPrefetch: true,
        manifestLoadingMaxRetry: 6,
        manifestLoadingRetryDelay: 500,
        manifestLoadingMaxRetryTimeout: 64_000,
        levelLoadingMaxRetry: 6,
        levelLoadingRetryDelay: 500,
        levelLoadingMaxRetryTimeout: 64_000,
        fragLoadingMaxRetry: 8,
        fragLoadingRetryDelay: 500,
        fragLoadingMaxRetryTimeout: 64_000,
      });
      hls.attachMedia(video);
      hls.on(Hls.Events.MEDIA_ATTACHED, () => {
        loadingMessage = 'プレイリストを取得中…';
        void loadFreshSource(false);
      });
      hls.on(Hls.Events.MANIFEST_PARSED, () => {
        loadingMessage = null;
        reissueAttempts = 0;
        mediaRecoveryAttempts = 0;
        networkRecoveryAttempts = 0;
        reattachFailed = false;
        if (!hls) return;
        hlsLevels = hls.levels ?? [];

        let targetIdx = -1;
        if (desiredHeight != null && hls.levels) {
          targetIdx = hls.levels.findIndex((l) => l.height === desiredHeight);
        }
        if (targetIdx < 0 && initialQualityLabel && hls.levels) {
          targetIdx = hls.levels.findIndex(
            (l) =>
              l.height?.toString() === initialQualityLabel?.replace('p', '') ||
              l.name === initialQualityLabel,
          );
        }
        if (targetIdx < 0 && hls.levels && hls.levels.length > 0) {
          targetIdx = pickBestLevelIndex(hls.levels);
        }
        if (targetIdx >= 0) {
          hls.currentLevel = targetIdx;
          userPickedLevel = targetIdx;
          currentLevel = targetIdx;
        }
        console.log(
          '[Player] MANIFEST_PARSED levels=',
          hls.levels?.map((l, i) => `${i}:${l.height}p/${Math.round((l.bitrate ?? 0) / 1000)}kbps`),
          'locked=',
          targetIdx,
        );
      });
      hls.on(Hls.Events.LEVEL_SWITCHED, (_e, data) => {
        if (userPickedLevel >= 0 && data.level !== userPickedLevel && hls) {
          hls.currentLevel = userPickedLevel;
        } else {
          currentLevel = data.level;
        }
      });
      hls.on(Hls.Events.FRAG_LOADED, () => {
        consecutiveLoadedFrags += 1;
        if (consecutiveLoadedFrags >= RESET_AFTER_LOADED_FRAGS) {
          if (
            reissueAttempts > 0 ||
            networkRecoveryAttempts > 0 ||
            mediaRecoveryAttempts > 0 ||
            stallRecoveryAttempts > 0
          ) {
            reissueAttempts = 0;
            networkRecoveryAttempts = 0;
            mediaRecoveryAttempts = 0;
            stallRecoveryAttempts = 0;
            consecutiveLoadedFrags = 0;
          }
        }
        if (loadingMessage) loadingMessage = null;
      });
      hls.on(Hls.Events.ERROR, (_event, data) => {
        consecutiveLoadedFrags = 0;
        const detail = [data.type, data.details, data.reason, data.response?.text]
          .filter(Boolean)
          .join(' / ');

        if (!data.fatal && data.details === 'bufferStalledError') {
          if (stallRecoveryAttempts < MAX_RECOVERY_ATTEMPTS && hls && video) {
            stallRecoveryAttempts += 1;
            if (stallNudgeTimer) clearTimeout(stallNudgeTimer);
            stallNudgeTimer = setTimeout(() => {
              if (!hls || !video) return;
              try {
                hls.startLoad();
              } catch {
                /* */
              }
              try {
                video.currentTime = video.currentTime + 0.01;
              } catch {
                /* */
              }
            }, 200);
            showNonFatal(
              `バッファ停止 — 再開中 (${stallRecoveryAttempts}/${MAX_RECOVERY_ATTEMPTS})`,
            );
            return;
          }
        }

        if (!data.fatal && data.details === 'bufferSeekOverHole') {
          if (nonFatalCount < 2) showNonFatal(`HLS: ${detail}`);
          return;
        }

        if (!data.fatal) {
          if (!errorMessage) showNonFatal(`HLS: ${detail}`);
          return;
        }

        const responseText = typeof data.response?.text === 'string' ? data.response.text : '';
        const reasonText = typeof data.reason === 'string' ? data.reason : '';
        const looksLikeExpiry =
          (data.details === 'manifestLoadError' ||
            data.details === 'levelLoadError' ||
            data.details === 'fragLoadError') &&
          (data.response?.code === 403 ||
            responseText.includes('403') ||
            reasonText.includes('403'));
        if (looksLikeExpiry && refreshHlsUrl && reissueAttempts < MAX_HLS_REISSUE_RETRIES) {
          reissueAttempts += 1;
          loadingMessage = `URL 期限切れ — 再発行中 (${reissueAttempts}/${MAX_HLS_REISSUE_RETRIES})…`;
          void loadFreshSource(true);
          return;
        }

        switch (data.type) {
          case Hls.ErrorTypes.NETWORK_ERROR: {
            if (refreshHlsUrl && reissueAttempts < MAX_HLS_REISSUE_RETRIES) {
              reissueAttempts += 1;
              loadingMessage = `通信エラー — URL を再発行中 (${reissueAttempts}/${MAX_HLS_REISSUE_RETRIES})…`;
              void loadFreshSource(true);
              return;
            }
            if (networkRecoveryAttempts < MAX_RECOVERY_ATTEMPTS && hls) {
              networkRecoveryAttempts += 1;
              loadingMessage = `通信エラー — 再試行中 (${networkRecoveryAttempts}/${MAX_RECOVERY_ATTEMPTS})…`;
              const delay = 500 * Math.pow(2, networkRecoveryAttempts - 1);
              setTimeout(() => {
                try {
                  hls?.startLoad();
                } catch {
                  /* */
                }
              }, delay);
              return;
            }
            break;
          }
          case Hls.ErrorTypes.MEDIA_ERROR: {
            if (mediaRecoveryAttempts < MAX_RECOVERY_ATTEMPTS && hls) {
              mediaRecoveryAttempts += 1;
              loadingMessage = `デコードエラー — 復旧試行中 (${mediaRecoveryAttempts}/${MAX_RECOVERY_ATTEMPTS})…`;
              if (mediaRecoveryAttempts === 1) {
                hls.recoverMediaError();
              } else {
                hls.swapAudioCodec();
                hls.recoverMediaError();
              }
              return;
            }
            break;
          }
          default:
            break;
        }

        if (refreshHlsUrl && reissueAttempts < MAX_HLS_REISSUE_RETRIES + 1) {
          reissueAttempts += 1;
          loadingMessage = `致命的エラー — 完全再接続中 (${reissueAttempts})…`;
          if (reconnectTimer) clearTimeout(reconnectTimer);
          reconnectTimer = setTimeout(() => {
            reconnectTimer = null;
            attachHls();
          }, 300);
          return;
        }

        errorMessage = `HLS エラー: ${detail}`;
        loadingMessage = null;
        cancelReattach();
      });
    } else if (video.canPlayType('application/vnd.apple.mpegurl')) {
      video.src = hlsUrl;
      loadingMessage = null;
    } else {
      errorMessage = 'この WebView は HLS をサポートしていません';
      loadingMessage = null;
    }
  }

  function detachHls() {
    if (hls) {
      hls.destroy();
      hls = null;
    }
  }

  let hlsUrlPrev = '';
  let localSrcPrev = '';
  $effect(() => {
    const v = video;
    if (!v) return;
    if (localSrc) {
      detachHls();
      if (localSrc !== localSrcPrev) {
        localSrcPrev = localSrc;
        v.src = localSrc;
        loadingMessage = null;
        errorMessage = null;
        clearPendingVideoError();
      }
      return;
    }
    const url = hlsUrl;
    if (!url) return;
    if (url === hlsUrlPrev && hls) return;
    desiredHeight = null;
    restoreAfterReattach = null;
    suppressPlayEventOnce = false;
    pendingSeek = null;
    restoreSeeking = false;
    if (restoreSeekTimer) {
      clearTimeout(restoreSeekTimer);
      restoreSeekTimer = null;
    }
    isSeeking = false;
    if (seekUnhideTimer) {
      clearTimeout(seekUnhideTimer);
      seekUnhideTimer = null;
    }
    activeHlsUrl = '';
    reattaching = false;
    playbackStarted = false;
    userPaused = false;
    initialized = false;
    reattachFailed = false;
    hlsLevels = [];
    currentLevel = -1;
    hlsUrlPrev = url;
    attachHls();
  });

  onDestroy(() => {
    detachHls();
    if (nonFatalTimer) clearTimeout(nonFatalTimer);
    if (hideTimer) clearTimeout(hideTimer);
    if (stallNudgeTimer) clearTimeout(stallNudgeTimer);
    if (seekUnhideTimer) clearTimeout(seekUnhideTimer);
    if (restoreSeekTimer) clearTimeout(restoreSeekTimer);
    if (reconnectTimer) clearTimeout(reconnectTimer);
    clearPendingVideoError();
  });

  function cancelReattach() {
    const emitPause = restoreAfterReattach?.silentPlay === true;
    const pausePos = currentLogicalTime();
    reattaching = false;
    restoreAfterReattach = null;
    suppressPlayEventOnce = false;
    reattachFailed = true;
    restoreSeeking = false;
    if (restoreSeekTimer) {
      clearTimeout(restoreSeekTimer);
      restoreSeekTimer = null;
    }
    isSeeking = false;
    if (seekUnhideTimer) {
      clearTimeout(seekUnhideTimer);
      seekUnhideTimer = null;
    }
    if (video) paused = video.paused;
    if (emitPause) pluginBus.emit('player:pause', { videoId, currentTime: pausePos });
  }

  function setReattachPlayIntent(playing: boolean) {
    if (!restoreAfterReattach) return;
    const wasPlay = restoreAfterReattach.play;
    restoreAfterReattach.play = playing;
    restoreAfterReattach.silentPlay = false;
    paused = !playing;
    if (!playing && wasPlay) {
      pluginBus.emit('player:pause', { videoId, currentTime: currentLogicalTime() });
    }
  }
  function togglePlay() {
    if (!video) return;
    if (reattaching && restoreAfterReattach) {
      const next = !restoreAfterReattach.play;
      userPaused = !next;
      setReattachPlayIntent(next);
      return;
    }
    if (video.paused) {
      userPaused = false;
      void video.play().catch(() => undefined);
    } else {
      userPaused = true;
      video.pause();
    }
  }
  function effectiveDuration(): number {
    const vd = video?.duration ?? NaN;
    if (Number.isFinite(vd) && vd > 0) return vd;
    if (duration > 0) return duration;
    return Infinity;
  }

  function applyPendingSeek() {
    if (!video || pendingSeek == null) return;
    const t = pendingSeek;
    pendingSeek = null;
    seekTo(t);
  }

  function currentLogicalTime(): number {
    if (reattaching || reattachFailed) return pendingSeek ?? currentTime;
    return video?.currentTime ?? currentTime;
  }
  function publishLogicalTime(t: number) {
    currentTime = t;
    onTime?.(t);
    pluginBus.emit('player:time', { videoId, currentTime: t });
  }
  function onReattachSeek(pos: number) {
    publishLogicalTime(pos);
    if (pos === 0) {
      restoreSeeking = false;
      if (restoreSeekTimer) {
        clearTimeout(restoreSeekTimer);
        restoreSeekTimer = null;
      }
    }
  }
  function seekDelta(delta: number) {
    if (!video) return;
    seekTo(currentLogicalTime() + delta);
  }
  function seekTo(t: number) {
    if (!video) return;
    if (!Number.isFinite(t)) return;
    if (video.readyState < 1) {
      let queued = Math.max(0, t);
      if (duration > 0) queued = Math.min(queued, duration - 0.05);
      pendingSeek = queued;
      if (reattaching) onReattachSeek(pendingSeek);
      return;
    }
    let target = Math.max(0, t);
    const d = video.duration;
    if (Number.isFinite(d) && d > 0) {
      target = Math.min(target, d - 0.05);
    }
    const isBackward = target < video.currentTime;
    const fast = (video as HTMLVideoElement & { fastSeek?: (t: number) => void }).fastSeek;
    try {
      if (isBackward && typeof fast === 'function') {
        fast.call(video, target);
      } else {
        video.currentTime = target;
      }
    } catch (e) {
      console.error('[Player] seekTo failed, falling back', e, 'target=', target);
      try {
        video.currentTime = target;
      } catch (e2) {
        console.error('[Player] currentTime fallback also failed', e2);
      }
    }
    if (reattaching) onReattachSeek(target);
  }
  function jumpToFraction(frac: number) {
    if (!video) return;
    const d = effectiveDuration();
    if (!Number.isFinite(d) || d <= 0) return;
    seekTo(d * frac);
  }
  function setVolume(v: number) {
    if (!video) return;
    const next = Math.max(0, Math.min(1, v));
    video.volume = next;
    if (next > 0 && video.muted) video.muted = false;
    saveVolume(video.volume);
    saveMuted(video.muted);
  }
  function toggleMute() {
    if (!video) return;
    video.muted = !video.muted;
    saveVolume(video.volume);
    saveMuted(video.muted);
  }
  function setRate(r: number) {
    if (!video) return;
    if (reattaching && restoreAfterReattach) {
      restoreAfterReattach.rate = r;
      restoreAfterReattach.rateExplicit = true;
      playbackRate = r;
      return;
    }
    video.playbackRate = r;
  }
  function toggleComments() {
    commentsEnabled = !commentsEnabled;
  }
  function setQuality(levelIndex: number) {
    if (!hls || !video) return;
    const levels = hlsLevels;
    if (levelIndex < 0 || levelIndex >= levels.length) return;
    if (levelIndex === currentLevel && !reattachFailed) return;
    const curHeight = currentLevel >= 0 ? levels[currentLevel]?.height : undefined;
    const nextHeight = levels[levelIndex]?.height;
    if (curHeight != null && curHeight === nextHeight && !reattachFailed) {
      userPickedLevel = levelIndex;
      currentLevel = levelIndex;
      return;
    }
    userPickedLevel = levelIndex;
    desiredHeight = levels[levelIndex]?.height ?? null;
    currentLevel = levelIndex;
    if (!reattaching) {
      reattaching = true;
      const pos = pendingSeek ?? (video.ended ? 0 : video.currentTime);
      if (initialized || pos > 0) {
        pendingSeek = pos;
        if (pendingSeek > 0) {
          restoreSeeking = true;
          if (restoreSeekTimer) clearTimeout(restoreSeekTimer);
          restoreSeekTimer = setTimeout(() => {
            restoreSeeking = false;
            restoreSeekTimer = null;
          }, 5000);
        }
      }
      const autoplayIntent = getBool('playback.autoplay') || forceAutoplay;
      const shouldPlay = !video.paused || (!playbackStarted && autoplayIntent && !userPaused);
      restoreAfterReattach = {
        play: shouldPlay,
        rate: video.playbackRate,
        silentPlay: playbackStarted && !video.paused,
      };
      paused = !shouldPlay;
    } else if (initialized) {
      const pos = currentLogicalTime();
      if (Number.isFinite(pos) && pos > 0) pendingSeek = pos;
    }
    attachHls();
  }
  function setCommentOpacity(o: number) {
    commentOpacity = o;
  }
  function setAbIn() {
    if (!video) return;
    abLoop = { ...abLoop, in: currentLogicalTime() };
  }
  function setAbOut() {
    if (!video) return;
    abLoop = { ...abLoop, out: currentLogicalTime() };
  }
  function toggleAbLoop() {
    if (abLoop.in == null || abLoop.out == null) return;
    abLoop = { ...abLoop, enabled: !abLoop.enabled };
  }
  function clearAb() {
    abLoop = { in: null, out: null, enabled: false };
  }
  function frameStep(forward: boolean) {
    if (!video) return;
    userPaused = true;
    const step = forward ? 1 / 30 : -1 / 30;
    if (reattaching && restoreAfterReattach) {
      setReattachPlayIntent(false);
      seekTo(currentLogicalTime() + step);
      return;
    }
    if (!video.paused) video.pause();
    video.currentTime += step;
  }

  type FullscreenDocument = Document & {
    webkitFullscreenElement?: Element | null;
    webkitExitFullscreen?: () => Promise<void> | void;
  };
  type FullscreenElement = HTMLElement & {
    webkitRequestFullscreen?: () => Promise<void> | void;
  };
  function getFullscreenEl(): Element | null {
    const d = document as FullscreenDocument;
    return d.fullscreenElement ?? d.webkitFullscreenElement ?? null;
  }
  function exitFullscreen() {
    const d = document as FullscreenDocument;
    if (d.exitFullscreen) void d.exitFullscreen();
    else if (d.webkitExitFullscreen) void d.webkitExitFullscreen();
  }
  function requestFullscreen(el: HTMLElement) {
    const e = el as FullscreenElement;
    if (e.requestFullscreen) void e.requestFullscreen();
    else if (e.webkitRequestFullscreen) void e.webkitRequestFullscreen();
  }
  function toggleFullscreen() {
    if (!stage) return;
    if (getFullscreenEl()) exitFullscreen();
    else requestFullscreen(stage);
  }
  function onFullscreenChange() {
    isFullscreen = getFullscreenEl() === stage;
    showControls();
  }

  function onEnded() {
    if (!video) return;
    if (loop) {
      video.currentTime = 0;
      void video.play().catch(() => undefined);
    } else {
      paused = true;
      showControls();
      onEndedExternal?.();
      pluginBus.emit('player:ended', { videoId });
    }
  }

  function onTimeUpdate() {
    if (!video) return;
    if (reattaching) return;
    if (pendingVideoErrorTimer && video.currentTime > 0) {
      clearPendingVideoError();
    }
    const now = performance.now();
    if (now - lastTimeUpdateTs < 200) return;
    lastTimeUpdateTs = now;
    currentTime = video.currentTime;
    onTime?.(video.currentTime);
    pluginBus.emit('player:time', { videoId, currentTime: video.currentTime });
    maybeCorrectDrift();
    if (
      abLoop.enabled &&
      abLoop.in != null &&
      abLoop.out != null &&
      abLoop.out > abLoop.in &&
      video.currentTime >= abLoop.out
    ) {
      video.currentTime = abLoop.in;
    }
  }
  let resumeApplied = false;

  function onDurationChange() {
    if (!video) return;
    if (Number.isFinite(video.duration) && video.duration > 0) {
      duration = video.duration;
    } else if (!reattaching) {
      duration = 0;
    }
    if (!resumeApplied && resumePosition > 0 && duration > 0) {
      resumeApplied = true;
      if (resumePosition < duration - 1) {
        video.currentTime = resumePosition;
        if (reattaching) publishLogicalTime(resumePosition);
      }
    }
    applyPendingSeek();
  }
  function applyDefaultRate() {
    if (!video) return;
    const defaultRate = getNum('playback.default_rate');
    if (Number.isFinite(defaultRate) && defaultRate > 0) {
      video.playbackRate = defaultRate;
    }
  }
  function applyAudioDefaults() {
    if (!video) return;
    const savedVol = readSavedVolume();
    if (savedVol != null) {
      video.volume = savedVol;
    } else {
      const defaultVol = getNum('playback.default_volume');
      if (Number.isFinite(defaultVol)) {
        video.volume = Math.max(0, Math.min(1, defaultVol));
      }
    }
    if (readSavedMuted()) video.muted = true;
    initialized = true;
  }
  function onLoadedMetadata() {
    applyPendingSeek();
    if (!video) return;
    if (restoreAfterReattach) {
      const { play, rate, rateExplicit, silentPlay } = restoreAfterReattach;
      restoreAfterReattach = null;
      reattaching = false;
      if (!initialized) {
        applyAudioDefaults();
        if (rateExplicit && Number.isFinite(rate) && rate > 0) {
          video.playbackRate = rate;
        } else {
          applyDefaultRate();
        }
      } else if (Number.isFinite(rate) && rate > 0) {
        video.playbackRate = rate;
      }
      paused = !play;
      if (play) {
        suppressPlayEventOnce = silentPlay === true;
        const inst = hls;
        void video.play().catch(() => {
          if (hls !== inst) return;
          suppressPlayEventOnce = false;
          paused = video?.paused ?? true;
        });
      }
      return;
    }
    applyDefaultRate();
    if (initialMuted) {
      video.volume = 0;
      initialized = true;
      void video.play().catch(() => undefined);
    } else {
      applyAudioDefaults();
      const autoplay = getBool('playback.autoplay');
      if (autoplay || forceAutoplay) {
        void video.play().catch(() => undefined);
      }
    }
  }
  let audioHandoffSignaled = false;
  function onPlaying() {
    if (initialMuted && !audioHandoffSignaled) {
      audioHandoffSignaled = true;
      onReadyForAudio?.();
    }
    playbackStarted = true;
    if (suppressPlayEventOnce) {
      suppressPlayEventOnce = false;
      return;
    }
    onPlaybackStart?.();
    if (video) {
      pluginBus.emit('player:play', { videoId, currentTime: video.currentTime });
    }
  }
  function onPlayState() {
    if (!video) return;
    if (reattaching) {
      syncAudioPlayState();
      return;
    }
    paused = video.paused;
    if (video.paused) {
      showControls();
      suppressPlayEventOnce = false;
      if (!video.ended) {
        pluginBus.emit('player:pause', { videoId, currentTime: video.currentTime });
        onPause?.(video.currentTime);
      }
    }
    syncAudioPlayState();
    if (!video.paused) {
      clearPendingVideoError();
      if (errorMessage && video.readyState >= 2) errorMessage = null;
    }
  }
  function onVolumeChange() {
    if (!video) return;
    volume = video.volume;
    muted = video.muted;
    syncAudioVolume();
  }
  function onSeeking() {
    if (maskWhileSeeking) isSeeking = true;
    if (seekUnhideTimer) clearTimeout(seekUnhideTimer);
    syncAudioSeek();
  }
  function onSeeked() {
    if (restoreSeeking) {
      restoreSeeking = false;
      if (restoreSeekTimer) {
        clearTimeout(restoreSeekTimer);
        restoreSeekTimer = null;
      }
    }
    syncAudioSeek();
    syncAudioPlayState();
    if (seekUnhideTimer) clearTimeout(seekUnhideTimer);
    seekUnhideTimer = setTimeout(() => {
      isSeeking = false;
      seekUnhideTimer = null;
    }, 60);
  }
  function onRateChange() {
    if (!video) return;
    playbackRate = video.playbackRate;
    if (audioEl) audioEl.playbackRate = video.playbackRate;
  }

  const AUDIO_DRIFT_THRESHOLD = 0.12;
  let lastDriftCorrection = 0;

  $effect(() => {
    if (!audioEl) return;
    if (localAudioSrc) {
      audioEl.src = localAudioSrc;
      audioEl.preload = 'auto';
    } else {
      audioEl.removeAttribute('src');
    }
  });

  function syncAudioPlayState() {
    if (!video || !audioEl || !localAudioSrc) return;
    if (video.paused !== audioEl.paused) {
      if (video.paused) audioEl.pause();
      else void audioEl.play().catch(() => undefined);
    }
  }

  function syncAudioSeek() {
    if (!video || !audioEl || !localAudioSrc) return;
    audioEl.currentTime = video.currentTime;
  }

  function maybeCorrectDrift() {
    if (!video || !audioEl || !localAudioSrc) return;
    const now = performance.now();
    if (now - lastDriftCorrection < 500) return;
    if (video.paused) return;
    const drift = Math.abs(video.currentTime - audioEl.currentTime);
    if (drift > AUDIO_DRIFT_THRESHOLD) {
      audioEl.currentTime = video.currentTime;
      lastDriftCorrection = now;
    }
  }

  function syncAudioVolume() {
    if (!video || !audioEl) return;
    audioEl.volume = video.volume;
    audioEl.muted = video.muted;
  }

  onMount(() => {
    document.addEventListener('webkitfullscreenchange', onFullscreenChange);
    const PLAYER_BUS_OWNER = compact ? '__host_player_compact__' : '__host_player_main__';
    const offControl = pluginBus.on(PLAYER_BUS_OWNER, 'plugin:player:control', (payload) => {
      if (compact) return;
      const p = payload as { kind?: string; value?: number | null } | null;
      if (!p || typeof p.kind !== 'string') return;
      try {
        switch (p.kind) {
          case 'play':
            play();
            return;
          case 'pause':
            pause();
            return;
          case 'toggle':
            togglePlay();
            return;
          case 'seek':
            if (typeof p.value === 'number' && Number.isFinite(p.value)) {
              seekTo(p.value);
            }
            return;
          case 'setRate':
            if (typeof p.value === 'number' && Number.isFinite(p.value)) {
              setRate(Math.max(0.25, Math.min(4, p.value)));
            }
            return;
          case 'setVolume':
            if (typeof p.value === 'number' && Number.isFinite(p.value)) {
              setVolume(Math.max(0, Math.min(1, p.value)));
            }
            return;
          case 'toggleMute':
            toggleMute();
            return;
        }
      } catch (e) {
        console.error('[plugin] player.command handler failed:', e);
      }
    });
    return () => {
      document.removeEventListener('webkitfullscreenchange', onFullscreenChange);
      offControl();
      if (!compact) clearPlayerState();
    };
  });

  $effect(() => {
    if (compact) return;
    updatePlayerState({
      videoId: videoId ?? null,
      currentTime,
      duration,
      paused,
      volume,
      muted,
      playbackRate,
    });
  });

  $effect(() => {
    if (compact) return;
    const pluginKeys: Record<string, () => void> = {};
    for (const a of pluginPlayerActions()) {
      if (a.key) pluginKeys[a.key] = () => void a.handler();
    }
    const actions: PlayerActions = {
      togglePlay,
      seekDelta,
      jumpToFraction,
      toggleComments,
      toggleFullscreen,
      toggleMute,
      setAbIn,
      setAbOut,
      toggleAbLoop,
      volumeDelta: (d) => setVolume((video?.volume ?? volume) + d),
      frameStep,
      togglePip: onTogglePip ? () => onTogglePip?.() : undefined,
      pluginKeys: Object.keys(pluginKeys).length > 0 ? pluginKeys : undefined,
    };
    const unbindShortcuts = bindShortcuts(window, actions);
    return () => {
      unbindShortcuts();
    };
  });

  export function getVideo(): HTMLVideoElement | null {
    return video;
  }
  export function seek(t: number) {
    seekTo(t);
  }
  export function play() {
    if (!video) return;
    userPaused = false;
    if (reattaching && restoreAfterReattach) {
      setReattachPlayIntent(true);
      return;
    }
    void video.play().catch(() => undefined);
  }
  export function pause() {
    if (!video) return;
    userPaused = true;
    if (reattaching && restoreAfterReattach) {
      setReattachPlayIntent(false);
      return;
    }
    video.pause();
  }
  export function isPaused(): boolean {
    if (reattaching) return paused;
    return video?.paused ?? paused;
  }
  export function getCurrentTime(): number {
    return currentLogicalTime();
  }
</script>

<svelte:window onfullscreenchange={onFullscreenChange} />

{#if errorMessage}
  <div class="fatal-error">
    <div>{errorMessage}</div>
    {#if errorMessage.includes('decode') || errorMessage.includes('DECODE') || errorMessage.includes('SRC_NOT_SUPPORTED')}
      <div class="fatal-tip">
        💡 ストリーミング再生でデコード失敗するケースは、niconico の最新コーデック (AV1 等) を
        WebView の GStreamer が食えてないことが多いです。
        <strong>ダウンロードしてローカル再生</strong>すると yt-dlp + ffmpeg が H.264/AAC
        に変換して保存するので、ほぼ解決します。
      </div>
    {/if}
  </div>
{/if}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="player"
  class:short
  class:fullscreen={isFullscreen}
  bind:this={stage}
  tabindex="-1"
  onmousemove={showControls}
>
  {#if isSeeking}
    <div class="seek-mask" aria-hidden="true"></div>
  {/if}
  <video
    bind:this={video}
    crossorigin="anonymous"
    style:visibility={isSeeking ? 'hidden' : 'visible'}
    onplay={onPlayState}
    onpause={onPlayState}
    onplaying={onPlaying}
    onended={onEnded}
    ontimeupdate={onTimeUpdate}
    ondurationchange={onDurationChange}
    onloadedmetadata={onLoadedMetadata}
    onvolumechange={onVolumeChange}
    onratechange={onRateChange}
    onseeking={onSeeking}
    onseeked={onSeeked}
    onerror={() => {
      const code = video?.error?.code ?? 0;
      const codeMap: Record<number, string> = {
        1: 'MEDIA_ERR_ABORTED',
        2: 'MEDIA_ERR_NETWORK',
        3: 'MEDIA_ERR_DECODE',
        4: 'MEDIA_ERR_SRC_NOT_SUPPORTED',
      };
      const detail = video?.error?.message || codeMap[code] || `code ${code}`;

      if (code === 3) {
        console.debug(
          '[Player] <video> decode error (likely transient):',
          detail,
          'src=',
          video?.currentSrc,
        );
      } else {
        console.warn('[Player] <video> error:', detail, 'src=', video?.currentSrc);
      }

      if (code === 4) {
        errorMessage = `動画再生エラー: ${detail}`;
        cancelReattach();
        return;
      }
      clearPendingVideoError();
      pendingVideoErrorTimer = setTimeout(() => {
        pendingVideoErrorTimer = null;
        const recovered =
          !!video && (!video.paused || (video.currentTime > 0 && video.readyState >= 2));
        if (recovered) return;
        errorMessage = `動画再生エラー: ${detail}`;
        cancelReattach();
      }, 3000);
    }}
    preload="auto"
  ></video>
  {#if localAudioSrc}
    <audio
      bind:this={audioEl}
      preload="auto"
      onerror={() => {
        const code = audioEl?.error?.code ?? 0;

        console.error('[Player] <audio> error: code', code, 'src=', audioEl?.currentSrc);
      }}
      style="display:none"
    ></audio>
  {/if}
  {#key localSrc || hlsUrl}
    <CommentLayer
      bind:this={commentLayer}
      {video}
      {comments}
      enabled={commentsEnabled}
      opacity={commentOpacity}
      freeze={reattaching || restoreSeeking}
    />
  {/key}
  {#if loadingMessage}
    <div class="loading">{loadingMessage}</div>
  {/if}
  {#if !compact}
    <div class="controls-wrap" class:visible={controlsVisible}>
      <ControlBar
        {video}
        {paused}
        {currentTime}
        {duration}
        {volume}
        {muted}
        {playbackRate}
        {commentsEnabled}
        {commentOpacity}
        {abLoop}
        {hlsLevels}
        {currentLevel}
        {loop}
        {pipActive}
        showPip={!!onTogglePip}
        onTogglePlay={togglePlay}
        onSeek={seekTo}
        onVolume={setVolume}
        onToggleMute={toggleMute}
        onRate={setRate}
        onToggleComments={toggleComments}
        onCommentOpacity={setCommentOpacity}
        onSetAbIn={setAbIn}
        onSetAbOut={setAbOut}
        onToggleAb={toggleAbLoop}
        onClearAb={clearAb}
        onScreenshot={takeScreenshot}
        onToggleLoop={() => {
          const next = !loop;
          onLoopChange?.(next);
        }}
        onFullscreen={toggleFullscreen}
        onQuality={setQuality}
        onTogglePip={() => onTogglePip?.()}
        pluginActions={pluginPlayerActions()}
        {storyboard}
        fullscreen={isFullscreen}
      />
    </div>
  {/if}
  {#if screenshotMsg}
    <div class="screenshot-toast">{screenshotMsg}</div>
  {/if}
</div>

<style>
  .player {
    position: relative;
    background: var(--theme-bg);
    border-radius: 8px;
    overflow: hidden;
    outline: none;
  }

  .seek-mask {
    position: absolute;
    inset: 0;
    background: var(--theme-bg);
    z-index: 4;
    pointer-events: none;
  }

  .player.fullscreen {
    border-radius: 0;
  }

  .player :global(video) {
    display: block;
    width: 100%;
    aspect-ratio: 16 / 9;
    object-fit: contain;
    background: var(--theme-bg);
  }

  .player.short {
    max-width: calc(80vh * 9 / 16);
    width: calc(80vh * 9 / 16);
    margin: 0 auto;
  }

  @media (max-width: 480px) {
    .player.short {
      width: 100%;
      max-width: 100%;
    }
  }

  .player.short :global(video) {
    aspect-ratio: 9 / 16;
    max-height: 80vh;
    width: 100%;
  }

  .player.fullscreen :global(video) {
    width: 100%;
    height: 100%;
  }

  .loading {
    position: absolute;
    bottom: 12px;
    left: 12px;
    right: 12px;
    background: var(--theme-overlay-strong);
    color: var(--theme-on-overlay);
    padding: 8px 12px;
    border-radius: 6px;
    font-size: 13px;
    pointer-events: none;
    z-index: 5;
  }

  .controls-wrap {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    z-index: 20;
    opacity: 0;
    transition: opacity 0.25s ease;
    pointer-events: none;
  }

  .controls-wrap.visible {
    opacity: 1;
    pointer-events: auto;
  }
  :global(html[data-theme='niconico-classic']) .player {
    background: #ffffff;
    border-radius: 0;
  }
  :global(html[data-theme='niconico-classic']) .player:not(.short) :global(video) {
    aspect-ratio: 16 / 9;
    max-height: min(calc(100vh - 320px), 80vh);
    background: #000000;
  }
  :global(html[data-theme='niconico-classic']) .player.short :global(video) {
    background: #000000;
  }
  :global(html[data-theme='niconico-classic']) .controls-wrap {
    position: static;
    opacity: 1;
    pointer-events: auto;
    transition: none;
  }
  :global(html[data-theme='niconico-classic']) .player.fullscreen :global(video) {
    width: 100%;
    height: 100%;
    max-height: none;
    aspect-ratio: auto;
  }
  :global(html[data-theme='niconico-classic']) .player.fullscreen .controls-wrap {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
  }

  .fatal-error {
    background: var(--theme-danger-bg);
    border: 1px solid var(--theme-danger-border);
    color: var(--theme-danger-text);
    padding: 10px 12px;
    border-radius: 6px;
    font-size: 13px;
    margin-bottom: 8px;
    white-space: pre-wrap;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .fatal-tip {
    background: rgba(37, 99, 235, 0.15);
    border: 1px solid var(--theme-accent-border);
    color: var(--theme-accent-soft);
    padding: 8px 10px;
    border-radius: 4px;
    font-size: 12px;
    line-height: 1.6;
  }
  .screenshot-toast {
    position: absolute;
    top: 12px;
    left: 50%;
    transform: translateX(-50%);
    background: var(--theme-overlay-strong);
    color: var(--theme-on-overlay);
    padding: 6px 14px;
    border-radius: 6px;
    font-size: 13px;
    pointer-events: none;
    z-index: 30;
  }
</style>
