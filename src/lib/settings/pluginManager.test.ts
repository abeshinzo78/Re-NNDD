import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import type { PluginInfo } from '$lib/plugins/types';

const mocks = vi.hoisted(() => ({
  openDialog: vi.fn(),
  pluginInstallFromZip: vi.fn(),
  pluginListInstalled: vi.fn(),
  pluginUninstall: vi.fn(),
  enablePlugin: vi.fn(),
  disablePlugin: vi.fn(),
  setRawSetting: vi.fn(),
  resetRawSetting: vi.fn(),
}));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: mocks.openDialog }));
vi.mock('$lib/plugins/api', () => ({
  pluginInstallFromZip: mocks.pluginInstallFromZip,
  pluginListInstalled: mocks.pluginListInstalled,
  pluginUninstall: mocks.pluginUninstall,
}));
vi.mock('$lib/plugins/host', () => ({
  enablePlugin: mocks.enablePlugin,
  disablePlugin: mocks.disablePlugin,
}));
vi.mock('$lib/stores/settings.svelte', () => ({
  setRawSetting: mocks.setRawSetting,
  resetRawSetting: mocks.resetRawSetting,
}));

import { PluginManager } from './pluginManager.svelte';

const info = { pluginId: 'hello', name: 'Hello', version: '1.0.0', enabled: true } as PluginInfo;

let pm: PluginManager;

beforeEach(() => {
  for (const fn of Object.values(mocks)) fn.mockReset();
  mocks.pluginListInstalled.mockResolvedValue([info]);
  pm = new PluginManager();
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('PluginManager', () => {
  test('refresh loads the installed plugins', async () => {
    await pm.refresh();
    expect(pm.list).toEqual([info]);
    expect(pm.loaded).toBe(true);
  });

  test('refresh failure is reported', async () => {
    mocks.pluginListInstalled.mockRejectedValue('boom');
    await pm.refresh();
    expect(pm.loaded).toBe(false);
    expect(pm.message).toEqual({ kind: 'error', text: 'プラグイン一覧の取得失敗: boom' });
  });

  test('toggle enables a plugin', async () => {
    await pm.toggle(info, true);
    expect(mocks.enablePlugin).toHaveBeenCalledWith(info);
    expect(pm.busyId).toBeNull();
    expect(pm.message).toEqual({
      kind: 'ok',
      text: 'Hello を有効化しました (リロードで反映されることがあります)',
    });
  });

  test('uninstall does nothing unless confirmed', async () => {
    vi.stubGlobal('confirm', () => false);
    await pm.uninstall(info);
    expect(mocks.pluginUninstall).not.toHaveBeenCalled();
  });

  test('uninstall waits for the asynchronous confirm of the Tauri dialog plugin', async () => {
    vi.stubGlobal('confirm', async () => false);
    await pm.uninstall(info);
    expect(mocks.pluginUninstall).not.toHaveBeenCalled();
    vi.stubGlobal('confirm', async () => true);
    await pm.uninstall(info);
    expect(mocks.pluginUninstall).toHaveBeenCalledWith('hello');
  });

  test('uninstall disables an enabled plugin first', async () => {
    vi.stubGlobal('confirm', () => true);
    await pm.uninstall(info);
    expect(mocks.disablePlugin).toHaveBeenCalledWith('hello');
    expect(mocks.pluginUninstall).toHaveBeenCalledWith('hello');
    expect(pm.message).toEqual({ kind: 'ok', text: 'Hello をアンインストールしました' });
  });

  test('uninstall stops when disabling fails', async () => {
    vi.stubGlobal('confirm', () => true);
    mocks.disablePlugin.mockRejectedValue('locked');
    await pm.uninstall(info);
    expect(mocks.pluginUninstall).not.toHaveBeenCalled();
    expect(pm.busyId).toBeNull();
    expect(pm.message).toEqual({
      kind: 'error',
      text: '無効化に失敗したためアンインストールを中止しました: locked',
    });
  });

  test('installFromZip does nothing when the dialog is cancelled', async () => {
    mocks.openDialog.mockResolvedValue(null);
    await pm.installFromZip();
    expect(mocks.pluginInstallFromZip).not.toHaveBeenCalled();
    expect(pm.message).toBeNull();
  });

  test('installFromZip installs the chosen file', async () => {
    mocks.openDialog.mockResolvedValue('/tmp/hello.zip');
    mocks.pluginInstallFromZip.mockResolvedValue(info);
    await pm.installFromZip();
    expect(mocks.openDialog).toHaveBeenCalledWith({
      multiple: false,
      directory: false,
      filters: [{ name: 'Plugin ZIP', extensions: ['zip'] }],
    });
    expect(mocks.pluginInstallFromZip).toHaveBeenCalledWith('/tmp/hello.zip', false);
    expect(pm.message?.kind).toBe('ok');
    expect(pm.list).toEqual([info]);
  });

  test('installFromZip replaces the plugin with the ZIP that was confirmed', async () => {
    vi.stubGlobal('confirm', () => true);
    mocks.openDialog
      .mockResolvedValueOnce('/tmp/hello.zip')
      .mockResolvedValueOnce('/tmp/other.zip');
    mocks.pluginInstallFromZip
      .mockRejectedValueOnce('plugin already installed')
      .mockResolvedValueOnce(info);
    await pm.installFromZip();
    expect(mocks.openDialog).toHaveBeenCalledTimes(1);
    expect(mocks.pluginInstallFromZip.mock.calls).toEqual([
      ['/tmp/hello.zip', false],
      ['/tmp/hello.zip', true],
    ]);
    expect(pm.message).toEqual({ kind: 'ok', text: 'Hello を上書きインストールしました' });
  });

  test('installFromZip keeps the installed plugin when replacing is declined', async () => {
    vi.stubGlobal('confirm', async () => false);
    mocks.openDialog.mockResolvedValue('/tmp/hello.zip');
    mocks.pluginInstallFromZip.mockRejectedValueOnce('plugin already installed');
    await pm.installFromZip();
    expect(mocks.pluginInstallFromZip).toHaveBeenCalledTimes(1);
    expect(mocks.openDialog).toHaveBeenCalledTimes(1);
  });

  test('installFromZip reports other failures', async () => {
    mocks.openDialog.mockResolvedValue('/tmp/hello.zip');
    mocks.pluginInstallFromZip.mockRejectedValue('bad zip');
    await pm.installFromZip();
    expect(pm.message).toEqual({ kind: 'error', text: 'インストール失敗: bad zip' });
  });

  test('plugin setting failures are reported', async () => {
    mocks.setRawSetting.mockRejectedValue('x');
    await pm.changeSetting('plugin.hello.a', '1');
    expect(pm.message).toEqual({ kind: 'error', text: 'プラグイン設定の保存失敗: x' });
    mocks.resetRawSetting.mockRejectedValue('y');
    await pm.resetSetting('plugin.hello.a');
    expect(pm.message).toEqual({ kind: 'error', text: 'プラグイン設定のリセット失敗: y' });
  });
});
