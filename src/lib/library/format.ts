import type { UploaderInfo } from '$lib/api';
import { formatNumber, YMD } from '$lib/format';

export function uniqueTags(tags: string[]): string[] {
  return Array.from(new Set(tags));
}

export function relativeDate(unix: number | null): string {
  if (!unix) return '';
  return new Date(unix * 1000).toLocaleDateString('ja-JP', YMD);
}

export function shortResolution(res: string | null): string | null {
  if (!res) return null;
  const m = /^\s*(\d+)x(\d+)\s*$/.exec(res);
  if (!m) return res;
  const h = Number(m[2]);
  return Number.isFinite(h) ? `${h}p` : res;
}

export function formatTotalDuration(sec: number): string {
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  if (h > 0) return `${formatNumber(h)} 時間 ${m} 分`;
  return `${m} 分`;
}

export function uploaderKey(uploaderId: string, uploaderType: string | null | undefined): string {
  return uploaderId ? `${uploaderType ?? ''}:${uploaderId}` : '';
}

export function uploaderLabel(u: UploaderInfo): string {
  const name = u.uploaderName ?? `ID:${u.uploaderId}`;
  const kind = u.uploaderType === 'channel' ? '[ch] ' : '';
  return u.videoCount > 0 ? `${kind}${name} (${u.videoCount})` : `${kind}${name}`;
}
