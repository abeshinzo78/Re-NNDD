const VOLUME_KEY = 'player.lastVolume.v1';
const MUTED_KEY = 'player.lastMuted.v1';

function safe<T>(fallback: T, fn: () => T): T {
  if (typeof window === 'undefined') return fallback;
  try {
    return fn();
  } catch {
    return fallback;
  }
}

const clamp01 = (n: number) => Math.max(0, Math.min(1, n));

export const readSavedVolume = (): number | null =>
  safe(null, () => {
    const raw = localStorage.getItem(VOLUME_KEY);
    const n = Number(raw);
    return raw == null || !Number.isFinite(n) ? null : clamp01(n);
  });

export const saveVolume = (v: number): void =>
  Number.isFinite(v)
    ? safe(undefined, () => localStorage.setItem(VOLUME_KEY, String(clamp01(v))))
    : undefined;

export const readSavedMuted = (): boolean =>
  safe(false, () => localStorage.getItem(MUTED_KEY) === 'true');

export const saveMuted = (m: boolean): void =>
  safe(undefined, () => localStorage.setItem(MUTED_KEY, m ? 'true' : 'false'));
