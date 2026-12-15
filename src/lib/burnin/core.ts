import type NiconiComments from '@xpadev-net/niconicomments';

export {
  buildNiconiOptions,
  type CommentMode,
  type NiconiOptionParams,
} from '../player/niconiComments';

export interface FrameSink {
  frame(frameIndex: number, png: Uint8Array): Promise<boolean>;
  empty(frameIndex: number): Promise<boolean>;
}

export type FrameLoopParams = {
  nico: NiconiComments;
  toPng: () => Promise<Uint8Array>;
  fps: number;
  durationSec: number;
  ssSec?: number;
  toSec?: number;
  sink: FrameSink;
  onProgress?: (rendered: number, total: number) => void;
  shouldAbort?: () => boolean;
  yieldEvery?: number;
  yieldFn?: () => Promise<void>;
};

type TimelineHost = { timeline: Record<number, unknown[] | undefined> };

/**
 * 整数境界付近の浮動小数点の丸め誤差だけを吸収してから切り上げる
 * (niconicomments-convert の frame-timing と同じ)。
 */
function ceilWithRoundoff(value: number, scale: number): number {
  const nearest = Math.round(value);
  const tolerance = 4 * Number.EPSILON * Math.max(1, Math.abs(scale));
  return Math.abs(value - nearest) <= tolerance ? nearest : Math.ceil(value);
}

/** [start, end) に開始時刻が入るフレームの数。 */
export function getFrameCount(start: number, end: number, fps: number): number {
  return ceilWithRoundoff((end - start) * fps, Math.max(Math.abs(start), Math.abs(end)) * fps);
}

/** frame 番目のフレームで描く vpos (1/100 秒)。29.97 などの非整数 fps でも累積誤差が出ない。 */
export function getFrameVpos(frame: number, start: number, fps: number): number {
  const vpos = start * 100 + (frame * 100) / fps;
  return ceilWithRoundoff(vpos, vpos);
}

function normalizeFps(fps: number): number {
  return Number.isFinite(fps) && fps > 0 ? fps : 30;
}

export function computeTotalFrames(
  fps: number,
  durationSec: number,
  ssSec = 0,
  toSec?: number,
): number {
  const end = toSec ?? durationSec;
  return Math.max(0, getFrameCount(ssSec, end, normalizeFps(fps)));
}

export async function runFrameLoop(p: FrameLoopParams): Promise<number> {
  const fps = normalizeFps(p.fps);
  const ss = p.ssSec ?? 0;
  const totalFrames = computeTotalFrames(fps, p.durationSec, ss, p.toSec);
  const timeline = (p.nico as unknown as TimelineHost).timeline;
  const yieldEvery = Math.max(1, p.yieldEvery ?? Math.ceil(fps));
  const yieldFn = p.yieldFn ?? (() => Promise.resolve());

  let generated = 0;
  for (let frame = 0; frame < totalFrames; frame++) {
    if (p.shouldAbort?.()) return generated;
    const vpos = getFrameVpos(frame, ss, fps);
    const atVpos = timeline[vpos];
    let accepted: boolean;
    if (!atVpos || atVpos.length === 0) {
      accepted = await p.sink.empty(frame);
    } else {
      p.nico.drawCanvas(vpos);
      const png = await p.toPng();
      accepted = await p.sink.frame(frame, png);
    }
    if (!accepted) break;
    generated++;
    if (generated % yieldEvery === 0) {
      p.onProgress?.(generated, totalFrames);
      await yieldFn();
    }
  }

  p.onProgress?.(generated, totalFrames);
  return generated;
}

/**
 * 切り抜き位置の入力 ("分:秒.小数" または秒) を秒にする。空欄は undefined、
 * 解釈できない値は NaN (niconicomments-convert の str2time と同じ書式)。
 */
export function parseClipTime(raw: string): number | undefined {
  const s = raw.trim();
  if (s === '') return undefined;
  const m = /^(?:(\d+):)?(\d+)(?:\.(\d+))?$/.exec(s);
  if (!m) return NaN;
  let t = 0;
  if (m[1] !== undefined) t += Number(m[1]) * 60;
  t += Number(m[2]);
  if (m[3] !== undefined) t += Number(m[3]) / 10 ** m[3].length;
  return Number.isFinite(t) && t >= 0 ? t : NaN;
}

/** 秒を "分:秒.小数2桁" に (niconicomments-convert の time2str と同じ書式)。 */
export function formatClipTime(t: number | undefined): string {
  if (t === undefined || !Number.isFinite(t)) return '';
  return `${String(Math.floor(t / 60)).padStart(2, '0')}:${(t % 60).toFixed(2).padStart(5, '0')}`;
}

export type ClipRange = { startSec?: number; endSec?: number };

/**
 * 切り抜き範囲と FPS を検証する (niconicomments-convert の getConversionError 相当)。
 * 問題なければ null、あれば利用者向けのメッセージを返す。
 */
export function validateBurnInRange(
  fps: number,
  durationSec: number,
  clip: ClipRange,
): string | null {
  if (!Number.isFinite(fps) || fps <= 0) return 'FPS は 0 より大きい数値を指定してください';
  const start = clip.startSec ?? 0;
  const end = clip.endSec ?? durationSec;
  if (Number.isNaN(start) || Number.isNaN(end)) {
    return '開始・終了位置は「分:秒.小数」か秒数で指定してください';
  }
  if (!(durationSec > 0)) return null;
  if (start < 0 || start >= durationSec) {
    return '開始位置は 0 以上、動画の長さ未満で指定してください';
  }
  if (end > durationSec + 0.001 || end <= start) {
    return '終了位置は開始位置より後、動画の長さ以下で指定してください';
  }
  return null;
}
