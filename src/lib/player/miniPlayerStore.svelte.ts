import { writeJsonSafe } from '$lib/stores/localStorageJson';
import type { PlayerComment } from './types';
import type { PositionSyncInfo } from './positionSync';
import {
  ASPECT_RATIO,
  clamp,
  clampWidth,
  DEFAULT_WIDTH,
  MARGIN,
  type MiniGeometry,
} from './miniGeometry';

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

const GEOM_STORAGE_KEY = 'miniPlayer.geometry.v1';

function loadGeometry(): MiniGeometry {
  if (typeof window === 'undefined') {
    return { x: 0, y: 0, width: DEFAULT_WIDTH };
  }
  let v: Partial<MiniGeometry> = {};
  try {
    const raw = localStorage.getItem(GEOM_STORAGE_KEY);
    if (raw) v = JSON.parse(raw) ?? {};
  } catch {
    /* ignore */
  }
  const w = clampWidth(Number(v.width) || DEFAULT_WIDTH);
  const maxX = Math.max(MARGIN, window.innerWidth - w - MARGIN);
  const maxY = Math.max(MARGIN, window.innerHeight - w / ASPECT_RATIO - MARGIN);
  const at = (n: unknown, max: number) =>
    typeof n === 'number' && Number.isFinite(n) ? clamp(n, MARGIN, max) : max;
  return { width: w, x: at(v.x, maxX), y: at(v.y, maxY) };
}

export const saveGeometry = (g: MiniGeometry) => void writeJsonSafe(GEOM_STORAGE_KEY, g);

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

  #load(args: { source: MiniSource; title: string; expandHref: string; resumePosition?: number }) {
    this.source = args.source;
    this.title = args.title;
    this.expandHref = args.expandHref;
    const t = Math.max(0, args.resumePosition || 0);
    this.resumePosition = this.currentTime = this.handoffTime = t;
    this.sourcePaused = false;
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
    this.#load(args);
    this.comments = args.comments;
    this.rawComments = args.rawComments ?? args.comments;
    this.loop = args.loop ?? false;
    this.wasPlaying = !!args.wasPlaying;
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
    this.#load(args);
    this.comments = args.comments ?? [];
    this.rawComments = args.rawComments ?? args.comments ?? [];
    if (args.loop != null) this.loop = args.loop;
    this.audioOwned = true;
    this.wasPlaying = false;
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
