export function storage(session = false): Storage | undefined {
  try {
    return session ? globalThis.sessionStorage : globalThis.localStorage;
  } catch {
    return undefined;
  }
}

export function readJson<T>(
  key: string,
  fallback: () => T,
  validate: (parsed: unknown) => T = (p) => p as T,
  session = false,
): T {
  const s = storage(session);
  if (!s) return fallback();
  try {
    const raw = s.getItem(key);
    if (!raw) return fallback();
    return validate(JSON.parse(raw));
  } catch {
    return fallback();
  }
}

export function writeJson(key: string, value: unknown): boolean {
  const s = storage();
  if (!s) return false;
  s.setItem(key, JSON.stringify(value));
  return true;
}

export function writeJsonSafe(key: string, value: unknown, session = false): boolean {
  const s = storage(session);
  if (!s) return false;
  try {
    if (value == null) s.removeItem(key);
    else s.setItem(key, JSON.stringify(value));
  } catch {
    /* quota / private mode — 元コードと同じく無視 */
  }
  return true;
}
