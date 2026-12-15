import { describe, expect, test } from 'vitest';
import {
  ASPECT_RATIO,
  clampWidth,
  draggedGeometry,
  fitGeometryToViewport,
  MARGIN,
  MAX_WIDTH,
  MIN_WIDTH,
  resizedGeometry,
  snapGeometry,
} from './miniGeometry';

const VW = 1280;
const VH = 800;

describe('miniGeometry', () => {
  test('clampWidth rounds and limits the width', () => {
    expect(clampWidth(100)).toBe(MIN_WIDTH);
    expect(clampWidth(9999)).toBe(MAX_WIDTH);
    expect(clampWidth(300.4)).toBe(300);
  });

  test('snapGeometry moves to the nearest corner', () => {
    const height = 360 / ASPECT_RATIO;
    expect(snapGeometry({ x: 10, y: 10, width: 360 }, VW, VH)).toEqual({
      width: 360,
      x: MARGIN,
      y: MARGIN,
    });
    expect(snapGeometry({ x: 900, y: 600, width: 360 }, VW, VH)).toEqual({
      width: 360,
      x: VW - 360 - MARGIN,
      y: VH - height - MARGIN,
    });
  });

  test('draggedGeometry follows the pointer within the viewport', () => {
    const start = { x: 100, y: 100, gx: 500, gy: 300 };
    expect(draggedGeometry(start, 150, 80, 360, VW, VH)).toEqual({ width: 360, x: 550, y: 280 });
    expect(draggedGeometry(start, -1000, -1000, 360, VW, VH)).toEqual({ width: 360, x: 0, y: 0 });
    expect(draggedGeometry(start, 5000, 5000, 360, VW, VH)).toEqual({
      width: 360,
      x: VW - 360,
      y: VH - 360 / ASPECT_RATIO,
    });
  });

  test('resizedGeometry keeps the bottom-right corner fixed', () => {
    const start = { x: 500, y: 300, w: 360, gx: 500, gy: 300 };
    const g = resizedGeometry(start, 460, 300, VW, VH);
    expect(g.width).toBe(400);
    expect(g.x).toBe(460);
    expect(g.y).toBeCloseTo(300 - 40 / ASPECT_RATIO);
    expect(resizedGeometry(start, 2000, 2000, VW, VH).width).toBe(MIN_WIDTH);
  });

  test('fitGeometryToViewport shrinks and moves into a smaller window', () => {
    expect(fitGeometryToViewport({ x: 900, y: 700, width: 720 }, 600, 400)).toEqual({
      width: 560,
      x: 40,
      y: 400 - 560 / ASPECT_RATIO,
    });
    expect(fitGeometryToViewport({ x: 20, y: 20, width: 360 }, VW, VH)).toEqual({
      width: 360,
      x: 20,
      y: 20,
    });
  });
});
