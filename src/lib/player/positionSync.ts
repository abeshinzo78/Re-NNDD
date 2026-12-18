import { saveNiconicoPlaybackPosition } from '$lib/api';
import { getBool } from '$lib/stores/settings.svelte';

export type PositionSyncInfo = {
  isGuest?: boolean;
  sessionExpired?: boolean;
  okReason?: string;
  durationSec: number;
};

export function positionSyncInfoOf(p: {
  isGuest?: boolean;
  sessionExpired?: boolean;
  okReason?: string;
  video: { duration: number };
}): PositionSyncInfo {
  return {
    isGuest: p.isGuest,
    sessionExpired: p.sessionExpired,
    okReason: p.okReason,
    durationSec: p.video.duration,
  };
}

export function canSyncNiconicoPosition(info: PositionSyncInfo): boolean {
  return (
    getBool('playback.sync_niconico_position') &&
    getBool('playback.record_niconico_view') &&
    !info.isGuest &&
    !info.sessionExpired &&
    info.okReason === 'PURELY'
  );
}

export type PositionSaver = (videoId: string, seconds: number) => Promise<void>;

export class PositionSync {
  private videoId: string | null = null;
  private info: PositionSyncInfo | null = null;
  private armed = false;
  private ended = false;
  private lastSaved: number | null = null;

  constructor(
    private readonly saver: PositionSaver = saveNiconicoPlaybackPosition,
    private readonly eligible: (info: PositionSyncInfo) => boolean = canSyncNiconicoPosition,
  ) {}

  reset(videoId: string | null, info: PositionSyncInfo | null = null): void {
    this.videoId = videoId;
    this.info = info;
    this.armed = false;
    this.ended = false;
    this.lastSaved = null;
  }

  started(): void {
    if (this.videoId) this.armed = true;
  }

  handOff(): void {
    this.armed = false;
  }

  timeUpdate(seconds: number): void {
    if (this.ended && this.info && seconds < this.info.durationSec - 2) this.ended = false;
  }

  saveAt(seconds: number): void {
    const videoId = this.videoId;
    if (!videoId || !this.info || !this.armed || !this.eligible(this.info)) return;
    const s = this.ended ? 0 : Math.max(0, Math.floor(Number.isFinite(seconds) ? seconds : 0));
    if (this.lastSaved === s) return;
    this.lastSaved = s;
    this.saver(videoId, s).catch((e) => {
      if (this.videoId === videoId && this.lastSaved === s) this.lastSaved = null;
      console.warn('save playback position failed', e);
    });
  }

  finished(): void {
    this.ended = true;
    this.saveAt(0);
  }
}
