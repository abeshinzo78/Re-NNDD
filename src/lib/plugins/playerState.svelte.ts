import type { PlayerObservedState } from './types';

const ZERO_STATE: PlayerObservedState = {
  videoId: null,
  currentTime: 0,
  duration: 0,
  paused: true,
  volume: 1,
  muted: false,
  playbackRate: 1,
};

let snapshot: PlayerObservedState = { ...ZERO_STATE };

export function updatePlayerState(next: Partial<PlayerObservedState>): void {
  snapshot = { ...snapshot, ...next };
}

export function getPlayerState(): PlayerObservedState {
  return { ...snapshot };
}

export function clearPlayerState(): void {
  snapshot = { ...ZERO_STATE };
}

export function _setForTests(s: PlayerObservedState): void {
  snapshot = { ...s };
}
