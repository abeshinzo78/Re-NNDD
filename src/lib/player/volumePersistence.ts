const VOLUME_KEY = 'player.lastVolume.v1';
const MUTED_KEY = 'player.lastMuted.v1';

export function readSavedVolume(): number | null {
  if (typeof window === 'undefined') return null;
  try {
    const raw = localStorage.getItem(VOLUME_KEY);
    if (raw == null) return null;
    const n = Number(raw);
    if (!Number.isFinite(n)) return null;
    return Math.max(0, Math.min(1, n));
  } catch {
    return null;
  }
}

export function saveVolume(v: number): void {
  if (typeof window === 'undefined') return;
  if (!Number.isFinite(v)) return;
  const clamped = Math.max(0, Math.min(1, v));
  try {
    localStorage.setItem(VOLUME_KEY, String(clamped));
  } catch {
    /* ignore quota errors */
  }
}

export function readSavedMuted(): boolean {
  if (typeof window === 'undefined') return false;
  try {
    return localStorage.getItem(MUTED_KEY) === 'true';
  } catch {
    return false;
  }
}

export function saveMuted(m: boolean): void {
  if (typeof window === 'undefined') return;
  try {
    localStorage.setItem(MUTED_KEY, m ? 'true' : 'false');
  } catch {
    /* ignore quota errors */
  }
}
