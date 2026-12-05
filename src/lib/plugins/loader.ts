import { convertFileSrc } from '@tauri-apps/api/core';
import * as bus from './eventBus';
import * as registry from './registry';
import { pluginInvoke } from './api';
import { getPlayerState } from './playerState.svelte';
import { showToast } from '$lib/toastStore.svelte';
import type {
  PluginCommand,
  PluginContext,
  PluginInfo,
  PluginItemAction,
  PluginManifest,
  PluginModule,
  PluginNavEntry,
  PluginPageRenderer,
  PluginPlayerAction,
  PluginSettingDef,
} from './types';

const loadedModules = new Map<string, PluginModule>();

export type LoadState = 'loaded' | 'failed';
const loadStates = new Map<string, { state: LoadState; error?: string }>();

const activationsInFlight = new Map<string, Promise<void>>();

export const RESERVED_HOST_EVENT_NAMES: ReadonlySet<string> = new Set([
  'plugin:player:control',
  'notify:toast',
  'download:start',
  'download:complete',
  'download:error',
  'player:play',
  'player:pause',
  'player:time',
  'player:ended',
]);

export function getLoadState(pluginId: string): { state: LoadState; error?: string } | undefined {
  return loadStates.get(pluginId);
}

function buildContext(info: PluginInfo): PluginContext {
  const manifest: PluginManifest = {
    id: info.pluginId,
    name: info.name,
    version: info.version,
    entry: info.entry,
    description: info.description ?? null,
    author: info.author ?? null,
    homepage: info.homepage ?? null,
    permissions: info.permissions,
  };
  const pid = info.pluginId;
  const logTag = `[plugin:${pid}]`;
  const settingsPrefix = `plugin:${pid}:`;
  const playerCmd = (kind: string, value?: number) =>
    pluginInvoke(pid, 'player.command', { kind, value: value ?? null }) as Promise<unknown>;
  return {
    manifest,
    events: {
      on(name: string, handler: (payload: never) => void) {
        return bus.on(pid, name, handler as (p: unknown) => void);
      },
      emit(name: string, payload: unknown) {
        if (RESERVED_HOST_EVENT_NAMES.has(name)) {
          console.warn(
            logTag,
            `events.emit rejected: ${name} は host 予約イベント (Rust dispatcher のみが発火可能)`,
          );
          return;
        }
        bus.emit(name, payload);
      },
    },
    settings: {
      register(def: PluginSettingDef) {
        if (!def.key.startsWith(settingsPrefix)) {
          console.warn(logTag, 'settings.register rejected: key must start with', settingsPrefix);
          return;
        }
        registry.addSetting(pid, def);
      },
      get(key: string) {
        return pluginInvoke(pid, 'settings.get', { key });
      },
      set(key: string, value: string) {
        return pluginInvoke(pid, 'settings.set', { key, value }) as Promise<void>;
      },
    },
    nav: {
      addPage(entry: PluginNavEntry) {
        registry.addNav(pid, entry);
      },
    },
    items: {
      addAction(action: PluginItemAction) {
        registry.addItemAction(pid, action);
      },
    },
    player: {
      addAction(action: PluginPlayerAction) {
        registry.addPlayerAction(pid, action);
      },
      getState() {
        return getPlayerState();
      },
      play() {
        return playerCmd('play') as Promise<void>;
      },
      pause() {
        return playerCmd('pause') as Promise<void>;
      },
      toggle() {
        return playerCmd('toggle') as Promise<void>;
      },
      seek(toSec: number) {
        return playerCmd('seek', toSec) as Promise<void>;
      },
      setRate(rate: number) {
        return playerCmd('setRate', rate) as Promise<void>;
      },
      setVolume(vol: number) {
        return playerCmd('setVolume', vol) as Promise<void>;
      },
      toggleMute() {
        return playerCmd('toggleMute') as Promise<void>;
      },
    },
    commands: {
      register(cmd: PluginCommand) {
        if (!info.permissions.includes('commands')) {
          console.warn(
            logTag,
            'commands.register rejected: manifest.permissions に "commands" がありません',
          );
          return;
        }
        if (cmd.id.startsWith('app.')) {
          console.warn(logTag, 'commands.register rejected: id `app.*` is reserved');
          return;
        }
        registry.addCommand(pid, cmd);
      },
    },
    pages: {
      register(subpath: string, render: PluginPageRenderer) {
        registry.addPage(pid, subpath, render);
      },
    },
    ui: {
      toast(message: string, kind = 'info') {
        const k: 'info' | 'ok' | 'warn' | 'error' =
          kind === 'ok' || kind === 'warn' || kind === 'error' ? kind : 'info';
        showToast(message, k, { pluginId: pid });
      },
    },
    invoke(action: string, payload?: unknown) {
      return pluginInvoke(pid, action, payload ?? null);
    },
    log: {
      info: (...args: unknown[]) => console.info(logTag, ...args),
      warn: (...args: unknown[]) => console.warn(logTag, ...args),
      error: (...args: unknown[]) => console.error(logTag, ...args),
    },
  };
}

export async function loadPlugin(info: PluginInfo): Promise<void> {
  const pid = info.pluginId;
  const task = (async () => {
    try {
      const assetUrl = convertFileSrc(info.entryAbsPath);
      const sep = assetUrl.includes('?') ? '&' : '?';
      const cacheBust = `${assetUrl}${sep}v=${info.updatedAt ?? Date.now()}`;
      const mod = (await import(/* @vite-ignore */ cacheBust)) as PluginModule;
      if (!activationsInFlight.has(pid)) {
        return;
      }
      loadedModules.set(pid, mod);
      if (typeof mod.activate === 'function') {
        await mod.activate(buildContext(info));
      }
      if (!activationsInFlight.has(pid)) {
        return;
      }
      loadStates.set(pid, { state: 'loaded' });
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      registry.removeAllByPlugin(pid);
      bus.offAllByOwner(pid);
      loadedModules.delete(pid);
      loadStates.set(pid, { state: 'failed', error: msg });
      console.error(`[plugin] failed to load ${pid}:`, e);
    }
  })();
  activationsInFlight.set(pid, task);
  try {
    await task;
  } finally {
    if (activationsInFlight.get(pid) === task) {
      activationsInFlight.delete(pid);
    }
  }
}

export async function unloadPlugin(pluginId: string): Promise<void> {
  const inflight = activationsInFlight.get(pluginId);
  activationsInFlight.delete(pluginId);
  if (inflight) {
    try {
      await inflight;
    } catch {
      /* loadPlugin 側で catch 済み */
    }
  }
  const mod = loadedModules.get(pluginId);
  loadedModules.delete(pluginId);
  loadStates.delete(pluginId);
  registry.removeAllByPlugin(pluginId);
  bus.offAllByOwner(pluginId);
  if (mod && typeof mod.deactivate === 'function') {
    try {
      await mod.deactivate();
    } catch (e) {
      console.error(`[plugin] deactivate of ${pluginId} threw:`, e);
    }
  }
}

export function _resetForTests(): void {
  loadedModules.clear();
  loadStates.clear();
  activationsInFlight.clear();
}
