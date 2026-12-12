import NiconiComments from '@xpadev-net/niconicomments';
import { describe, expect, test } from 'vitest';

import type { PlayerComment } from './types';
import {
  FALLBACK_POSTED_AT,
  buildConfigOverride,
  buildNiconiOptions,
  clampCommentScale,
  createCommentRenderer,
  detectCommentPlatform,
  isWebKitEngine,
  parseCommentMode,
  parseRendererKind,
  sanitizeContent,
  toIsoPostedAt,
  toV1Threads,
} from './niconiComments';

const cmt = (over: Partial<PlayerComment>): PlayerComment => ({
  id: 'x',
  no: 1,
  vposMs: 0,
  content: 'c',
  mail: '',
  commands: [],
  fork: 'main',
  isOwner: false,
  ...over,
});

const WEBVIEW2_UA =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0';
const WKWEBVIEW_UA =
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)';
const WEBKITGTK_UA =
  'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15';

describe('sanitizeContent', () => {
  test('制御文字を除去する', () => {
    expect(sanitizeContent('a\x07b')).toBe('ab');
    expect(sanitizeContent('a\x00b\x1Fc')).toBe('abc');
  });

  test('行/段落区切り (U+2028/U+2029) を改行へ統一', () => {
    expect(sanitizeContent('a' + String.fromCharCode(0x2028) + 'b')).toBe('a\nb');
    expect(sanitizeContent('a' + String.fromCharCode(0x2029) + 'b')).toBe('a\nb');
  });

  test('通常テキスト・改行・タブは保持', () => {
    expect(sanitizeContent('hello\nworld\t!')).toBe('hello\nworld\t!');
  });

  test('空入力は空文字', () => {
    expect(sanitizeContent('')).toBe('');
  });
});

describe('toV1Threads', () => {
  test('fork ごとにスレッドへまとめる', () => {
    const threads = toV1Threads([
      cmt({ id: 'o1', content: 'owner', fork: 'owner', isOwner: true, vposMs: 100 }),
      cmt({ id: 'm1', content: 'main1', commands: ['red'], mail: 'red', vposMs: 200 }),
      cmt({ id: 'm2', content: 'main2', no: 2, vposMs: 300 }),
    ]);
    const owner = threads.find((t) => t.fork === 'owner');
    const main = threads.find((t) => t.fork === 'main');
    expect(owner?.comments.length).toBe(1);
    expect(main?.comments.length).toBe(2);
    expect(main?.commentCount).toBe(2);
    expect(main?.comments[0].body).toBe('main1');
    expect(main?.comments[0].commands).toEqual(['red']);
    expect(main?.comments[0].vposMs).toBe(200);
  });

  test('fork 未指定は main 扱い', () => {
    const threads = toV1Threads([cmt({ fork: '' })]);
    expect(threads[0].fork).toBe('main');
  });

  test('本文は sanitize される', () => {
    const threads = toV1Threads([cmt({ content: 'a\x07b' })]);
    expect(threads[0].comments[0].body).toBe('ab');
  });

  test('ローカルの Unix 秒 postedAt は ISO 8601 へ変換される', () => {
    const threads = toV1Threads([cmt({ postedAt: '1170000000' })]);
    expect(threads[0].comments[0].postedAt).toBe('2007-01-28T16:00:00.000Z');
  });

  test('postedAt が無い・壊れているコメントも捨てずに補う (0.5 の v1 パーサ対策)', () => {
    const threads = toV1Threads([
      cmt({ id: 'a', postedAt: undefined }),
      cmt({ id: 'b', postedAt: '' }),
      cmt({ id: 'c', postedAt: 'not-a-date' }),
    ]);
    expect(threads[0].comments.map((c) => c.postedAt)).toEqual([
      FALLBACK_POSTED_AT,
      FALLBACK_POSTED_AT,
      FALLBACK_POSTED_AT,
    ]);
  });

  test('0.5 の入力検証に合わない数値を正規化し、vpos が無いコメントだけ落とす', () => {
    const threads = toV1Threads([
      cmt({ id: 'a', no: -3, vposMs: 1234.6, score: -2.5, nicoruCount: -1 }),
      cmt({ id: 'b', no: Number.NaN, vposMs: -500 }),
      cmt({ id: 'c', vposMs: Number.NaN }),
    ]);
    const [a, b] = threads[0].comments;
    expect(threads[0].comments.length).toBe(2);
    expect(a.no).toBe(0);
    expect(a.vposMs).toBe(1235);
    expect(a.score).toBe(-2);
    expect(a.nicoruCount).toBe(0);
    expect(b.no).toBe(0);
    expect(b.vposMs).toBe(-500);
  });

  test('変換結果は niconicomments 0.5 の v1 スレッド型ガードを通る', () => {
    const threads = toV1Threads([
      cmt({ id: 'a', postedAt: '1700000000', score: 3, nicoruCount: 2, userId: 'u1' }),
      cmt({ id: 'b', postedAt: undefined, fork: 'owner', isOwner: true }),
      cmt({ id: 'c', postedAt: '2024-01-01T00:00:00+09:00', fork: 'easy' }),
    ]);
    expect(NiconiComments.typeGuard.v1.threads(threads)).toBe(true);
  });
});

describe('toIsoPostedAt', () => {
  test('Unix 秒文字列を ISO へ', () => {
    expect(toIsoPostedAt('1170000000')).toBe('2007-01-28T16:00:00.000Z');
  });
  test('既に ISO ならそのまま', () => {
    expect(toIsoPostedAt('2024-01-01T00:00:00+09:00')).toBe('2024-01-01T00:00:00+09:00');
  });
  test('空/undefined は空文字', () => {
    expect(toIsoPostedAt('')).toBe('');
    expect(toIsoPostedAt(undefined)).toBe('');
  });
});

