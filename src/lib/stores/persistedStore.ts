import { createListenerRegistry } from './listenerRegistry';
import { readJson, writeJson, writeJsonSafe } from './localStorageJson';

export interface PersistedStore<T> {
  read: () => T;
  write: (value: T) => void;
  subscribe: (fn: () => void) => () => void;
  notify: () => void;
}

export function createPersistedStore<T>(options: {
  key: string;
  fallback: () => T;
  validate?: (parsed: unknown) => T;
  safe?: boolean;
}): PersistedStore<T> {
  const { key, fallback, validate, safe = false } = options;
  const { notify, subscribe } = createListenerRegistry();

  return {
    read: () => readJson(key, fallback, validate),
    write: (value: T): void => {
      if (safe ? writeJsonSafe(key, value) : writeJson(key, value)) notify();
    },
    subscribe,
    notify,
  };
}

export interface PersistedCollection<
  Item extends { id: string; updatedAt: number },
> extends PersistedStore<Item[]> {
  getById: (id: string) => Item | undefined;
  edit: (id: string, fn: (item: Item) => unknown) => Item | undefined;
}

export const rand36 = () => Math.random().toString(36).slice(2, 8);

export function createPersistedCollection<Item extends { id: string; updatedAt: number }>(options: {
  key: string;
  fallback?: () => Item[];
  validate?: (parsed: unknown) => Item[];
  safe?: boolean;
}): PersistedCollection<Item> {
  const base = createPersistedStore<Item[]>({
    ...options,
    fallback: options.fallback ?? (() => []),
  });
  return {
    ...base,
    getById: (id: string) => base.read().find((x) => x.id === id),
    edit: (id, fn) => {
      const list = base.read();
      const item = list.find((x) => x.id === id);
      if (!item || fn(item) === false) return undefined;
      item.updatedAt = Date.now();
      base.write(list);
      return item;
    },
  };
}
