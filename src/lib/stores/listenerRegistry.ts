export function createListenerRegistry(): {
  notify: () => void;
  subscribe: (fn: () => void) => () => void;
} {
  const listeners = new Set<() => void>();
  return {
    notify(): void {
      for (const fn of listeners) fn();
    },
    subscribe(fn: () => void): () => void {
      listeners.add(fn);
      return () => {
        listeners.delete(fn);
      };
    },
  };
}
