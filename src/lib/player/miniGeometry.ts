// ミニプレイヤーの位置と大きさの計算。高さは幅と 16:9 の縦横比から決まる。

export type MiniGeometry = {
  x: number;
  y: number;
  width: number;
};

export const DEFAULT_WIDTH = 360;
export const MIN_WIDTH = 240;
export const MAX_WIDTH = 720;
export const MARGIN = 20;
export const ASPECT_RATIO = 16 / 9;

export const MINI_CONSTANTS = {
  MIN_WIDTH,
  MAX_WIDTH,
  MARGIN,
  ASPECT_RATIO,
  DEFAULT_WIDTH,
};

export function clampWidth(w: number): number {
  return Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, Math.round(w)));
}

export function clamp(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, v));
}

export function snapGeometry(g: MiniGeometry, vw: number, vh: number): MiniGeometry {
  const height = g.width / ASPECT_RATIO;
  const cx = g.x + g.width / 2;
  const cy = g.y + height / 2;
  const leftSide = cx < vw / 2;
  const topSide = cy < vh / 2;
  return {
    width: g.width,
    x: leftSide ? MARGIN : Math.max(MARGIN, vw - g.width - MARGIN),
    y: topSide ? MARGIN : Math.max(MARGIN, vh - height - MARGIN),
  };
}

/** ドラッグ開始時のポインタ位置 (x, y) とミニプレイヤーの位置 (gx, gy) */
export type DragStart = { x: number; y: number; gx: number; gy: number };

/** ドラッグで動かした位置。画面の外へは出さない */
export function draggedGeometry(
  start: DragStart,
  clientX: number,
  clientY: number,
  width: number,
  vw: number,
  vh: number,
): MiniGeometry {
  const height = width / ASPECT_RATIO;
  const maxX = Math.max(MARGIN, vw - width);
  const maxY = Math.max(MARGIN, vh - height);
  const nx = clamp(start.gx + (clientX - start.x), 0, maxX);
  const ny = clamp(start.gy + (clientY - start.y), 0, maxY);
  return { width, x: nx, y: ny };
}

/** リサイズ開始時の状態。w は開始時の幅 */
export type ResizeStart = DragStart & { w: number };

/** 左上の角をドラッグしてリサイズしたときの位置と幅 (右下の角を固定する) */
export function resizedGeometry(
  start: ResizeStart,
  clientX: number,
  clientY: number,
  vw: number,
  vh: number,
): MiniGeometry {
  const dx = start.x - clientX;
  const dy = start.y - clientY;
  const deltaW = Math.max(dx, dy * ASPECT_RATIO);
  const newW = clampWidth(start.w + deltaW);
  const wDiff = newW - start.w;
  const hDiff = wDiff / ASPECT_RATIO;
  const nx = clamp(start.gx - wDiff, 0, Math.max(0, vw - newW));
  const ny = clamp(start.gy - hDiff, 0, Math.max(0, vh - newW / ASPECT_RATIO));
  return { width: newW, x: nx, y: ny };
}

/** ウィンドウの大きさが変わったとき、画面に収まるよう幅と位置を直す */
export function fitGeometryToViewport(g: MiniGeometry, vw: number, vh: number): MiniGeometry {
  const w = clampWidth(Math.min(g.width, Math.max(MIN_WIDTH, vw - MARGIN * 2)));
  const h = w / ASPECT_RATIO;
  return {
    width: w,
    x: clamp(g.x, 0, Math.max(0, vw - w)),
    y: clamp(g.y, 0, Math.max(0, vh - h)),
  };
}
