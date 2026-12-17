import { describe, expect, test } from 'vitest';
import { hasAbRange, withAbPoint } from './abLoop';

describe('A-B repeat range', () => {
  test('needs both points with B after A', () => {
    expect(hasAbRange({ in: null, out: 5, enabled: false })).toBe(false);
    expect(hasAbRange({ in: 20, out: 10, enabled: false })).toBe(false);
    expect(hasAbRange({ in: 10, out: 10, enabled: false })).toBe(false);
    expect(hasAbRange({ in: 10, out: 21, enabled: false })).toBe(true);
  });

  test('moving a point behind the other turns the repeat off', () => {
    const on = { in: 10, out: 20, enabled: true };
    expect(withAbPoint(on, 'in', 25)).toEqual({ in: 25, out: 20, enabled: false });
    expect(withAbPoint(on, 'out', 30)).toEqual({ in: 10, out: 30, enabled: true });
    expect(withAbPoint({ in: null, out: null, enabled: false }, 'out', 3)).toEqual({
      in: null,
      out: 3,
      enabled: false,
    });
  });
});
