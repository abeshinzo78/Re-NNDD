// @vitest-environment jsdom
import { flushSync } from 'svelte';
import { describe, expect, it, vi } from 'vitest';

const api = vi.hoisted(() => ({
  getSettings: vi.fn(async () => ({ 'playback.default_rate': '1.5', 'comment.mode': 'flash' })),
  setSettingRaw: vi.fn(async () => {}),
  deleteSettingRaw: vi.fn(async () => {}),
}));
vi.mock('$lib/api', () => api);

import {
  get,
  getNum,
  isLoaded,
  loadSettings,
  setSetting,
  SETTING_DEFS,
  type SettingDef,
} from './settings.svelte';

describe('loadSettings', () => {
  it('updates readers of isLoaded() when loading finishes', async () => {
    const seen: boolean[] = [];
    const cleanup = $effect.root(() => {
      $effect(() => {
        seen.push(isLoaded());
      });
    });
    flushSync();
    await loadSettings();
    flushSync();
    cleanup();
    expect(seen).toEqual([false, true]);
  });

  it('reads numeric select settings as numbers', async () => {
    await loadSettings();
    expect(get('playback.default_rate')).toBe(1.5);
    expect(getNum('playback.default_rate')).toBe(1.5);
    expect(get('comment.mode')).toBe('flash');
    await setSetting('playback.default_rate', '1.0');
    expect(get('playback.default_rate')).toBe(1);
    await setSetting('playback.default_rate', 'abc');
    expect(get('playback.default_rate')).toBe(1);
    await setSetting('playback.default_rate', '');
    expect(get('playback.default_rate')).toBe(1);
  });
});

describe('loadSettings after a failure', () => {
  it('asks again on the next call and shares one request between concurrent callers', async () => {
    vi.resetModules();
    api.getSettings.mockClear();
    api.getSettings.mockRejectedValueOnce(new Error('db busy'));
    const fresh = await import('./settings.svelte');

    await expect(fresh.loadSettings()).rejects.toThrow('db busy');
    expect(fresh.isLoaded()).toBe(true);

    const first = fresh.loadSettings();
    expect(fresh.loadSettings()).toBe(first);
    await first;
    expect(api.getSettings).toHaveBeenCalledTimes(2);
    expect(fresh.get('playback.default_rate')).toBe(1.5);
  });
});

describe('SETTING_DEFS (regression guard for plugin system)', () => {
  it('has exactly the expected number of built-in settings', () => {
    expect(SETTING_DEFS.length).toBe(30);
  });

  it('keeps the previous comment look by default (HTML5 mode, scale 1, no keepCA)', () => {
    const get = (key: string) =>
      SETTING_DEFS.find((d) => d.key === key) as SettingDef<unknown> | undefined;
    expect(get('comment.mode')?.default).toBe('html5');
    expect(get('comment.mode')?.options?.map((o) => o.value)).toEqual([
      'html5',
      'default',
      'flash',
    ]);
    expect(get('comment.keep_ca')?.default).toBe(false);
    expect(get('comment.scale')?.default).toBe(1.0);
    expect(get('comment.renderer')?.default).toBe('auto');
    for (const key of ['comment.mode', 'comment.keep_ca', 'comment.scale', 'comment.renderer']) {
      expect(get(key)?.section, key).toBe('comment');
    }
  });

  it('shows storyboard previews by default', () => {
    const def = SETTING_DEFS.find((d) => d.key === 'player.storyboard_preview');
    expect(def?.default).toBe(true);
    expect(def?.kind).toBe('bool');
    expect(def?.section).toBe('playback');
  });

  it('keeps the optional niconico integrations off by default', () => {
    for (const key of [
      'ng.niconico_import_enabled',
      'playback.sync_niconico_position',
      'search.suggest_enabled',
      'video.contents_tree_enabled',
    ]) {
      const def = SETTING_DEFS.find((d) => d.key === key);
      expect(def, key).toBeTruthy();
      expect(def?.default, key).toBe(false);
      expect(def?.kind, key).toBe('bool');
      expect(def?.section, key).toBe('niconico');
    }
  });

  it('records views on niconico by default', () => {
    const def = SETTING_DEFS.find((d) => d.key === 'playback.record_niconico_view');
    expect(def).toBeTruthy();
    expect(def?.default).toBe(true);
    expect(def?.kind).toBe('bool');
    expect(def?.section).toBe('playback');
  });

  it('contains the plugins.enabled kill switch', () => {
    const def = SETTING_DEFS.find((d) => d.key === 'plugins.enabled');
    expect(def).toBeTruthy();
    expect(def?.default).toBe(true);
    expect(def?.kind).toBe('bool');
    expect(def?.section).toBe('advanced');
  });

  it('contains the appearance.expand_description toggle (default off)', () => {
    const def = SETTING_DEFS.find((d) => d.key === 'appearance.expand_description');
    expect(def).toBeTruthy();
    expect(def?.default).toBe(false);
    expect(def?.kind).toBe('bool');
    expect(def?.section).toBe('appearance');
  });

  it('all setting keys are unique', () => {
    const keys = SETTING_DEFS.map((d) => d.key);
    expect(new Set(keys).size).toBe(keys.length);
  });

  it('exposes the yt-dlp update settings with keys matching the Rust side', () => {
    const channel = SETTING_DEFS.find((d) => d.key === 'ytdlp.update_channel');
    expect(channel).toBeTruthy();
    expect(channel?.kind).toBe('select');
    expect(channel?.default).toBe('stable');
    expect(channel?.section).toBe('download');
    expect(channel?.options?.map((o) => o.value)).toEqual(['stable', 'nightly']);

    const autoCheck = SETTING_DEFS.find((d) => d.key === 'ytdlp.auto_check');
    expect(autoCheck?.kind).toBe('bool');
    expect(autoCheck?.default).toBe(true);

    const autoInstall = SETTING_DEFS.find((d) => d.key === 'ytdlp.auto_install');
    expect(autoInstall?.kind).toBe('bool');
    expect(autoInstall?.default).toBe(false);
  });
});
