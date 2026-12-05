import type { PlayerComment } from './types';
import type { PositionSyncInfo } from './positionSync';

export type MiniSource =
  | {
      kind: 'online';
      videoId: string;
      hlsUrl: string;
      refreshHlsUrl?: () => Promise<string>;
      niconicoPosition?: PositionSyncInfo;
    }
  | {
      kind: 'local';
      videoId: string;
      localSrc: string;
      localAudioSrc?: string;
    };

export type MiniGeometry = {
  x: number;
  y: number;
  width: number;
};

const GEOM_STORAGE_KEY = 'miniPlayer.geometry.v1';
const DEFAULT_WIDTH = 360;
const MIN_WIDTH = 240;
const MAX_WIDTH = 720;
const MARGIN = 20;
const ASPECT_RATIO = 16 / 9;

function loadGeometry(): MiniGeometry {
  if (typeof window === 'undefined') {
    return { x: 0, y: 0, width: DEFAULT_WIDTH };
  }
  try {
    const raw = localStorage.getItem(GEOM_STORAGE_KEY);
    if (raw) {
      const v = JSON.parse(raw) as Partial<MiniGeometry>;
      const w = clampWidth(Number(v.width) || DEFAULT_WIDTH);
      const h = w / ASPECT_RATIO;
      const fallbackX = Math.max(MARGIN, window.innerWidth - w - MARGIN);
      const fallbackY = Math.max(MARGIN, window.innerHeight - h - MARGIN);
      const rx = typeof v.x === 'number' && Number.isFinite(v.x) ? v.x : fallbackX;
      const ry = typeof v.y === 'number' && Number.isFinite(v.y) ? v.y : fallbackY;
      return {
        width: w,
        x: clamp(rx, MARGIN, fallbackX),
        y: clamp(ry, MARGIN, fallbackY),
      };
    }
  } catch {
    /* ignore */
  }
  const width = DEFAULT_WIDTH;
  const height = width / ASPECT_RATIO;
  return {
    width,
    x: Math.max(MARGIN, window.innerWidth - width - MARGIN),
    y: Math.max(MARGIN, window.innerHeight - height - MARGIN),
  };
}

export function clampWidth(w: number): number {
  return Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, Math.round(w)));
}

export function clamp(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, v));
}

export function snapGeometry(g: MiniGeometry, vw: number, vh: number): MiniGeometry {
  const height = g.width / ASPECT_RATIO;
  const cx = g.x + g.width / 2;
  const cy = g.y + height / 2;
  const leftSide = cx < vw / 2;
  const topSide = cy < vh / 2;
  return {
    width: g.width,
    x: leftSide ? MARGIN : Math.max(MARGIN, vw - g.width - MARGIN),
    y: topSide ? MARGIN : Math.max(MARGIN, vh - height - MARGIN),
  };
}

export function saveGeometry(g: MiniGeometry) {
  try {
    localStorage.setItem(GEOM_STORAGE_KEY, JSON.stringify(g));
  } catch {
    /* ignore */
  }
}

class MiniPlayerStore {
  active = $state(false);
  source = $state<MiniSource | null>(null);
  title = $state('');
  comments = $state<PlayerComment[]>([]);
  rawComments = $state<PlayerComment[]>([]);
  resumePosition = $state(0);
  expandHref = $state('/');
  loop = $state(false);
  currentTime = $state(0);
  geometry = $state<MiniGeometry>({ x: 0, y: 0, width: DEFAULT_WIDTH });
  audioOwned = $state(false);
  wasPlaying = $state(false);
  handoffTime = $state(0);
  sourcePaused = $state(false);
  replacedFromQueue = $state(false);
  private hydrated = false;
  private _returnVideoId = '';
  private _returnPosition = 0;

  hydrate() {
    if (this.hydrated) return;
    this.hydrated = true;
    this.geometry = loadGeometry();
  }

  open(args: {
    source: MiniSource;
    title: string;
    comments: PlayerComment[];
    rawComments?: PlayerComment[];
    resumePosition: number;
    expandHref: string;
    loop?: boolean;
    wasPlaying?: boolean;
  }) {
    this.hydrate();
    this.source = args.source;
    this.title = args.title;
    this.comments = args.comments;
    this.rawComments = args.rawComments ?? args.comments;
    this.resumePosition = Math.max(0, args.resumePosition || 0);
    this.currentTime = this.resumePosition;
    this.expandHref = args.expandHref;
    this.loop = args.loop ?? false;
    this.wasPlaying = !!args.wasPlaying;
    this.handoffTime = this.resumePosition;
    this.sourcePaused = false;
    this.replacedFromQueue = false;
    this.audioOwned = !args.wasPlaying;
    this.active = true;
  }

  updateComments(videoId: string, comments: PlayerComment[], rawComments?: PlayerComment[]) {
    if (this.source?.videoId !== videoId) return;
    this.comments = comments;
    if (rawComments !== undefined) {
      this.rawComments = rawComments;
    }
  }

  replaceSource(args: {
    source: MiniSource;
    title: string;
    expandHref: string;
    resumePosition?: number;
    comments?: PlayerComment[];
    rawComments?: PlayerComment[];
    loop?: boolean;
  }) {
    this.source = args.source;
    this.title = args.title;
    this.expandHref = args.expandHref;
    this.resumePosition = Math.max(0, args.resumePosition || 0);
    this.currentTime = this.resumePosition;
    this.handoffTime = this.resumePosition;
    this.comments = args.comments ?? [];
    this.rawComments = args.rawComments ?? args.comments ?? [];
    if (args.loop != null) this.loop = args.loop;
    this.audioOwned = true;
    this.wasPlaying = false;
    this.sourcePaused = false;
    this.replacedFromQueue = true;
  }

  setGeometry(g: MiniGeometry) {
    this.geometry = g;
    saveGeometry(g);
  }

  setCurrentTime(t: number) {
    if (Number.isFinite(t) && t >= 0) {
      this.currentTime = t;
    }
  }

  acquireAudio() {
    this.audioOwned = true;
  }

  setHandoffTime(t: number) {
    if (this.audioOwned) return;
    if (!Number.isFinite(t) || t < 0) return;
    this.handoffTime = t;
  }

  setSourcePaused(paused: boolean) {
    if (this.audioOwned) return;
    this.sourcePaused = !!paused;
  }

  consumeReturnPosition(videoId: string): number {
    if (this._returnVideoId === videoId && this._returnPosition > 0) {
      const pos = this._returnPosition;
      this._returnVideoId = '';
      this._returnPosition = 0;
      return pos;
    }
    return 0;
  }

  close() {
    if (this.source && this.currentTime > 0) {
      this._returnVideoId = this.source.videoId;
      this._returnPosition = this.currentTime;
    } else {
      this._returnVideoId = '';
      this._returnPosition = 0;
    }
    this.active = false;
    this.source = null;
    this.comments = [];
    this.rawComments = [];
    this.title = '';
    this.resumePosition = 0;
    this.currentTime = 0;
    this.audioOwned = false;
    this.wasPlaying = false;
    this.handoffTime = 0;
    this.sourcePaused = false;
  }
}

export const miniPlayer = new MiniPlayerStore();

export const MINI_CONSTANTS = {
  MIN_WIDTH,
  MAX_WIDTH,
  MARGIN,
  ASPECT_RATIO,
  DEFAULT_WIDTH,
};
