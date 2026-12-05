// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';

async function pump(cycles = 12) {
  for (let i = 0; i < cycles; i++) {
    await Promise.resolve();
    await Promise.resolve();
    flushSync();
  }
}

describe('user page tab lazy-load (empty result must not infinite-loop)', () => {
  it('OLD guard (list.length === 0) reloads endlessly on an empty result', async () => {
    let calls = 0;
    let setTab: (t: string) => void = () => {};
    const cleanup = $effect.root(() => {
      let activeTab = $state('videos');
      let items = $state<string[]>([]);
      let loading = $state(false);

      async function load() {
        calls++;
        loading = true;
        const resp: string[] = await Promise.resolve([]);
        items = resp;
        loading = false;
      }

      $effect(() => {
        if (activeTab === 'mylists' && items.length === 0 && !loading) {
          load();
        }
      });
      setTab = (t) => (activeTab = t);
    });

    setTab('mylists');
    flushSync();
    await pump();
    cleanup();

    expect(calls).toBeGreaterThan(3);
  });

  it('NEW guard (loadedFor !== userId) loads exactly once on an empty result', async () => {
    let calls = 0;
    let setTab: (t: string) => void = () => {};
    const cleanup = $effect.root(() => {
      let activeTab = $state('videos');
      const userId = 'u-34013689';
      let loadedFor = $state<string | null>(null);
      let loading = $state(false);

      async function load() {
        calls++;
        const target = userId;
        loading = true;
        try {
          await Promise.resolve([]);
          if (target !== userId) return;
          loadedFor = target;
        } finally {
          loading = false;
        }
      }

      $effect(() => {
        if (activeTab === 'mylists' && loadedFor !== userId && !loading) {
          load();
        }
      });
      setTab = (t) => (activeTab = t);
    });

    setTab('mylists');
    flushSync();
    await pump();
    cleanup();

    expect(calls).toBe(1);
  });

  it('NEW guard reloads once more after navigating to a different user', async () => {
    let calls = 0;
    let setUser: (u: string) => void = () => {};
    const cleanup = $effect.root(() => {
      const activeTab = 'mylists';
      let userId = $state('u-A');
      let loadedFor = $state<string | null>(null);
      let loading = $state(false);

      async function load() {
        calls++;
        const target = userId;
        loading = true;
        try {
          await Promise.resolve([]);
          if (target !== userId) return;
          loadedFor = target;
        } finally {
          loading = false;
        }
      }

      $effect(() => {
        if (activeTab === 'mylists' && loadedFor !== userId && !loading) {
          load();
        }
      });
      setUser = (u) => (userId = u);
    });

    flushSync();
    await pump();
    expect(calls).toBe(1);

    setUser('u-B');
    flushSync();
    await pump();
    cleanup();

    expect(calls).toBe(2);
  });
});
