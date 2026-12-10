import type NiconiComments from '@xpadev-net/niconicomments';

import { buildConfigOverride } from '../player/niconiComments';

export type CommentMode = 'default' | 'html5' | 'flash';

export type NiconiOptionParams = {
  format?: 'v1' | 'default' | 'legacy' | 'owner' | 'formatted' | 'legacyOwner';
  mode?: CommentMode;
  scale?: number;
};

export function buildNiconiOptions(p: NiconiOptionParams = {}) {
  return {
    format: p.format ?? 'v1',
    mode: p.mode ?? 'default',
    scale: p.scale ?? 1,
    config: buildConfigOverride(),
    lazy: false,
  };
}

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

export function computeTotalFrames(
  fps: number,
  durationSec: number,
  ssSec = 0,
  toSec?: number,
): number {
  const rate = fps || 30;
  const end = toSec ?? durationSec;
  return Math.max(0, Math.ceil(end - ssSec) * rate);
}

export async function runFrameLoop(p: FrameLoopParams): Promise<number> {
  const rate = p.fps || 30;
  const ss = p.ssSec ?? 0;
  const totalFrames = computeTotalFrames(rate, p.durationSec, ss, p.toSec);
  const timeline = (p.nico as unknown as TimelineHost).timeline;
  const yieldEvery = Math.max(1, p.yieldEvery ?? rate);
  const yieldFn = p.yieldFn ?? (() => Promise.resolve());

  let offset = Math.ceil(ss * 100);
  let generated = 0;
  let sinkOpen = true;

  while (generated < totalFrames && sinkOpen) {
    for (let i = 0; i < rate; i++) {
      if (p.shouldAbort?.()) return generated;
      const frame = generated;
      const vpos = Math.ceil(i * (100 / rate)) + offset;
      const atVpos = timeline[vpos];
      let accepted: boolean;
      if (!atVpos || atVpos.length === 0) {
        accepted = await p.sink.empty(frame);
      } else {
        p.nico.drawCanvas(vpos);
        const png = await p.toPng();
        accepted = await p.sink.frame(frame, png);
      }
      if (!accepted) {
        sinkOpen = false;
        break;
      }
      generated++;
      if (generated % yieldEvery === 0) {
        p.onProgress?.(generated, totalFrames);
        await yieldFn();
      }
      if (generated >= totalFrames) break;
    }
    offset += 100;
  }

  p.onProgress?.(generated, totalFrames);
  return generated;
}
