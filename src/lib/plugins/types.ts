export type PluginManifest = {
  id: string;
  name: string;
  version: string;
  entry: string;
  description?: string | null;
  author?: string | null;
  homepage?: string | null;
  minAppVersion?: string | null;
  permissions?: string[];
};

export type PluginInfo = {
  pluginId: string;
  name: string;
  version: string;
  enabled: boolean;
  description?: string | null;
  author?: string | null;
  homepage?: string | null;
  entry: string;
  permissions: string[];
  entryAbsPath: string;
  installedAt: number;
  updatedAt: number;
};

export type PluginSettingDef = {
  key: string;
  label: string;
  description?: string;
  kind: 'bool' | 'number' | 'select' | 'text';
  default: unknown;
  options?: { value: string; label: string }[];
  min?: number;
  max?: number;
  step?: number;
};

export type PluginNavEntry = {
  href: string;
  label: string;
};

export type PluginItemAction<Hit = unknown> = {
  label: string;
  appliesTo?: (hit: Hit) => boolean;
  handler: (hit: Hit) => void | Promise<void>;
};

export type PluginPlayerAction = {
  label: string;
  icon?: string;
  handler: () => void | Promise<void>;
  key?: string;
};

export type PluginCommand = {
  id: string;
  title: string;
  hint?: string;
  keywords?: string[];
  handler: () => void | Promise<void>;
};

export type PluginPageRenderer = (
  el: HTMLElement,
) => void | (() => void) | Promise<void | (() => void)>;

export type PlayerObservedState = {
  videoId: string | null;
  currentTime: number;
  duration: number;
  paused: boolean;
  volume: number;
  muted: boolean;
  playbackRate: number;
};

export type StandardPluginEventMap = {
  'player:play': { videoId: string; currentTime: number };
  'player:pause': { videoId: string; currentTime: number };
  'player:time': { videoId: string; currentTime: number };
  'player:ended': { videoId: string };
  'download:start': { id: number; videoId: string };
  'download:complete': { id: number; videoId: string };
  'download:error': { id: number; videoId: string; message: string };
  'notify:toast': { pluginId: string; message: string; kind: string };
  'plugin:player:control': {
    pluginId: string;
    kind: 'play' | 'pause' | 'toggle' | 'seek' | 'setRate' | 'setVolume' | 'toggleMute';
    value: number | null;
  };
};

export type PluginContext = {
  manifest: PluginManifest;
  events: {
    on<K extends keyof StandardPluginEventMap>(
      name: K,
      handler: (payload: StandardPluginEventMap[K]) => void,
    ): () => void;
    on(name: string, handler: (payload: unknown) => void): () => void;
    emit(name: string, payload: unknown): void;
  };
  settings: {
    register(def: PluginSettingDef): void;
    get(key: string): Promise<unknown>;
    set(key: string, value: string): Promise<void>;
  };
  nav: { addPage(entry: PluginNavEntry): void };
  items: { addAction(action: PluginItemAction): void };
  player: {
    addAction(action: PluginPlayerAction): void;
    getState(): PlayerObservedState;
    play(): Promise<void>;
    pause(): Promise<void>;
    toggle(): Promise<void>;
    seek(toSec: number): Promise<void>;
    setRate(rate: number): Promise<void>;
    setVolume(vol: number): Promise<void>;
    toggleMute(): Promise<void>;
  };
  commands: {
    register(cmd: PluginCommand): void;
  };
  pages: {
    register(subpath: string, render: PluginPageRenderer): void;
  };
  ui: {
    toast(message: string, kind?: 'info' | 'ok' | 'warn' | 'error'): void;
  };
  invoke(action: string, payload?: unknown): Promise<unknown>;
  log: {
    info: (...args: unknown[]) => void;
    warn: (...args: unknown[]) => void;
    error: (...args: unknown[]) => void;
  };
};

export type PluginModule = {
  activate?: (ctx: PluginContext) => void | Promise<void>;
  deactivate?: () => void | Promise<void>;
};
