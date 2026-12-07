import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import * as bus from './eventBus';
import * as loader from './loader';
import { pluginListInstalled, pluginSetEnabled } from './api';
import { getBool } from '$lib/stores/settings.svelte';

let bootstrapped = false;
let bootstrapping = false;
let bridgeUnlisten: UnlistenFn | null = null;

type RustEventEnvelope = {
  name: string;
  payload: unknown;
};

async function ensureEventBridge(): Promise<void> {
  if (bridgeUnlisten) return;
  try {
    bridgeUnlisten = await listen<RustEventEnvelope>('nndd:plugin:event', (ev) => {
      const env = ev.payload;
      if (env && typeof env === 'object' && typeof env.name === 'string') {
        bus.emit(env.name, env.payload);
      }
    });
  } catch (e) {
    console.error('[plugin] failed to attach event bridge:', e);
  }
}

export async function bootstrapPluginHost(): Promise<void> {
  if (bootstrapped || bootstrapping) return;
  bootstrapping = true;
  try {
    if (!getBool('plugins.enabled')) {
      bootstrapped = true;
      return;
    }

    await ensureEventBridge();

    let installed: Awaited<ReturnType<typeof pluginListInstalled>>;
    try {
      installed = await pluginListInstalled();
    } catch (e) {
      console.error('[plugin] failed to list installed:', e);
      return;
    }

    bootstrapped = true;
    for (const info of installed) {
      if (!info.enabled) continue;
      try {
        await loader.loadPlugin(info);
      } catch (e) {
        console.error(`[plugin] load threw for ${info.pluginId}:`, e);
      }
    }
  } finally {
    bootstrapping = false;
  }
}

export async function enablePlugin(info: import('./types').PluginInfo): Promise<void> {
  if (!getBool('plugins.enabled')) {
    throw new Error(
      'プラグイン機構が無効化されています (設定 → 高度な設定 → プラグイン機構を有効にする)。',
    );
  }
  await ensureEventBridge();
  await pluginSetEnabled(info.pluginId, true);
  await loader.loadPlugin({ ...info, enabled: true });
  const state = loader.getLoadState(info.pluginId);
  if (state?.state === 'failed') {
    try {
      await pluginSetEnabled(info.pluginId, false);
    } catch (e) {
      console.error(`[plugin] enable rollback failed for ${info.pluginId}:`, e);
    }
    throw new Error(`プラグインの読み込みに失敗しました: ${state.error ?? 'unknown error'}`);
  }
}

export async function disablePlugin(pluginId: string): Promise<void> {
  if (getBool('plugins.enabled')) {
    await ensureEventBridge();
  }
  await pluginSetEnabled(pluginId, false);
  await loader.unloadPlugin(pluginId);
}

export function _resetForTests(): void {
  bootstrapped = false;
  bootstrapping = false;
  if (bridgeUnlisten) {
    try {
      bridgeUnlisten();
    } catch {
      /* noop */
    }
    bridgeUnlisten = null;
  }
}
