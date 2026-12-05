function hasLocalStorage(): boolean {
  return typeof localStorage !== 'undefined';
}

export function readJson<T>(
  key: string,
  fallback: () => T,
  validate: (parsed: unknown) => T = (p) => p as T,
): T {
  if (!hasLocalStorage()) return fallback();
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return fallback();
    return validate(JSON.parse(raw));
  } catch {
    return fallback();
  }
}

export function writeJson(key: string, value: unknown): boolean {
  if (!hasLocalStorage()) return false;
  localStorage.setItem(key, JSON.stringify(value));
  return true;
}

export function writeJsonSafe(key: string, value: unknown): boolean {
  if (!hasLocalStorage()) return false;
  try {
    if (value == null) localStorage.removeItem(key);
    else localStorage.setItem(key, JSON.stringify(value));
  } catch {
    /* quota / private mode — 元コードと同じく無視 */
  }
  return true;
}
