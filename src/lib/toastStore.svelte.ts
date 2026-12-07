import { SvelteMap } from 'svelte/reactivity';

export type ToastKind = 'info' | 'ok' | 'warn' | 'error';

export type Toast = {
  id: number;
  message: string;
  kind: ToastKind;
  pluginId: string | null;
  createdAt: number;
};

const toasts = new SvelteMap<number, Toast>();
const MAX_TOASTS = 5;
const DEFAULT_DURATION_MS = 3500;

let nextId = 1;

export function showToast(
  message: string,
  kind: ToastKind = 'info',
  options?: { pluginId?: string | null; durationMs?: number },
): number {
  const id = nextId++;
  const toast: Toast = {
    id,
    message,
    kind,
    pluginId: options?.pluginId ?? null,
    createdAt: Date.now(),
  };
  if (toasts.size >= MAX_TOASTS) {
    const oldest = toasts.keys().next().value;
    if (oldest != null) toasts.delete(oldest);
  }
  toasts.set(id, toast);
  const dur = options?.durationMs ?? DEFAULT_DURATION_MS;
  if (dur > 0 && typeof setTimeout !== 'undefined') {
    setTimeout(() => {
      toasts.delete(id);
    }, dur);
  }
  return id;
}

export function dismissToast(id: number): void {
  toasts.delete(id);
}

export function listToasts(): Toast[] {
  return [...toasts.values()];
}

export function _resetForTests(): void {
  toasts.clear();
  nextId = 1;
}

export function _count(): number {
  return toasts.size;
}
