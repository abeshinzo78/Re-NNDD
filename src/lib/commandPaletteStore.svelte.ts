import { goto } from '$app/navigation';
import { getStr, setSetting } from '$lib/stores/settings.svelte';
import type { PluginCommand } from '$lib/plugins/types';

export type BuiltinCommand = PluginCommand;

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

const nav = (key: string, title: string, keywords: string[], path = `/${key}`): BuiltinCommand => ({
  id: `app.nav.${key}`,
  title,
  keywords,
  handler: () => goto(path),
});

export const BUILTIN_COMMANDS: BuiltinCommand[] = [
  nav('home', 'ホームへ移動', ['home', 'top'], '/'),
  nav('library', 'ローカルライブラリへ移動', ['library', 'local']),
  nav('ranking', 'ランキングへ移動', ['ranking']),
  nav('search', '検索へ移動', ['search']),
  nav('playlists', 'プレイリストへ移動', ['playlist']),
  nav('downloads', 'ダウンロードへ移動', ['download', 'dl']),
  nav('history', '視聴履歴へ移動', ['history']),
  nav('ng', 'NG 管理へ移動', ['ng', 'mute']),
  nav('settings', '設定へ移動', ['settings', 'config', 'preferences']),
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
  const best = (title: string, other: number, keywords?: string[]) =>
    Math.max(
      scoreMatch(title, query),
      other,
      (keywords ?? []).reduce((a, k) => Math.max(a, scoreMatch(k, query)), 0),
    );
  const scored: { entry: CommandEntry; score: number }[] = [];
  for (const b of builtins) {
    const score = best(b.title, scoreMatch(b.id, query), b.keywords);
    if (score > 0) scored.push({ entry: { ...b, source: 'builtin' }, score: score + 50 });
  }
  for (const p of pluginCmds) {
    const score = best(p.title, p.hint ? scoreMatch(p.hint, query) : 0, p.keywords);
    if (score > 0) scored.push({ entry: { ...p, source: 'plugin' }, score });
  }
  return scored.sort((a, b) => b.score - a.score).map((s) => s.entry);
}
