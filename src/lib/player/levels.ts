import type { Level } from 'hls.js';

type LevelLike = Pick<Level, 'height' | 'bitrate' | 'name'>;

/** 解像度が最も高い (同じならビットレートが最も高い) レベルの番号。空なら -1 */
export function pickBestLevelIndex(levels: Pick<Level, 'height' | 'bitrate'>[]): number {
  if (!levels.length) return -1;
  let bestIdx = 0;
  let bestScore = -1;
  levels.forEach((lv, i) => {
    const h = lv.height ?? 0;
    const br = lv.bitrate ?? 0;
    const score = h * 1_000_000 + br;
    if (score > bestScore) {
      bestScore = score;
      bestIdx = i;
    }
  });
  return bestIdx;
}

/** 画質メニューの表示名 */
export function qualityLabel(level: LevelLike): string {
  if (level.height) return `${level.height}p`;
  if (level.name) return level.name;
  return `${level.bitrate}bps`;
}

/** 解像度ごとに最初のレベルだけを残す (画質メニュー用) */
export function uniqueLevelsByHeight<T extends Pick<Level, 'height'>>(
  levels: T[],
): { index: number; level: T }[] {
  const seen = new Set<number>();
  const result: { index: number; level: T }[] = [];
  for (let i = 0; i < levels.length; i++) {
    const h = levels[i].height ?? 0;
    if (!seen.has(h)) {
      seen.add(h);
      result.push({ index: i, level: levels[i] });
    }
  }
  return result;
}

/** 再生速度の表示 (1.25 → "1.25x", 1 → "1x") */
export function rateLabel(r: number): string {
  return r.toFixed(2).replace(/\.?0+$/, '') + 'x';
}
