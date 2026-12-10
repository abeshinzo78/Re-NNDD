import { invoke } from '@tauri-apps/api/core';
import NiconiComments from '@xpadev-net/niconicomments';

import type { PlayerComment } from '../player/types';
import { toV1Threads } from '../player/niconiComments';
import { buildNiconiOptions, runFrameLoop, type CommentMode, type FrameSink } from './core';
import { burnInExport } from './exportState.svelte';

const FLAG_FRAME = 0;
const FLAG_EMPTY = 1;
const FLAG_SET_EMPTY = 2;

export type BurnInStart = {
  sessionId: string;
  width: number;
  height: number;
  fps: number;
  durationSec: number;
  totalFrames: number;
};

export type BurnInFinish = {
  outputPath: string;
  width: number;
  height: number;
};

export type BurnInResult = {
  outputPath: string;
  commentCount: number;
  width: number;
  height: number;
};

export type BurnInExportOptions = {
  videoId: string;
  comments: PlayerComment[];
  fontScale?: number;
  opacity?: number;
  width?: number;
  fps?: number;
  outputDir?: string;
  mode?: CommentMode;
  onProgress?: (rendered: number, total: number, phase: 'render' | 'encode') => void;
  signal?: AbortSignal;
};

function buildFrame(flag: number, sessionId: string, payload?: Uint8Array): ArrayBuffer {
  const sid = new TextEncoder().encode(sessionId);
  const payloadLen = payload ? payload.byteLength : 0;
  const buf = new Uint8Array(1 + 4 + sid.length + payloadLen);
  const dv = new DataView(buf.buffer);
  buf[0] = flag;
  dv.setUint32(1, sid.length, true);
  buf.set(sid, 5);
  if (payload) buf.set(payload, 5 + sid.length);
  return buf.buffer;
}

function canvasToPng(canvas: HTMLCanvasElement): Promise<Uint8Array> {
  return new Promise((resolve, reject) => {
    canvas.toBlob((blob) => {
      if (!blob) {
        reject(new Error('canvas.toBlob returned null'));
        return;
      }
      blob
        .arrayBuffer()
        .then((ab) => resolve(new Uint8Array(ab)))
        .catch(reject);
    }, 'image/png');
  });
}

function yieldToEventLoop(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

function finishOrAbort(sessionId: string, signal?: AbortSignal): Promise<BurnInFinish> {
  const finishP = invoke<BurnInFinish>('burnin_finish', { sessionId });
  if (!signal) return finishP;
  if (signal.aborted) {
    void invoke('burnin_cancel', { sessionId }).catch(() => {});
    finishP.catch(() => {});
    return Promise.reject(new Error('aborted'));
  }
  return new Promise<BurnInFinish>((resolve, reject) => {
    const onAbort = () => {
      void invoke('burnin_cancel', { sessionId }).catch(() => {});
      reject(new Error('aborted'));
    };
    signal.addEventListener('abort', onAbort, { once: true });
    finishP.then(
      (v) => {
        signal.removeEventListener('abort', onAbort);
        resolve(v);
      },
      (e) => {
        signal.removeEventListener('abort', onAbort);
        reject(e);
      },
    );
  });
}

export async function runBurnInExport(opts: BurnInExportOptions): Promise<BurnInResult> {
  const start = await invoke<BurnInStart>('burnin_start', {
    videoId: opts.videoId,
    options: {
      width: opts.width,
      fps: opts.fps,
      opacity: opts.opacity,
      outputDir: opts.outputDir,
    },
  });

  const sessionId = start.sessionId;
  const canvas = document.createElement('canvas');
  canvas.width = start.width;
  canvas.height = start.height;
  canvas.getContext('2d');

  let nico: NiconiComments | null = null;
  burnInExport.begin();
  try {
    const emptyPng = await canvasToPng(canvas);
    await invoke('burnin_feed', buildFrame(FLAG_SET_EMPTY, sessionId, emptyPng));

    nico = new NiconiComments(
      canvas,
      toV1Threads(opts.comments) as never,
      buildNiconiOptions({
        format: 'v1',
        mode: opts.mode ?? 'default',
        scale: opts.fontScale ?? 1,
      }) as never,
    );

    const sink: FrameSink = {
      async frame(_index, png) {
        return await invoke<boolean>('burnin_feed', buildFrame(FLAG_FRAME, sessionId, png));
      },
      async empty(_index) {
        return await invoke<boolean>('burnin_feed', buildFrame(FLAG_EMPTY, sessionId));
      },
    };

    await runFrameLoop({
      nico,
      toPng: () => canvasToPng(canvas),
      fps: start.fps,
      durationSec: start.durationSec,
      sink,
      onProgress: (rendered, total) => opts.onProgress?.(rendered, total, 'render'),
      shouldAbort: () => opts.signal?.aborted ?? false,
      yieldFn: yieldToEventLoop,
    });

    if (opts.signal?.aborted) {
      throw new Error('aborted');
    }

    opts.onProgress?.(start.totalFrames, start.totalFrames, 'encode');
    const fin = await finishOrAbort(sessionId, opts.signal);
    return {
      outputPath: fin.outputPath,
      commentCount: opts.comments.length,
      width: fin.width,
      height: fin.height,
    };
  } catch (e) {
    try {
      await invoke('burnin_cancel', { sessionId });
    } catch {
      /* ignore */
    }
    throw e;
  } finally {
    burnInExport.end();
    try {
      (nico as unknown as { destroy?: () => void } | null)?.destroy?.();
    } catch {
      /* ignore */
    }
  }
}
