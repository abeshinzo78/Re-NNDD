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

export function buildConfigOverride() {
  const html5 = {
    defont: { font: JP_GOTHIC, offset: 0, weight: 600 },
    gothic: { font: JP_GOTHIC, offset: -0.04, weight: 400 },
    mincho: { font: JP_MINCHO, offset: -0.01, weight: 400 },
  };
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

export type V1Comment = {
  id: string;
  no: number;
  vposMs: number;
  body: string;
  commands: string[];
  userId: string;
  isPremium: boolean;
  score: number;
  postedAt: string;
  nicoruCount: number;
  nicoruId: string | null;
  source: string;
  isMyPost: boolean;
};

export type V1Thread = {
  id: string;
  fork: string;
  commentCount: number;
  comments: V1Comment[];
};

export type PostedAtFormat = (raw: string | undefined) => string;

export const rawPostedAt: PostedAtFormat = (raw) => raw ?? '';

export function toIsoPostedAt(raw: string | undefined): string {
  if (!raw) return '';
  if (/^\d+$/.test(raw)) {
    const d = new Date(Number(raw) * 1000);
    return Number.isNaN(d.getTime()) ? '' : d.toISOString();
  }
  return raw;
}

function toV1Comment(c: PlayerComment, formatPostedAt: PostedAtFormat): V1Comment {
  return {
    id: c.id,
    no: c.no,
    vposMs: c.vposMs,
    body: sanitizeContent(c.content),
    commands: c.commands,
    userId: c.userId ?? '',
    isPremium: false,
    score: c.score ?? 0,
    postedAt: formatPostedAt(c.postedAt),
    nicoruCount: c.nicoruCount ?? 0,
    nicoruId: null,
    source: 'leaf',
    isMyPost: false,
  };
}

export function toV1Threads(
  comments: PlayerComment[],
  formatPostedAt: PostedAtFormat = toIsoPostedAt,
): V1Thread[] {
  const byFork = new Map<string, V1Comment[]>();
  for (const c of comments) {
    const fork = c.fork || 'main';
    const arr = byFork.get(fork) ?? [];
    arr.push(toV1Comment(c, formatPostedAt));
    byFork.set(fork, arr);
  }
  return Array.from(byFork.entries()).map(([fork, arr]) => ({
    id: fork,
    fork,
    commentCount: arr.length,
    comments: arr,
  }));
}
