import { invoke } from '@tauri-apps/api/core';
import type { PluginInfo } from './types';

export const pluginListInstalled = () => invoke<PluginInfo[]>('plugin_list_installed');
export const pluginInstallFromZip = (path: string, replace: boolean) =>
  invoke<PluginInfo>('plugin_install_from_zip', { path, replace });
export const pluginUninstall = (id: string) => invoke<void>('plugin_uninstall', { id });
export const pluginSetEnabled = (id: string, enabled: boolean) =>
  invoke<void>('plugin_set_enabled', { id, enabled });
export const pluginInvoke = (pluginId: string, action: string, payload: unknown) =>
  invoke<unknown>('plugin_invoke', { pluginId, action, payload });