describe('platform / engine detection', () => {
  test('WebView2 は Windows・Chromium', () => {
    expect(detectCommentPlatform(WEBVIEW2_UA)).toBe('windows');
    expect(isWebKitEngine(WEBVIEW2_UA)).toBe(false);
  });
  test('WKWebView は mac・WebKit', () => {
    expect(detectCommentPlatform(WKWEBVIEW_UA)).toBe('mac');
    expect(isWebKitEngine(WKWEBVIEW_UA)).toBe(true);
  });
  test('WebKitGTK は other・WebKit', () => {
    expect(detectCommentPlatform(WEBKITGTK_UA)).toBe('other');
    expect(isWebKitEngine(WEBKITGTK_UA)).toBe(true);
  });
});

describe('buildConfigOverride', () => {
  test('Windows / macOS は niconicomments 既定のフォント (公式・convert と同じ) を使う', () => {
    expect(buildConfigOverride({ platform: 'windows', webkit: false })).toEqual({});
    expect(buildConfigOverride({ platform: 'mac', webkit: false })).toEqual({});
  });

  test('Linux などは日本語フォントを明示する (座標系 config は触らない)', () => {
    const c = buildConfigOverride({ platform: 'other', webkit: false });
    expect(Object.keys(c)).toEqual(['fonts']);
    expect(c.fonts?.html5.defont.font).toContain('Noto Sans CJK JP');
    expect(c.fonts?.flash.gulim).toContain('gulim');
  });

  test('WebKit では特殊空白の互換処理を有効にする', () => {
    expect(buildConfigOverride({ platform: 'mac', webkit: true })).toEqual({
      html5SpecialSpaceCompat: true,
    });
    const linux = buildConfigOverride({ platform: 'other', webkit: true });
    expect(linux.html5SpecialSpaceCompat).toBe(true);
    expect(linux.fonts).toBeDefined();
  });

  test('上書き config は niconicomments 0.5 の初期化オプション検証を通る', () => {
    for (const env of [
      { platform: 'windows', webkit: false },
      { platform: 'other', webkit: true },
    ] as const) {
      const options = buildNiconiOptions({ config: buildConfigOverride(env) });
      expect(NiconiComments.typeGuard.config.initOptions(options)).toBe(true);
    }
  });
});

describe('createCommentRenderer', () => {
  /** 2D コンテキストだけを返す (WebGL2 は取れない) 最小限の canvas */
  const stubCanvas = () => {
    const requested: string[] = [];
    const ctx = {
      textAlign: 'start',
      textBaseline: 'alphabetic',
      lineJoin: 'round',
      translate() {},
    };
    const canvas = {
      width: 16,
      height: 9,
      getContext: (type: string) => {
        requested.push(type);
        return type === '2d' ? ctx : null;
      },
    } as unknown as HTMLCanvasElement;
    return { canvas, requested };
  };
  const noFresh = () => {
    throw new Error('fresh canvas should not be needed');
  };

  test('canvas2d は WebGL2 を試さず Canvas 2D', () => {
    const { canvas, requested } = stubCanvas();
    expect(createCommentRenderer(canvas, 'canvas2d', noFresh, false).rendererName).toBe(
      'CanvasRenderer',
    );
    expect(requested).toEqual(['2d']);
  });

  test('WebKit の auto は従来どおり Canvas 2D (WebGL2 を試さない)', () => {
    const { canvas, requested } = stubCanvas();
    expect(createCommentRenderer(canvas, 'auto', noFresh, true).rendererName).toBe(
      'CanvasRenderer',
    );
    expect(requested).toEqual(['2d']);
  });

  test('Chromium の auto は WebGL2 を試し、取れなければ Canvas 2D に落ちる', () => {
    const { canvas, requested } = stubCanvas();
    const warn = console.warn;
    console.warn = () => {};
    try {
      expect(createCommentRenderer(canvas, 'auto', noFresh, false).rendererName).toBe(
        'CanvasRenderer',
      );
    } finally {
      console.warn = warn;
    }
    expect(requested).toEqual(['webgl2', '2d']);
  });
});

describe('option parsing', () => {
  test('描画モードは既知の値だけ通す', () => {
    expect(parseCommentMode('flash')).toBe('flash');
    expect(parseCommentMode('default')).toBe('default');
    expect(parseCommentMode('nope')).toBe('html5');
    expect(parseCommentMode(undefined, 'default')).toBe('default');
  });

  test('描画方式は既知の値だけ通す', () => {
    expect(parseRendererKind('canvas2d')).toBe('canvas2d');
    expect(parseRendererKind('webgl2')).toBe('webgl2');
    expect(parseRendererKind('x')).toBe('auto');
  });

  test('scale は (0, 8] に収める', () => {
    expect(clampCommentScale(1.5)).toBe(1.5);
    expect(clampCommentScale(0)).toBe(1);
    expect(clampCommentScale(Number.NaN)).toBe(1);
    expect(clampCommentScale(100)).toBe(8);
    expect(clampCommentScale('0.75')).toBe(0.75);
  });

  test('buildNiconiOptions は v1 / lazy false を既定にする', () => {
    const o = buildNiconiOptions({ config: {} });
    expect(o).toMatchObject({
      format: 'v1',
      mode: 'default',
      scale: 1,
      keepCA: false,
      showCollision: false,
      showCommentCount: false,
      lazy: false,
    });
  });
});
