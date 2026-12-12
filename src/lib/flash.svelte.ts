export type Flash<T> = {
  readonly value: T | null;
  show: (value: T) => void;
  dispose: () => void;
};

export function createFlash<T>(durationMs: number): Flash<T> {
  let value = $state<T | null>(null);
  let timer: ReturnType<typeof setTimeout> | null = null;
  return {
    get value() {
      return value;
    },
    show(next: T) {
      value = next;
      if (timer) clearTimeout(timer);
      timer = setTimeout(() => {
        value = null;
        timer = null;
      }, durationMs);
    },
    dispose() {
      if (timer) clearTimeout(timer);
    },
  };
}
