import { beforeNavigate } from '$app/navigation';
import { getBool } from '$lib/stores/settings.svelte';
import { miniPlayer } from './miniPlayerStore.svelte';

// 再生ページ (/video/[id] と /library/[id]) とミニプレイヤーの間の引き継ぎに関する共通処理。

/** ミニプレイヤーがこの動画を再生していて、音声もミニプレイヤー側が持っているか */
export function isPipPlayingHere(videoId: string): boolean {
  return miniPlayer.active && miniPlayer.audioOwned && miniPlayer.source?.videoId === videoId;
}

/** ミニプレイヤーが別の動画を再生中か */
export function isPipPlayingOther(videoId: string): boolean {
  return miniPlayer.active && !!miniPlayer.source?.videoId && miniPlayer.source.videoId !== videoId;
}

/** ミニプレイヤーが既にこの動画か別の動画を再生していて、新しく開けないか */
export function isPipBusy(videoId: string): boolean {
  if (miniPlayer.active && miniPlayer.source?.videoId === videoId) return true;
  return isPipPlayingOther(videoId);
}

/** この動画をミニプレイヤーで再生中なら閉じ、そうでなければ `open` でミニプレイヤーを開く */
export function togglePipFor(videoId: string, open: () => void): void {
  if (miniPlayer.active && miniPlayer.source?.videoId === videoId) {
    miniPlayer.close();
    return;
  }
  open();
}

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
    if (id == null) return;
    if (!miniPlayer.active) return;
    if (miniPlayer.audioOwned) return;
    if (miniPlayer.source?.videoId !== id) return;
    const timer = setInterval(poll, 200);
    return () => clearInterval(timer);
  });
}
