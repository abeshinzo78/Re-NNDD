type AnyHandler = (payload: unknown) => void;

type Entry = {
  owner: string;
  handler: AnyHandler;
};

const buckets = new Map<string, Set<Entry>>();

function bucketOf(name: string): Set<Entry> {
  let b = buckets.get(name);
  if (!b) {
    b = new Set();
    buckets.set(name, b);
  }
  return b;
}

export function emit(name: string, payload: unknown): void {
  const b = buckets.get(name);
  if (!b) return;
  const snapshot = [...b];
  for (const entry of snapshot) {
    try {
      entry.handler(payload);
    } catch (e) {
      console.error(`[plugin event] handler for ${name} (owner=${entry.owner}) threw:`, e);
    }
  }
}

export function on(owner: string, name: string, handler: AnyHandler): () => void {
  const b = bucketOf(name);
  for (const existing of b) {
    if (existing.owner === owner && existing.handler === handler) {
      return makeOff(name, existing);
    }
  }
  const entry: Entry = { owner, handler };
  b.add(entry);
  return makeOff(name, entry);
}

function makeOff(name: string, entry: Entry): () => void {
  return () => {
    const current = buckets.get(name);
    if (!current) return;
    current.delete(entry);
    if (current.size === 0) buckets.delete(name);
  };
}

export function offAllByOwner(owner: string): void {
  for (const [name, b] of buckets) {
    for (const e of [...b]) {
      if (e.owner === owner) b.delete(e);
    }
    if (b.size === 0) buckets.delete(name);
  }
}

export function _resetForTests(): void {
  buckets.clear();
}

export function _handlerCount(): number {
  let n = 0;
  for (const b of buckets.values()) n += b.size;
  return n;
}
