<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import NiconiComments from '@xpadev-net/niconicomments';
  import type { PlayerComment } from './types';
  import { burnInExport } from '$lib/burnin/exportState.svelte';
  import { buildConfigOverride, rawPostedAt, toV1Threads } from './niconiComments';

  type Props = {
    video: HTMLVideoElement | null;
    comments: PlayerComment[];
    enabled: boolean;
    opacity: number;
    freeze?: boolean;
  };

  let { video, comments, enabled, opacity, freeze = false }: Props = $props();

  let canvas: HTMLCanvasElement | null = $state(null);
  let nc: NiconiComments | null = null;
  let rafId = 0;
  let lastVpos = -1;
  let prevFingerprint = '';

  let cacheElW = 0;
  let cacheElH = 0;
  let ncCanvasW = 0;
  let ncCanvasH = 0;

  let resizeObserver: ResizeObserver | null = null;

  let portrait = $state(false);

  function fingerprint(cs: PlayerComment[]): string {
    if (cs.length === 0) return '';
    return `${cs.length}:${cs[0].id}:${cs[cs.length - 1].id}`;
  }

  function destroyNc() {
    if (!nc) return;
    try {
      (nc as unknown as { destroy?: () => void }).destroy?.();
    } catch {
      /* */
    }
    try {
      nc.clear?.();
    } catch {
      /* */
    }
    nc = null;
    forceClearCanvas();
    lastVpos = -1;
  }

  function forceClearCanvas() {
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    ctx?.clearRect(0, 0, canvas.width, canvas.height);
  }

  type SizeResult = {
    valid: boolean;
    changed: boolean;
  };

  function sizeCanvas(): SizeResult {
    if (!canvas || !video) return { valid: false, changed: false };
    const dw = video.clientWidth;
    const dh = video.clientHeight;
    if (dw === 0 || dh === 0) return { valid: false, changed: false };
    if (dw === cacheElW && dh === cacheElH) return { valid: true, changed: false };
    cacheElW = dw;
    cacheElH = dh;
    portrait = dh > dw;

    const dpr = Math.max(
      1,
      Math.min(2, (typeof window !== 'undefined' && window.devicePixelRatio) || 1),
    );

    let pw: number;
    let ph: number;

    if (portrait) {
      const baseH = dh * dpr;
      const baseW = baseH * (16 / 9);
      const s = Math.min(1, 1920 / baseW, 1080 / baseH);
      pw = Math.max(2, Math.round(baseW * s));
      ph = Math.max(2, Math.round(baseH * s));
    } else {
      const wantW = dw * dpr;
      const wantH = dh * dpr;
      const scale = Math.min(1, 1920 / wantW, 1080 / wantH);
      pw = Math.max(2, Math.round(wantW * scale));
      ph = Math.max(2, Math.round(wantH * scale));
    }

    canvas.width = pw;
    canvas.height = ph;

    if (portrait) {
      const cssH = dh;
      const cssW = cssH * (16 / 9);
      canvas.style.width = cssW + 'px';
      canvas.style.height = cssH + 'px';
    } else {
      canvas.style.width = dw + 'px';
      canvas.style.height = dh + 'px';
    }

    return { valid: true, changed: true };
  }

  function createNc() {
    destroyNc();
    if (!canvas || comments.length === 0) return;
    const r = sizeCanvas();
    if (!r.valid) return;
    if (canvas.width === 0 || canvas.height === 0) return;

    canvas.getContext('2d');

    const threads = toV1Threads(comments, rawPostedAt);
    nc = new NiconiComments(canvas, threads as never, {
      format: 'v1',
      mode: 'html5',
      scale: portrait ? 0.85 : 1,
      config: buildConfigOverride() as never,
    });
    ncCanvasW = canvas.width;
    ncCanvasH = canvas.height;
  }

  function tick() {
    if (burnInExport.active) {
      if (nc) destroyNc();
      rafId = requestAnimationFrame(tick);
      return;
    }

    if (canvas && video) {
      const r = sizeCanvas();
      if (r.valid && comments.length > 0) {
        const stale = !nc || r.changed || canvas.width !== ncCanvasW || canvas.height !== ncCanvasH;
        if (stale) createNc();
      } else if (comments.length === 0 && nc) {
        destroyNc();
      }
    }

    if (nc && video && enabled) {
      if (freeze) {
        // 画質切り替えの再アタッチ / 復元シーク中は video.currentTime が 0 へ落ちたり
        // seeking になる。コメントを先頭へ巻き戻したり空白にしないよう、最後に描画した
        // フレームを保持する (seeking のクリアより優先)。
      } else if (video.seeking) {
        forceClearCanvas();
        lastVpos = -1;
      } else {
        const vpos = Math.floor(video.currentTime * 100);
        if (vpos !== lastVpos) {
          lastVpos = vpos;
          nc.drawCanvas(vpos, true);
        }
      }
    } else if (nc && !enabled && lastVpos !== -1) {
      forceClearCanvas();
      lastVpos = -1;
    }
    rafId = requestAnimationFrame(tick);
  }

  onMount(() => {
    rafId = requestAnimationFrame(tick);
  });

  onDestroy(() => {
    cancelAnimationFrame(rafId);
    destroyNc();
    resizeObserver?.disconnect();
  });

  function onElementResize() {
    sizeCanvas();
  }

  $effect(() => {
    if (!video) {
      cacheElW = 0;
      cacheElH = 0;
      return;
    }
    onElementResize();
    resizeObserver?.disconnect();
    resizeObserver = new ResizeObserver(onElementResize);
    resizeObserver.observe(video);
    return () => {
      resizeObserver?.disconnect();
      resizeObserver = null;
    };
  });

  $effect(() => {
    const fp = fingerprint(comments);
    untrack(() => {
      if (fp === prevFingerprint) return;
      prevFingerprint = fp;
      forceClearCanvas();
      destroyNc();
    });
  });
</script>

<div class="layer-wrap" style:opacity={enabled ? opacity : 0}>
  <canvas bind:this={canvas} class="layer-canvas"></canvas>
</div>

<style>
  .layer-wrap {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
    transition: opacity 0.15s linear;
  }
  .layer-canvas {
    position: absolute;
    left: 50%;
    top: 0;
    transform: translateX(-50%);
    pointer-events: none;
    image-rendering: -webkit-optimize-contrast;
  }
</style>
