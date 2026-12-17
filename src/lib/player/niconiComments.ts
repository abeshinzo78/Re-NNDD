import NiconiComments from '@xpadev-net/niconicomments';
import type {
  Config,
  IRenderer,
  Options,
  V1Thread as NcV1Thread,
} from '@xpadev-net/niconicomments';

import type { PlayerComment } from './types';

export const JP_GOTHIC =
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
export const JP_MINCHO =
  '"Noto Serif CJK JP", "Noto Serif JP", ' +
  '"IPAexMincho", "IPAPMincho", "IPAMincho", "IPA明朝", ' +
  '"Hiragino Mincho ProN", "Yu Mincho", YuMincho, ' +
  '"MS PMincho", MS-PMincho, "DejaVu Serif", "FreeSerif", serif';

export type CommentPlatform = 'windows' | 'mac' | 'other';

function userAgent(): string {
  return typeof navigator !== 'undefined' && typeof navigator.userAgent === 'string'
    ? navigator.userAgent
    : '';
}

export function detectCommentPlatform(ua: string = userAgent()): CommentPlatform {
  if (/windows nt|win32/i.test(ua)) return 'windows';
  if (/mac os x|darwin/i.test(ua)) return 'mac';
  return 'other';
}

export function isWebKitEngine(ua: string = userAgent()): boolean {
  return /applewebkit/i.test(ua) && !/(chrome|chromium|edg)\//i.test(ua);
}

export type CommentConfigEnv = {
  platform?: CommentPlatform;
  webkit?: boolean;
};

export function buildConfigOverride(env: CommentConfigEnv = {}): Config {
  const platform = env.platform ?? detectCommentPlatform();
  const webkit = env.webkit ?? isWebKitEngine();
  const config: Config = {};
  if (platform === 'other') {
    const html5 = {
      defont: { font: JP_GOTHIC, offset: 0, weight: 600 },
      gothic: { font: JP_GOTHIC, offset: -0.04, weight: 400 },
      mincho: { font: JP_MINCHO, offset: -0.01, weight: 400 },
    };
    config.fonts = {
      html5,
      flash: {
        gulim: `normal 600 [size]px gulim, ${html5.gothic.font}`,
        simsun: `normal 400 [size]px simsun, batang, "PMingLiU", MingLiU-ExtB, ${html5.mincho.font}`,
      },
    };
  }
  if (webkit) config.html5SpecialSpaceCompat = true;
  return config;
}

export type CommentMode = 'default' | 'html5' | 'flash';

export function parseCommentMode(raw: unknown, fallback: CommentMode = 'html5'): CommentMode {
  return raw === 'default' || raw === 'html5' || raw === 'flash' ? raw : fallback;
}

export function clampCommentScale(raw: unknown, fallback = 1): number {
  const n = typeof raw === 'number' ? raw : Number(raw);
  if (!Number.isFinite(n) || n <= 0) return fallback;
  return Math.min(8, Math.max(0.1, n));
}

export type NiconiOptionParams = {
  mode?: CommentMode;
  scale?: number;
  keepCA?: boolean;
  showCollision?: boolean;
  showCommentCount?: boolean;
  lazy?: boolean;
  config?: Config;
};

export function buildNiconiOptions(p: NiconiOptionParams = {}): Options {
  return {
    format: 'v1',
    mode: p.mode ?? 'default',
    scale: clampCommentScale(p.scale ?? 1),
    keepCA: p.keepCA ?? false,
    showCollision: p.showCollision ?? false,
    showCommentCount: p.showCommentCount ?? false,
    lazy: p.lazy ?? false,
    config: p.config ?? buildConfigOverride(),
  };
}

export type CommentRendererKind = 'auto' | 'webgl2' | 'canvas2d';

export function parseRendererKind(raw: unknown): CommentRendererKind {
  return raw === 'webgl2' || raw === 'canvas2d' ? raw : 'auto';
}

export function createCommentRenderer(
  canvas: HTMLCanvasElement,
  kind: CommentRendererKind,
  makeCanvas: () => HTMLCanvasElement = () => document.createElement('canvas'),
  webkit: boolean = isWebKitEngine(),
): IRenderer {
  const r = NiconiComments.internal.renderer;
  if (kind === 'canvas2d' || (kind === 'auto' && webkit)) return new r.CanvasRenderer(canvas);
  try {
    return new r.WebGL2Renderer(canvas);
  } catch (e) {
    console.warn('[comments] WebGL2 renderer unavailable; falling back to Canvas 2D', e);
  }
  try {
    return new r.CanvasRenderer(canvas);
  } catch {
    const fresh = makeCanvas();
    fresh.width = canvas.width;
    fresh.height = canvas.height;
    return new r.CanvasRenderer(fresh);
  }
}

