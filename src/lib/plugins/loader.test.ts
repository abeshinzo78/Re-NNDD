// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from 'vitest';
import * as bus from './eventBus';
import * as registry from './registry';

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: (p: string) => p,
}));

vi.mock('./api', () => ({
  pluginListInstalled: vi.fn(),
  pluginInstallFromZip: vi.fn(),
  pluginUninstall: vi.fn(),
  pluginSetEnabled: vi.fn(),
  pluginGetManifest: vi.fn(),
  pluginInvoke: vi.fn(async () => null),
}));

import * as loader from './loader';
import type { PluginInfo } from './types';

const baseInfo = (id: string): PluginInfo => ({
  pluginId: id,
  name: id,
  version: '0.1.0',
  enabled: true,
  entry: 'index.js',
  entryAbsPath: `/fake/${id}/index.js`,
  permissions: [],
  installedAt: 0,
  updatedAt: 0,
});

beforeEach(() => {
  bus._resetForTests();
  registry.clearAll();
  loader._resetForTests();
  vi.clearAllMocks();
});

describe('RESERVED_HOST_EVENT_NAMES', () => {
  it('contains the player.control event used by Player.svelte', () => {
    expect(loader.RESERVED_HOST_EVENT_NAMES.has('plugin:player:control')).toBe(true);
  });

  it('contains all standard host-emitted events to prevent plugin spoofing', () => {
    for (const name of [
      'notify:toast',
      'download:start',
      'download:complete',
      'download:error',
      'player:play',
      'player:pause',
      'player:time',
      'player:ended',
    ]) {
      expect(loader.RESERVED_HOST_EVENT_NAMES.has(name)).toBe(true);
    }
  });

  it('does not include arbitrary plugin namespaces', () => {
    expect(loader.RESERVED_HOST_EVENT_NAMES.has('custom:my-event')).toBe(false);
    expect(loader.RESERVED_HOST_EVENT_NAMES.has('plugin:my-data')).toBe(false);
  });
});

describe('loader.loadPlugin', () => {
  it('records failed state when dynamic import rejects', async () => {
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const info = baseInfo('p.failed');
    await loader.loadPlugin(info);
    const state = loader.getLoadState(info.pluginId);
    expect(state?.state).toBe('failed');
    expect(errorSpy).toHaveBeenCalled();
    errorSpy.mockRestore();
  });

  it('unloadPlugin clears registry contributions and bus listeners for that plugin', async () => {
    registry.addNav('p.x', { href: '/p.x', label: 'X' });
    bus.on('p.x', 'evt', () => undefined);
    expect(registry.pluginNavEntries()).toHaveLength(1);
    expect(bus._handlerCount()).toBe(1);
    await loader.unloadPlugin('p.x');
    expect(registry.pluginNavEntries()).toHaveLength(0);
    expect(bus._handlerCount()).toBe(0);
  });

  it('failed load rolls back partial contributions and listeners', async () => {
    const errSpy = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const info = baseInfo('p.rollback');
    registry.addNav('p.other', { href: '/other', label: 'O' });
    registry.addNav('p.rollback', { href: '/r', label: 'R' });
    bus.on('p.rollback', 'evt', () => undefined);
    expect(registry.pluginNavEntries()).toHaveLength(2);
    expect(bus._handlerCount()).toBe(1);
    await loader.loadPlugin(info);
    expect(loader.getLoadState('p.rollback')?.state).toBe('failed');
    expect(registry.pluginNavEntries()).toEqual([{ href: '/other', label: 'O' }]);
    expect(bus._handlerCount()).toBe(0);
    errSpy.mockRestore();
  });
});
