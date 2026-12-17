import { SvelteMap } from 'svelte/reactivity';
import type {
  PluginCommand,
  PluginItemAction,
  PluginNavEntry,
  PluginPageRenderer,
  PluginPlayerAction,
  PluginSettingDef,
} from './types';

type Bucket<T> = SvelteMap<string, T[]>;

const navByPlugin: Bucket<PluginNavEntry> = new SvelteMap();
const settingsByPlugin: Bucket<PluginSettingDef> = new SvelteMap();
const itemActionsByPlugin: Bucket<PluginItemAction> = new SvelteMap();
const playerActionsByPlugin: Bucket<PluginPlayerAction> = new SvelteMap();
const commandsByPlugin: Bucket<PluginCommand> = new SvelteMap();

const pagesByPlugin: SvelteMap<string, SvelteMap<string, PluginPageRenderer>> = new SvelteMap();

const ALL = [
  navByPlugin,
  settingsByPlugin,
  itemActionsByPlugin,
  playerActionsByPlugin,
  commandsByPlugin,
  pagesByPlugin,
];

const flatten = <T>(b: Bucket<T>): T[] => [...b.values()].flat();

const addTo = <T>(b: Bucket<T>, pluginId: string, item: T): void =>
  void b.set(pluginId, [...(b.get(pluginId) ?? []), item]);

const pageKey = (subpath: string) => subpath.replace(/^\/+/, '');

export const addNav = (pluginId: string, entry: PluginNavEntry) =>
  addTo(navByPlugin, pluginId, entry);
export const addSetting = (pluginId: string, def: PluginSettingDef) =>
  addTo(settingsByPlugin, pluginId, def);
export const addItemAction = (pluginId: string, action: PluginItemAction) =>
  addTo(itemActionsByPlugin, pluginId, action);
export const addPlayerAction = (pluginId: string, action: PluginPlayerAction) =>
  addTo(playerActionsByPlugin, pluginId, action);
export const addCommand = (pluginId: string, cmd: PluginCommand) =>
  void commandsByPlugin.set(pluginId, [
    ...(commandsByPlugin.get(pluginId) ?? []).filter((c) => c.id !== cmd.id),
    cmd,
  ]);
export function addPage(pluginId: string, subpath: string, render: PluginPageRenderer): void {
  let inner = pagesByPlugin.get(pluginId);
  if (!inner) pagesByPlugin.set(pluginId, (inner = new SvelteMap()));
  inner.set(pageKey(subpath), render);
}

export const removeAllByPlugin = (pluginId: string): void => ALL.forEach((m) => m.delete(pluginId));
export const clearAll = (): void => ALL.forEach((m) => m.clear());

export const pluginNavEntries = () => flatten(navByPlugin);
export const pluginSettingDefs = () => flatten(settingsByPlugin);
export const pluginItemActions = () => flatten(itemActionsByPlugin);
export const pluginPlayerActions = () => flatten(playerActionsByPlugin);
export const pluginCommands = (): (PluginCommand & { pluginId: string })[] =>
  [...commandsByPlugin.entries()].flatMap(([pluginId, arr]) =>
    arr.map((c) => ({ ...c, pluginId })),
  );
export function pluginPage(pluginId: string, subpath: string): PluginPageRenderer | null {
  const inner = pagesByPlugin.get(pluginId);
  return inner ? (inner.get(pageKey(subpath)) ?? inner.get('') ?? null) : null;
}

export const _counts = () => ({
  nav: pluginNavEntries().length,
  settings: pluginSettingDefs().length,
  items: pluginItemActions().length,
  player: pluginPlayerActions().length,
  commands: pluginCommands().length,
  pages: [...pagesByPlugin.values()].reduce((n, m) => n + m.size, 0),
});
