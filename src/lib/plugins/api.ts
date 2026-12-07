import { invoke } from '@tauri-apps/api/core';
import type { PluginInfo, PluginManifest } from './types';

export function pluginListInstalled(): Promise<PluginInfo[]> {
  return invoke<PluginInfo[]>('plugin_list_installed');
}

export function pluginGetManifest(id: string): Promise<PluginManifest | null> {
  return invoke<PluginManifest | null>('plugin_get_manifest', { id });
}

export function pluginInstallFromZip(path: string, replace: boolean): Promise<PluginInfo> {
  return invoke<PluginInfo>('plugin_install_from_zip', { path, replace });
}

export function pluginUninstall(id: string): Promise<void> {
  return invoke<void>('plugin_uninstall', { id });
}

export function pluginSetEnabled(id: string, enabled: boolean): Promise<void> {
  return invoke<void>('plugin_set_enabled', { id, enabled });
}

export function pluginInvoke(pluginId: string, action: string, payload: unknown): Promise<unknown> {
  return invoke<unknown>('plugin_invoke', { pluginId, action, payload });
}
