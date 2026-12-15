<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import type NiconiComments from '@xpadev-net/niconicomments';
  import type { IRenderer } from '@xpadev-net/niconicomments';
  import type { PlayerComment } from './types';
  import {
    buildConfigOverride,
    buildNiconiOptions,
    clampCommentScale,
    createCommentRenderer,
    createNiconiComments,
    parseCommentMode,
    parseRendererKind,
    toV1Threads,
    type V1Thread,
  } from './niconiComments';
  import { backingSize, computeCommentStage, type StageRect } from './commentStage';
  import { CommentClock } from './commentClock';
  import { getBool, getNum, getStr } from '$lib/stores/settings.svelte';

  type Props = {
    video: HTMLVideoElement | null;
    comments: PlayerComment[];
    enabled: boolean;
    opacity: number;
    freeze?: boolean;
  };

  let { video, comments, enabled, opacity, freeze = false }: Props = $props();

  /** 縦長 (ショート) 動画ではステージを縦に合わせるぶん、文字を少し小さくする。 */
  const PORTRAIT_SCALE = 0.85;

  type Layer = {
    canvas: HTMLCanvasElement;
    renderer: IRenderer;
    nc: NiconiComments;
    portrait: boolean;
  };

  let host: HTMLDivElement | null = $state(null);
  let layer: Layer | null = null;
  let stage: StageRect | null = null;
  let backing = { width: 0, height: 0 };
  let threads: V1Thread[] = [];
  let threadsKey = '';
  let optionsKey = '';
  let needsRebuild = false;
  let dirty = true;
  let drawn = false;
  let lastVpos = NaN;
  let rafId = 0;
  const clock = new CommentClock();

  const mode = $derived(parseCommentMode(getStr('comment.mode')));
  const keepCA = $derived(getBool('comment.keep_ca'));
  const userScale = $derived(clampCommentScale(getNum('comment.scale')));
  const rendererKind = $derived(parseRendererKind(getStr('comment.renderer')));

  function commentsKey(cs: PlayerComment[]): string {
    let h = 0x811c9dc5;
    for (const c of cs) {
      const id = String(c.id);
      for (let i = 0; i < id.length; i++) {
        h ^= id.charCodeAt(i);
        h = Math.imul(h, 0x01000193);
      }
      h ^= 0x2c;
      h = Math.imul(h, 0x01000193);
    }
    return `${cs.length}:${(h >>> 0).toString(16)}`;
  }

  function optionsFor(portrait: boolean) {
    return buildNiconiOptions({
      mode,
      scale: userScale * (portrait ? PORTRAIT_SCALE : 1),
      keepCA,
      config: buildConfigOverride(),
    });
  }

  function placeCanvas(canvas: HTMLCanvasElement, st: StageRect) {
    canvas.style.left = `${st.left}px`;
    canvas.style.top = `${st.top}px`;
    canvas.style.width = `${st.width}px`;
    canvas.style.height = `${st.height}px`;
  }

  function disposeLayer(l: Layer) {
    try {
      l.nc.destroy();
    } catch (e) {
      console.warn('[CommentLayer] destroy failed', e);
    }
    l.canvas.remove();
  }

  function teardown() {
    if (layer) disposeLayer(layer);
    layer = null;
    drawn = false;
    lastVpos = NaN;
  }

  function rebuild() {
    needsRebuild = false;
    const st = stage;
    if (!host || !st || threads.length === 0) {
      teardown();
      return;
    }
    const size = backingSize(st, window.devicePixelRatio);
    const canvas = document.createElement('canvas');
    canvas.width = size.width;
    canvas.height = size.height;
    let renderer: IRenderer;
    let nc: NiconiComments;
    try {
      renderer = createCommentRenderer(canvas, rendererKind);
    } catch (e) {
      console.error('[CommentLayer] renderer init failed', e);
      teardown();
      return;
    }
    try {
      nc = createNiconiComments(renderer, threads, optionsFor(st.portrait));
    } catch (e) {
      console.error('[CommentLayer] niconicomments init failed', e);
      try {
        renderer.destroy();
      } catch {
        /* ignore */
      }
      teardown();
      return;
    }
    const el = renderer.canvas;
    placeCanvas(el, st);
    const prev = layer;
    layer = { canvas: el, renderer, nc, portrait: st.portrait };
    backing = size;
    // host はテンプレート上は空の div で、中の canvas はこのコンポーネントだけが出し入れする
    // eslint-disable-next-line svelte/no-dom-manipulating
    host.appendChild(el);
    dirty = true;
    drawn = false;
    // 古い canvas は新しい方を描いてから外す (差し替えの瞬間に空白を見せない)
    drawFrame(performance.now());
    if (prev) disposeLayer(prev);
  }

  function measure() {
    if (!video) return;
    const st = computeCommentStage(video.clientWidth, video.clientHeight);
    stage = st;
    if (!st) return;
    if (!layer) {
      if (threads.length > 0) needsRebuild = true;
      return;
    }
    if (layer.portrait !== st.portrait) {
      needsRebuild = true;
      return;
    }
    placeCanvas(layer.canvas, st);
    const size = backingSize(st, window.devicePixelRatio);
    if (size.width === backing.width && size.height === backing.height) return;
    backing = size;
    // 0.5 は renderer.setSize() を検知してスケールと表示範囲を合わせ直す。
    // NiconiComments は作り直さない (全コメントの再計測で数百 ms 固まるのを避ける)。
    layer.renderer.setSize(size.width, size.height);
    dirty = true;
    drawFrame(performance.now());
  }

  function drawFrame(now: number) {
    const l = layer;
    if (!l || !video) return;
    if (!enabled) {
      if (drawn) {
        try {
          l.nc.clear();
        } catch {
          /* ignore */
        }
        drawn = false;
        lastVpos = NaN;
      }
      clock.reset();
      return;
    }
    let vpos: number;
    if (freeze) {
      // 画質切り替えの再アタッチ / 復元シーク中は currentTime が 0 へ落ちたり seeking になる。
      // 最後に描いた時刻を保ち、サイズ変更などで描き直す時もその時刻を使う。
      if (!dirty || !Number.isFinite(lastVpos)) return;
      vpos = lastVpos;
    } else {
      const playing = !video.paused && !video.ended && !video.seeking && video.readyState >= 3;
      const t = clock.sample(video.currentTime, now, playing, video.playbackRate);
      if (!Number.isFinite(t)) return;
      vpos = t * 100;
    }
    if (!dirty && vpos === lastVpos) return;
    try {
      l.nc.drawCanvas(vpos, dirty);
    } catch (e) {
      console.warn('[CommentLayer] drawCanvas failed', e);
    }
    lastVpos = vpos;
    dirty = false;
    drawn = true;
  }

  function frame(now: number) {
    rafId = requestAnimationFrame(frame);
    if (needsRebuild) rebuild();
    drawFrame(now);
  }

  /**
   * スクリーンショット用に、指定サイズのフレームへ重ねるコメントを描く。
   * 表示中の canvas は解像度が画面依存で WebGL だと読み出せないこともあるため、
   * 同じ入力・オプションの Canvas 2D インスタンスを一時的に作って描画する。
   */
  export function renderSnapshot(
    width: number,
    height: number,
    timeSec: number,
  ): { canvas: HTMLCanvasElement; rect: StageRect } | null {
    if (!enabled || threads.length === 0) return null;
    const st = computeCommentStage(width, height);
    if (!st) return null;
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(2, Math.round(st.width));
    canvas.height = Math.max(2, Math.round(st.height));
    let nc: NiconiComments | null = null;
    try {
      const renderer = createCommentRenderer(canvas, 'canvas2d');
      nc = createNiconiComments(renderer, threads, optionsFor(st.portrait));
      nc.drawCanvas(timeSec * 100, true);
      return { canvas, rect: st };
    } catch (e) {
      console.warn('[CommentLayer] snapshot render failed', e);
      return null;
    } finally {
      try {
        nc?.destroy();
      } catch {
        /* ignore */
      }
    }
  }

  let dprQuery: MediaQueryList | null = null;
  function watchDpr() {
    dprQuery?.removeEventListener('change', onDprChange);
    dprQuery = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
    dprQuery.addEventListener('change', onDprChange);
  }
  function onDprChange() {
    watchDpr();
    measure();
  }

  onMount(() => {
    watchDpr();
    rafId = requestAnimationFrame(frame);
  });

  onDestroy(() => {
    cancelAnimationFrame(rafId);
    dprQuery?.removeEventListener('change', onDprChange);
    teardown();
  });

  $effect(() => {
    const v = video;
    if (!v) return;
    untrack(() => measure());
    const ro = new ResizeObserver(() => measure());
    ro.observe(v);
    return () => ro.disconnect();
  });

  $effect(() => {
    const key = commentsKey(comments);
    const cs = comments;
    untrack(() => {
      if (key === threadsKey) return;
      threadsKey = key;
      threads = toV1Threads(cs);
      clock.reset();
      if (threads.length === 0) teardown();
      else needsRebuild = true;
    });
  });

  $effect(() => {
    const key = `${mode}|${keepCA}|${userScale}|${rendererKind}`;
    untrack(() => {
      if (key === optionsKey) return;
      const first = optionsKey === '';
      optionsKey = key;
      if (!first && threads.length > 0) needsRebuild = true;
    });
  });

  $effect(() => {
    void enabled;
    void freeze;
    untrack(() => {
      dirty = true;
    });
  });
</script>

<div class="layer-wrap" bind:this={host} style:opacity={enabled ? opacity : 0}></div>

<style>
  .layer-wrap {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
    transition: opacity 0.15s linear;
  }
  .layer-wrap :global(canvas) {
    position: absolute;
    pointer-events: none;
  }
</style>
