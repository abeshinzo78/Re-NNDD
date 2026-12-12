import type { UploaderInfo } from '$lib/api';
import { formatNumber } from '$lib/format';

/** 同じタグの重複を除く (順序は最初の出現順) */
export function uniqueTags(tags: string[]): string[] {
  return Array.from(new Set(tags));
}

/** UNIX 秒を YYYY/MM/DD 形式で表示する。値が無ければ空文字 */
export function relativeDate(unix: number | null): string {
  if (!unix) return '';
  const d = new Date(unix * 1000);
  return d.toLocaleDateString('ja-JP', { year: 'numeric', month: '2-digit', day: '2-digit' });
}

/** "1920x1080" を "1080p" のような短い表記にする */
export function shortResolution(res: string | null): string | null {
  if (!res) return null;
  const m = /^\s*(\d+)x(\d+)\s*$/.exec(res);
  if (!m) return res;
  const h = Number(m[2]);
  return Number.isFinite(h) ? `${h}p` : res;
}

/** 合計再生時間を「N 時間 M 分」で表示する */
export function formatTotalDuration(sec: number): string {
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  if (h > 0) return `${formatNumber(h)} 時間 ${m} 分`;
  return `${m} 分`;
}

/** 投稿者セレクトの値。ユーザーとチャンネルで ID が重なり得るので種別を前に付ける */
export function uploaderKey(uploaderId: string, uploaderType: string | null | undefined): string {
  return uploaderId ? `${uploaderType ?? ''}:${uploaderId}` : '';
}

/** 投稿者セレクトの表示名 */
export function uploaderLabel(u: UploaderInfo): string {
  const name = u.uploaderName ?? `ID:${u.uploaderId}`;
  const kind = u.uploaderType === 'channel' ? '[ch] ' : '';
  return u.videoCount > 0 ? `${kind}${name} (${u.videoCount})` : `${kind}${name}`;
}
