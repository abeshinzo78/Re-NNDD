import { goto } from '$app/navigation';
import { getStr, setSetting } from '$lib/stores/settings.svelte';
import type { PluginCommand } from '$lib/plugins/types';

export type BuiltinCommand = {
  id: string;
  title: string;
  hint?: string;
  keywords?: string[];
  handler: () => void | Promise<void>;
};

let open = $state(false);

export function isPaletteOpen(): boolean {
  return open;
}

export function openPalette(): void {
  open = true;
}

export function closePalette(): void {
  open = false;
}

export function togglePalette(): void {
  open = !open;
}

export const BUILTIN_COMMANDS: BuiltinCommand[] = [
  {
    id: 'app.nav.home',
    title: 'ホームへ移動',
    keywords: ['home', 'top'],
    handler: () => goto('/'),
  },
  {
    id: 'app.nav.library',
    title: 'ローカルライブラリへ移動',
    keywords: ['library', 'local'],
    handler: () => goto('/library'),
  },
  {
    id: 'app.nav.ranking',
    title: 'ランキングへ移動',
    keywords: ['ranking'],
    handler: () => goto('/ranking'),
  },
  {
    id: 'app.nav.search',
    title: '検索へ移動',
    keywords: ['search'],
    handler: () => goto('/search'),
  },
  {
    id: 'app.nav.playlists',
    title: 'プレイリストへ移動',
    keywords: ['playlist'],
    handler: () => goto('/playlists'),
  },
  {
    id: 'app.nav.downloads',
    title: 'ダウンロードへ移動',
    keywords: ['download', 'dl'],
    handler: () => goto('/downloads'),
  },
  {
    id: 'app.nav.history',
    title: '視聴履歴へ移動',
    keywords: ['history'],
    handler: () => goto('/history'),
  },
  {
    id: 'app.nav.ng',
    title: 'NG 管理へ移動',
    keywords: ['ng', 'mute'],
    handler: () => goto('/ng'),
  },
  {
    id: 'app.nav.settings',
    title: '設定へ移動',
    keywords: ['settings', 'config', 'preferences'],
    handler: () => goto('/settings'),
  },
  {
    id: 'app.theme.toggle',
    title: 'テーマを切替 (ダーク ⇔ ニコニコクラシック)',
    keywords: ['theme', 'dark', 'classic', 'light'],
    handler: async () => {
      const cur = getStr('appearance.theme');
      const next = cur === 'dark' ? 'niconico-classic' : 'dark';
      await setSetting('appearance.theme', next);
    },
  },
];

export function scoreMatch(haystack: string, needle: string): number {
  if (needle.length === 0) return 1;
  const h = haystack.toLowerCase();
  const n = needle.toLowerCase();
  if (h === n) return 1000;
  const idx = h.indexOf(n);
  if (idx >= 0) {
    let s = 200 - idx;
    if (idx === 0) s += 200;
    if (idx > 0 && /\s|-|_|:|\.|\//.test(h[idx - 1])) s += 100;
    return Math.max(1, s);
  }
  let hi = 0;
  let ni = 0;
  while (hi < h.length && ni < n.length) {
    if (h[hi] === n[ni]) ni++;
    hi++;
  }
  if (ni === n.length) return 1;
  return 0;
}

export type CommandEntry =
  | (BuiltinCommand & { source: 'builtin' })
  | (PluginCommand & { source: 'plugin'; pluginId: string });

export function rankCommands(
  query: string,
  builtins: BuiltinCommand[],
  pluginCmds: (PluginCommand & { pluginId: string })[],
): CommandEntry[] {
  const scored: { entry: CommandEntry; score: number }[] = [];
  for (const b of builtins) {
    const sTitle = scoreMatch(b.title, query);
    const sId = scoreMatch(b.id, query);
    const sKw = (b.keywords ?? []).reduce((a, k) => Math.max(a, scoreMatch(k, query)), 0);
    const score = Math.max(sTitle, sId, sKw);
    if (score > 0) scored.push({ entry: { ...b, source: 'builtin' }, score: score + 50 });
  }
  for (const p of pluginCmds) {
    const sTitle = scoreMatch(p.title, query);
    const sHint = p.hint ? scoreMatch(p.hint, query) : 0;
    const sKw = (p.keywords ?? []).reduce((a, k) => Math.max(a, scoreMatch(k, query)), 0);
    const score = Math.max(sTitle, sHint, sKw);
    if (score > 0) scored.push({ entry: { ...p, source: 'plugin' }, score });
  }
  scored.sort((a, b) => b.score - a.score);
  return scored.map((s) => s.entry);
}
