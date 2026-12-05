import type { Storyboard } from '$lib/api';

export type StoryboardFrame = {
  url: string;
  x: number;
  y: number;
  width: number;
  height: number;
  sheetWidth: number;
  sheetHeight: number;
};

export function storyboardFrameAt(
  sb: Storyboard | null | undefined,
  timeSec: number,
  durationSec?: number,
): StoryboardFrame | null {
  if (!sb || sb.images.length === 0 || !Number.isFinite(timeSec)) return null;
  const { columns, rows, intervalMs, thumbnailWidth: w, thumbnailHeight: h } = sb;
  if (!(columns > 0 && rows > 0 && intervalMs > 0 && w > 0 && h > 0)) return null;

  let ms = Math.max(0, timeSec * 1000);
  if (durationSec != null && Number.isFinite(durationSec) && durationSec > 0) {
    ms = Math.min(ms, Math.max(0, durationSec * 1000 - 1));
  }

  let sheet = sb.images[0];
  for (const img of sb.images) {
    if (img.timestampMs <= ms) sheet = img;
    else break;
  }

  const perSheet = columns * rows;
  const index = Math.min(
    perSheet - 1,
    Math.max(0, Math.floor((ms - sheet.timestampMs) / intervalMs)),
  );
  return {
    url: sheet.url,
    x: (index % columns) * w,
    y: Math.floor(index / columns) * h,
    width: w,
    height: h,
    sheetWidth: columns * w,
    sheetHeight: rows * h,
  };
}

const REFRESH_MARGIN_MS = 5 * 60 * 1000;
const MIN_REFRESH_DELAY_MS = 60 * 1000;

export function storyboardRefreshDelay(
  expireTime: string | undefined,
  nowMs: number,
): number | null {
  if (!expireTime) return null;
  const at = Date.parse(expireTime);
  if (!Number.isFinite(at)) return null;
  return Math.max(MIN_REFRESH_DELAY_MS, at - nowMs - REFRESH_MARGIN_MS);
}

export function cssUrl(url: string): string {
  return `url("${url.replace(/"/g, '%22')}")`;
}
