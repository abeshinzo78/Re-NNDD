import { describe, expect, test, vi } from 'vitest';
import type { UserVideoItem } from '$lib/api';
import { OwnerListTab } from './ownerListTab.svelte';

type Item = { id: string };

const video = { contentId: 'sm1', title: 'v' } as UserVideoItem;

function deferred<T>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe('OwnerListTab', () => {
  test('load stores the list for the current user', async () => {
    const tab = new OwnerListTab<Item>(
      () => 'u1',
      async () => ({ items: [{ id: 'a' }] }),
      async () => ({ items: [] }),
    );
    const p = tab.load();
    expect(tab.loading).toBe(true);
    await p;
    expect(tab.loading).toBe(false);
    expect(tab.items).toEqual([{ id: 'a' }]);
    expect(tab.loadedFor).toBe('u1');
    expect(tab.error).toBeNull();
  });

  test('load failure is remembered so it is not retried for the same user', async () => {
    const tab = new OwnerListTab<Item>(
      () => 'u1',
      async () => Promise.reject('boom'),
      async () => ({ items: [] }),
    );
    await tab.load();
    expect(tab.error).toBe('boom');
    expect(tab.loadedFor).toBe('u1');
  });

  test('results for a previous user are dropped', async () => {
    let current = 'u1';
    const d = deferred<{ items: Item[] }>();
    const tab = new OwnerListTab<Item>(
      () => current,
      () => d.promise,
      async () => ({ items: [] }),
    );
    const p = tab.load();
    current = 'u2';
    d.resolve({ items: [{ id: 'old' }] });
    await p;
    expect(tab.items).toEqual([]);
    expect(tab.loadedFor).toBeNull();
    expect(tab.loading).toBe(false);
  });

  test('toggle opens, loads and closes an entry', async () => {
    const fetchVideos = vi.fn(async () => ({ items: [video] }));
    const tab = new OwnerListTab<Item>(
      () => 'u1',
      async () => ({ items: [] }),
      fetchVideos,
    );
    await tab.toggle('ml1');
    expect(fetchVideos).toHaveBeenCalledWith('ml1');
    expect(tab.expandedId).toBe('ml1');
    expect(tab.videos).toEqual([video]);
    expect(tab.videosLoading).toBe(false);
    await tab.toggle('ml1');
    expect(tab.expandedId).toBeNull();
    expect(tab.videos).toEqual([]);
  });

  test('a failed video load is reported instead of an empty list', async () => {
    const tab = new OwnerListTab<Item>(
      () => 'u1',
      async () => ({ items: [] }),
      async () => Promise.reject('x'),
    );
    await tab.toggle('ml1');
    expect(tab.expandedId).toBe('ml1');
    expect(tab.videos).toEqual([]);
    expect(tab.videosError).toBe('x');
    expect(tab.videosLoading).toBe(false);
  });

  test('a late answer for a previously opened entry is dropped', async () => {
    const answers = new Map([
      ['A', deferred<{ items: UserVideoItem[] }>()],
      ['B', deferred<{ items: UserVideoItem[] }>()],
    ]);
    const tab = new OwnerListTab<Item>(
      () => 'u1',
      async () => ({ items: [] }),
      (id) => answers.get(id)!.promise,
    );
    const a = tab.toggle('A');
    const b = tab.toggle('B');
    const videoB = { contentId: 'sm2', title: 'b' } as UserVideoItem;
    answers.get('B')!.resolve({ items: [videoB] });
    await b;
    expect(tab.videosLoading).toBe(false);
    answers.get('A')!.resolve({ items: [video] });
    await a;
    expect(tab.expandedId).toBe('B');
    expect(tab.videos).toEqual([videoB]);
    expect(tab.videosLoading).toBe(false);
  });

  test('an answer that arrives after closing the entry is dropped', async () => {
    const d = deferred<{ items: UserVideoItem[] }>();
    const tab = new OwnerListTab<Item>(
      () => 'u1',
      async () => ({ items: [] }),
      () => d.promise,
    );
    const p = tab.toggle('A');
    tab.collapse();
    d.reject('late failure');
    await p;
    expect(tab.expandedId).toBeNull();
    expect(tab.videos).toEqual([]);
    expect(tab.videosError).toBeNull();
    expect(tab.videosLoading).toBe(false);
  });
});