// eslint-disable-next-line no-control-regex
const RE_CONTROL = /[\x00-\x08\x0B\x0C\x0E-\x1F\x7F-\x9F]/g;
const RE_LINESEP = new RegExp('[' + String.fromCharCode(0x2028, 0x2029) + ']', 'g');
const RE_LONE_HIGH = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])/g;
const RE_LONE_LOW = /(^|[^\uD800-\uDBFF])[\uDC00-\uDFFF]/g;

export function sanitizeContent(raw: string): string {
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

export type V1Comment = NcV1Thread['comments'][number];

export type V1Thread = {
  id: string;
  fork: string;
  commentCount: number;
  comments: V1Comment[];
};

export const FALLBACK_POSTED_AT = '2100-01-01T00:00:00.000Z';

export function toIsoPostedAt(raw: string | undefined): string {
  if (!raw) return '';
  if (/^\d+$/.test(raw)) {
    const d = new Date(Number(raw) * 1000);
    return Number.isNaN(d.getTime()) ? '' : d.toISOString();
  }
  return raw;
}

function v1PostedAt(raw: string | undefined): string {
  const iso = toIsoPostedAt(raw);
  const ms = iso ? Date.parse(iso) : NaN;
  return Number.isFinite(ms) && ms >= 0 ? iso : FALLBACK_POSTED_AT;
}

const MAX_SAFE = Number.MAX_SAFE_INTEGER;

function nonNegativeInt(n: number | undefined): number {
  return typeof n === 'number' && Number.isFinite(n) && n >= 0
    ? Math.min(MAX_SAFE, Math.trunc(n))
    : 0;
}

function finiteInt(n: number | undefined): number {
  return typeof n === 'number' && Number.isFinite(n)
    ? Math.max(-MAX_SAFE, Math.min(MAX_SAFE, Math.trunc(n)))
    : 0;
}

function toV1Comment(c: PlayerComment): V1Comment | null {
  if (typeof c.vposMs !== 'number' || !Number.isFinite(c.vposMs)) return null;
  return {
    id: String(c.id),
    no: nonNegativeInt(c.no),
    vposMs: finiteInt(Math.round(c.vposMs)),
    body: sanitizeContent(c.content ?? ''),
    commands: Array.isArray(c.commands) ? c.commands.filter((x) => typeof x === 'string') : [],
    userId: c.userId ?? '',
    isPremium: false,
    score: finiteInt(c.score),
    postedAt: v1PostedAt(c.postedAt),
    nicoruCount: nonNegativeInt(c.nicoruCount),
    nicoruId: null,
    source: 'leaf',
    isMyPost: false,
  };
}

export function toV1Threads(comments: PlayerComment[]): V1Thread[] {
  const byFork = new Map<string, V1Comment[]>();
  for (const c of comments) {
    const v1 = toV1Comment(c);
    if (!v1) continue;
    const fork = c.fork || 'main';
    const arr = byFork.get(fork) ?? [];
    arr.push(v1);
    byFork.set(fork, arr);
  }
  return Array.from(byFork.entries()).map(([fork, arr]) => ({
    id: fork,
    fork,
    commentCount: arr.length,
    comments: arr,
  }));
}

export function createNiconiComments(
  renderer: IRenderer | HTMLCanvasElement,
  threads: V1Thread[],
  options: Options,
): NiconiComments {
  try {
    return new NiconiComments(renderer, threads, options);
  } catch (e) {
    const guard = NiconiComments.typeGuard.v1.comment;
    const filtered = threads.map((t) => {
      const comments = t.comments.filter((c) => guard(c));
      return { ...t, commentCount: comments.length, comments };
    });
    const dropped =
      threads.reduce((a, t) => a + t.comments.length, 0) -
      filtered.reduce((a, t) => a + t.comments.length, 0);
    console.warn(
      `[comments] niconicomments rejected the input; retrying without ${dropped} comment(s)`,
      e,
    );
    return new NiconiComments(renderer, filtered, options);
  }
}
