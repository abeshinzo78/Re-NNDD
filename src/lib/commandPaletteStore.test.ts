// @vitest-environment jsdom
import { describe, expect, it, vi } from 'vitest';

vi.mock('$app/navigation', () => ({ goto: vi.fn() }));
vi.mock('$lib/stores/settings.svelte', () => ({
  getStr: vi.fn(() => 'dark'),
  setSetting: vi.fn(async () => undefined),
}));

import { BUILTIN_COMMANDS, rankCommands, scoreMatch } from './commandPaletteStore.svelte';
import type { PluginCommand } from '$lib/plugins/types';

describe('scoreMatch', () => {
  it('empty query matches everything (returns 1)', () => {
    expect(scoreMatch('Hello World', '')).toBe(1);
  });

  it('exact match returns 1000 (highest)', () => {
    expect(scoreMatch('Hello', 'Hello')).toBe(1000);
    expect(scoreMatch('foo', 'FOO')).toBe(1000);
  });

  it('prefix match scores higher than middle match', () => {
    expect(scoreMatch('foobar baz', 'foo')).toBeGreaterThan(scoreMatch('xyz foo', 'foo'));
  });

  it('word boundary boosts (after space/hyphen/_/etc.)', () => {
    const after = scoreMatch('xyz foobar', 'foobar');
    const inside = scoreMatch('zfoobarz', 'foobar');
    expect(after).toBeGreaterThan(inside);
  });

  it('returns 0 for non-substring non-subsequence', () => {
    expect(scoreMatch('abc', 'xyz')).toBe(0);
  });

  it('returns positive (1) for subsequence-only match', () => {
    expect(scoreMatch('abcdefg', 'ace')).toBeGreaterThan(0);
  });
});

describe('rankCommands', () => {
  it('builtin commands appear with builtin source tag', () => {
    const result = rankCommands('home', BUILTIN_COMMANDS, []);
    expect(result.length).toBeGreaterThan(0);
    expect(result.every((r) => r.source === 'builtin')).toBe(true);
  });

  it('plugin commands are tagged plugin and carry pluginId', () => {
    const plugins: (PluginCommand & { pluginId: string })[] = [
      {
        pluginId: 'p.test',
        id: 'p.test.greet',
        title: 'Greet user',
        handler: () => undefined,
      },
    ];
    const result = rankCommands('greet', BUILTIN_COMMANDS, plugins);
    const pluginHit = result.find((r) => r.source === 'plugin');
    expect(pluginHit).toBeDefined();
    if (pluginHit && pluginHit.source === 'plugin') {
      expect(pluginHit.pluginId).toBe('p.test');
    }
  });

  it('builtin gets +50 boost over plugin with equal title score', () => {
    const plugins: (PluginCommand & { pluginId: string })[] = [
      { pluginId: 'p.x', id: 'p.x.home', title: 'ホームへ移動', handler: () => undefined },
    ];
    const result = rankCommands('ホーム', BUILTIN_COMMANDS, plugins);
    expect(result[0].source).toBe('builtin');
  });

  it('zero-score entries are filtered out', () => {
    const result = rankCommands('zzz-no-such-command', BUILTIN_COMMANDS, []);
    expect(result).toEqual([]);
  });

  it('keyword matches even when title does not', () => {
    const result = rankCommands('search', BUILTIN_COMMANDS, []);
    expect(result.some((r) => r.id === 'app.nav.search')).toBe(true);
  });
});
