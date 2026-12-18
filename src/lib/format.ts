export function formatDuration(seconds: number | undefined): string {
  if (seconds == null) return '';
  const s = Math.max(0, Math.floor(seconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`;
  return `${m}:${String(sec).padStart(2, '0')}`;
}

export function formatNumber(n: number | undefined): string {
  if (n == null) return '';
  return n.toLocaleString('ja-JP');
}

export const YMD = { year: 'numeric', month: '2-digit', day: '2-digit' } as const;

export function formatDate(iso: string | undefined): string {
  if (!iso) return '';
  try {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    return d.toLocaleString('ja-JP', YMD);
  } catch {
    return iso;
  }
}

export const pick = <V, F>(map: Record<string, V>, key: string | null | undefined, fallback: F) =>
  key != null && Object.hasOwn(map, key) ? map[key] : fallback;

export function videoUrl(contentId: string | undefined): string | undefined {
  if (!contentId) return undefined;
  return `https://www.nicovideo.jp/watch/${contentId}`;
}

export function formatBytes(b: number): string {
  if (b < 1024) return `${b} B`;
  if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB`;
  if (b < 1024 * 1024 * 1024) return `${(b / 1024 / 1024).toFixed(1)} MB`;
  return `${(b / 1024 / 1024 / 1024).toFixed(2)} GB`;
}
