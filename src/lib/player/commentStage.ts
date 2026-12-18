export type StageRect = {
  left: number;
  top: number;
  width: number;
  height: number;
  portrait: boolean;
};

const STAGE_ASPECT = 16 / 9;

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

export const MAX_BACKING_HEIGHT = 1440;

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
