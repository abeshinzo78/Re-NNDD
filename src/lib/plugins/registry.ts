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

function flatten<T>(b: Bucket<T>): T[] {
  const out: T[] = [];
  for (const arr of b.values()) out.push(...arr);
  return out;
}

function addTo<T>(b: Bucket<T>, pluginId: string, item: T): void {
  const prev = b.get(pluginId) ?? [];
  b.set(pluginId, [...prev, item]);
}

export function addNav(pluginId: string, entry: PluginNavEntry): void {
  addTo(navByPlugin, pluginId, entry);
}
export function addSetting(pluginId: string, def: PluginSettingDef): void {
  addTo(settingsByPlugin, pluginId, def);
}
export function addItemAction(pluginId: string, action: PluginItemAction): void {
  addTo(itemActionsByPlugin, pluginId, action);
}
export function addPlayerAction(pluginId: string, action: PluginPlayerAction): void {
  addTo(playerActionsByPlugin, pluginId, action);
}
export function addCommand(pluginId: string, cmd: PluginCommand): void {
  const prev = commandsByPlugin.get(pluginId) ?? [];
  const filtered = prev.filter((c) => c.id !== cmd.id);
  commandsByPlugin.set(pluginId, [...filtered, cmd]);
}
export function addPage(pluginId: string, subpath: string, render: PluginPageRenderer): void {
  const key = subpath.replace(/^\/+/, '');
  let inner = pagesByPlugin.get(pluginId);
  if (!inner) {
    inner = new SvelteMap();
    pagesByPlugin.set(pluginId, inner);
  }
  inner.set(key, render);
}

export function removeAllByPlugin(pluginId: string): void {
  navByPlugin.delete(pluginId);
  settingsByPlugin.delete(pluginId);
  itemActionsByPlugin.delete(pluginId);
  playerActionsByPlugin.delete(pluginId);
  commandsByPlugin.delete(pluginId);
  pagesByPlugin.delete(pluginId);
}

export function clearAll(): void {
  navByPlugin.clear();
  settingsByPlugin.clear();
  itemActionsByPlugin.clear();
  playerActionsByPlugin.clear();
  commandsByPlugin.clear();
  pagesByPlugin.clear();
}

export function pluginNavEntries(): PluginNavEntry[] {
  return flatten(navByPlugin);
}
export function pluginSettingDefs(): PluginSettingDef[] {
  return flatten(settingsByPlugin);
}
export function pluginItemActions(): PluginItemAction[] {
  return flatten(itemActionsByPlugin);
}
export function pluginPlayerActions(): PluginPlayerAction[] {
  return flatten(playerActionsByPlugin);
}
export function pluginCommands(): (PluginCommand & { pluginId: string })[] {
  const out: (PluginCommand & { pluginId: string })[] = [];
  for (const [pid, arr] of commandsByPlugin.entries()) {
    for (const c of arr) out.push({ ...c, pluginId: pid });
  }
  return out;
}
export function pluginPage(pluginId: string, subpath: string): PluginPageRenderer | null {
  const inner = pagesByPlugin.get(pluginId);
  if (!inner) return null;
  const key = subpath.replace(/^\/+/, '');
  return inner.get(key) ?? inner.get('') ?? null;
}

export function _counts(): {
  nav: number;
  settings: number;
  items: number;
  player: number;
  commands: number;
  pages: number;
} {
  let pageCount = 0;
  for (const m of pagesByPlugin.values()) pageCount += m.size;
  return {
    nav: pluginNavEntries().length,
    settings: pluginSettingDefs().length,
    items: pluginItemActions().length,
    player: pluginPlayerActions().length,
    commands: pluginCommands().length,
    pages: pageCount,
  };
}
