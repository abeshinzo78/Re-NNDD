import { beforeNavigate } from '$app/navigation';
import { page } from '$app/state';
import { getBool } from '$lib/stores/settings.svelte';
import { miniPlayer, type MiniSource } from './miniPlayerStore.svelte';
import { readResumePosition, writeResumePosition } from './resumePosition';
import type { PlayerComment } from './types';

// 再生ページ (/video/[id] と /library/[id]) とミニプレイヤーの間の引き継ぎに関する共通処理。

/** ミニプレイヤーがこの動画を再生していて、音声もミニプレイヤー側が持っているか */
export function isPipPlayingHere(videoId: string): boolean {
  return miniPlayer.active && miniPlayer.audioOwned && miniPlayer.source?.videoId === videoId;
}

/** ミニプレイヤーが別の動画を再生中か */
export function isPipPlayingOther(videoId: string): boolean {
  return miniPlayer.active && !!miniPlayer.source?.videoId && miniPlayer.source.videoId !== videoId;
}

const isPipOn = (videoId: string) => miniPlayer.active && miniPlayer.source?.videoId === videoId;

/** ミニプレイヤーが既にこの動画か別の動画を再生していて、新しく開けないか */
export const isPipBusy = (videoId: string): boolean =>
  isPipOn(videoId) || isPipPlayingOther(videoId);

/** この動画をミニプレイヤーで再生中なら閉じ、そうでなければ `open` でミニプレイヤーを開く */
export const togglePipFor = (videoId: string, open: () => void): void =>
  isPipOn(videoId) ? miniPlayer.close() : open();

/**
 * 再生ページ以外へ移動するとき、`pip.auto_navigate` が有効なら `open` でミニプレイヤーに引き継ぐ。
 * コンポーネントの初期化中に呼ぶこと。
 */
export function openPipOnLeave(open: () => void): void {
  beforeNavigate((nav) => {
    if (!getBool('pip.auto_navigate')) return;
    const toPath = nav.to?.url.pathname;
    const fromPath = nav.from?.url.pathname;
    if (!toPath || toPath === fromPath) return;
    if (/^\/video\//.test(toPath) || /^\/library\//.test(toPath)) return;
    open();
  });
}

/**
 * ページ側のプレイヤーが音声を持ったままこの動画をミニプレイヤーへ引き継いでいる間、
 * 200ms ごとに `poll` を呼ぶ (ページ側の再生状態をミニプレイヤーへ伝えるため)。
 * `videoId` が null/undefined を返す間は何もしない。コンポーネントの初期化中に呼ぶこと。
 */
export function pollWhileHandingOff(
  videoId: () => string | null | undefined,
  poll: () => void,
): void {
  $effect(() => {
    const id = videoId();
    if (id == null || !isHandingOff(id)) return;
    const timer = setInterval(poll, 200);
    return () => clearInterval(timer);
  });
}

const isHandingOff = (videoId: string) =>
  miniPlayer.active && !miniPlayer.audioOwned && miniPlayer.source?.videoId === videoId;

export function trackTime(time: number, resumeId?: string, pipId?: string): void {
  if (resumeId !== undefined && time > 0) writeResumePosition(resumeId, time);
  if (pipId !== undefined && isHandingOff(pipId)) miniPlayer.setHandoffTime(time);
}

export function resumeAt(videoId: string, fallback?: () => number): number {
  const pipPos = miniPlayer.consumeReturnPosition(videoId);
  if (pipPos > 0) return pipPos;
  if (!getBool('playback.resume_enabled')) return 0;
  const saved = readResumePosition(videoId);
  return saved > 0 || !fallback ? saved : fallback();
}

export function openPipFromPage(o: {
  source: MiniSource;
  title: string;
  t: number;
  wasPlaying: boolean;
  comments: PlayerComment[];
  rawComments: PlayerComment[];
  loop: boolean;
}): boolean {
  const expandHref = page.url.pathname + (page.url.search ?? '');
  if (o.source.videoId) writeResumePosition(o.source.videoId, o.t);
  miniPlayer.open({
    source: o.source,
    title: o.title,
    comments: o.comments,
    rawComments: o.rawComments,
    resumePosition: o.t,
    expandHref,
    loop: o.loop,
    wasPlaying: o.wasPlaying,
  });
  return true;
}
