export type StageRect = {
  left: number;
  top: number;
  width: number;
  height: number;
  portrait: boolean;
};

const STAGE_ASPECT = 16 / 9;

/**
 * 要素 (w×h, CSS px) の中でコメントを描く矩形。
 *
 * 横長〜正方形の要素では 16:9 の contain 矩形にする。公式プレイヤー同様、
 * コメントのステージを 16:9 の映像領域へ合わせるので、全画面 (16:10 / 21:9) や
 * 高さ制限で要素が 16:9 から外れても文字が伸び縮みしない。
 * 縦長 (ショート) は要素全体を使い、niconicomments がステージの左右を切り取る。
 */
/** 要素が 16:9 からこの程度 (px) しかずれていなければ要素全体を使う (整数丸めの誤差)。 */
const ASPECT_TOLERANCE_PX = 2;

export function computeCommentStage(w: number, h: number): StageRect | null {
  if (!(w > 0 && h > 0) || !Number.isFinite(w) || !Number.isFinite(h)) return null;
  if (h > w) return { left: 0, top: 0, width: w, height: h, portrait: true };
  let sw = w;
  let sh = w / STAGE_ASPECT;
  if (sh > h) {
    sh = h;
    sw = h * STAGE_ASPECT;
  }
  if (Math.abs(w - sw) <= ASPECT_TOLERANCE_PX && Math.abs(h - sh) <= ASPECT_TOLERANCE_PX) {
    return { left: 0, top: 0, width: w, height: h, portrait: false };
  }
  // 端数の位置に置くと canvas がぼやけるので整数ピクセルに揃える
  const width = Math.round(sw);
  const height = Math.round(sh);
  return {
    left: Math.round((w - width) / 2),
    top: Math.round((h - height) / 2),
    width,
    height,
    portrait: false,
  };
}

/** バッキングストアの高さの上限。これ以上は CSS で拡大する (文字は十分大きい)。 */
export const MAX_BACKING_HEIGHT = 1440;

/**
 * canvas のバッキングストア (実ピクセル) のサイズ。devicePixelRatio を掛け、
 * 高さを maxHeight で頭打ちにする (縦横比は保つ)。
 */
export function backingSize(
  stage: { width: number; height: number },
  dpr: number,
  maxHeight: number = MAX_BACKING_HEIGHT,
): { width: number; height: number } {
  const ratio = Math.max(1, Math.min(Number.isFinite(dpr) && dpr > 0 ? dpr : 1, 3));
  const h = stage.height * ratio;
  const scale = h > maxHeight ? maxHeight / h : 1;
  return {
    width: Math.max(2, Math.round(stage.width * ratio * scale)),
    height: Math.max(2, Math.round(stage.height * ratio * scale)),
  };
}
