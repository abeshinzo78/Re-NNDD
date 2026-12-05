<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import { SvelteMap } from 'svelte/reactivity';
  import NiconiComments from '@xpadev-net/niconicomments';
  import type { PlayerComment } from './types';
  import { burnInExport } from '$lib/burnin/exportState.svelte';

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

  const JP_GOTHIC =
    '"Noto Sans CJK JP", "Noto Sans JP", "Source Han Sans JP", ' +
    '"VL Gothic", "VL PGothic", "VL ゴシック", "VL Pゴシック", ' +
    '"IPAexGothic", "IPAPGothic", "IPAGothic", "IPA Pゴシック", "IPAゴシック", ' +
    '"Takao P Gothic", "Takao Gothic", ' +
    '"Hiragino Kaku Gothic ProN", "Hiragino Sans", ' +
    '"Yu Gothic UI", "Yu Gothic", YuGothic, ' +
    '"BIZ UDPGothic", "Meiryo", ' +
    '"MS PGothic", MS-PGothic, ' +
    '"DejaVu Sans", "FreeSans", ' +
    '"Apple Color Emoji", "Segoe UI Emoji", "Noto Color Emoji", sans-serif';
  const JP_MINCHO =
    '"Noto Serif CJK JP", "Noto Serif JP", ' +
    '"IPAexMincho", "IPAPMincho", "IPAMincho", "IPA明朝", ' +
    '"Hiragino Mincho ProN", "Yu Mincho", YuMincho, ' +
    '"MS PMincho", MS-PMincho, "DejaVu Serif", "FreeSerif", serif';

  function buildFontPlatform() {
    return {
      defont: { font: JP_GOTHIC, offset: 0, weight: 600 },
      gothic: { font: JP_GOTHIC, offset: -0.04, weight: 400 },
      mincho: { font: JP_MINCHO, offset: -0.01, weight: 400 },
    };
  }

  function buildConfigOverride() {
    const html5 = buildFontPlatform();
    return {
      fonts: {
        html5,
        flash: {
          gulim: `normal 600 [size]px gulim, ${html5.gothic.font}`,
          simsun: `normal 400 [size]px simsun, batang, "PMingLiU", MingLiU-ExtB, ${html5.mincho.font}`,
        },
      },
    } as const;
  }

  // eslint-disable-next-line no-control-regex
  const RE_CONTROL = /[\x00-\x08\x0B\x0C\x0E-\x1F\x7F-\u009F]/g;
  const RE_LINESEP = /[\u2028\u2029]/g;
  const RE_LONE_HIGH = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])/g;
  const RE_LONE_LOW = /(^|[^\uD800-\uDBFF])[\uDC00-\uDFFF]/g;

  function sanitizeContent(raw: string): string {
    if (!raw) return '';
    let s: string;
    try {
      s = raw.normalize('NFC');
    } catch {
      s = raw;
    }
    s = s.replace(RE_CONTROL, '');
    s = s.replace(RE_LINESEP, '\n');
    s = s.replace(RE_LONE_HIGH, '').replace(RE_LONE_LOW, '$1');
    return s;
  }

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

    const byFork = new SvelteMap<string, ReturnType<typeof toV1Comment>[]>();
    for (const c of comments) {
      const fork = c.fork || 'main';
      const arr = byFork.get(fork) ?? [];
      arr.push(toV1Comment(c));
      byFork.set(fork, arr);
    }
    const threads = Array.from(byFork.entries()).map(([fork, arr]) => ({
      id: fork,
      fork,
      commentCount: arr.length,
      comments: arr,
    }));
    nc = new NiconiComments(canvas, threads as never, {
      format: 'v1',
      mode: 'html5',
      scale: portrait ? 0.85 : 1,
      config: buildConfigOverride() as never,
    });
    ncCanvasW = canvas.width;
    ncCanvasH = canvas.height;
  }

  function toV1Comment(c: PlayerComment) {
    return {
      id: c.id,
      no: c.no,
      vposMs: c.vposMs,
      body: sanitizeContent(c.content),
      commands: c.commands,
      userId: c.userId ?? '',
      isPremium: false,
      score: c.score ?? 0,
      postedAt: c.postedAt ?? '',
      nicoruCount: c.nicoruCount ?? 0,
      nicoruId: null,
      source: 'leaf',
      isMyPost: false,
    };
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
