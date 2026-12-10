import { describe, expect, test } from 'vitest';
import { containSize, screenshotFileName } from './screenshot';

describe('screenshotFileName', () => {
  test('uses the title, id and position', () => {
    expect(screenshotFileName('タイトル', 'sm9', 125.7)).toBe('タイトル[sm9]02-05.png');
  });

  test('replaces characters that are not allowed in file names', () => {
    expect(screenshotFileName('a/b\\c?d%e*f:g|h"i<j>k', 'sm1', 0)).toBe(
      'a_b_c_d_e_f_g_h_i_j_k[sm1]00-00.png',
    );
  });

  test('falls back when title or id is missing', () => {
    expect(screenshotFileName('', '', 61)).toBe('screenshot[no-id]01-01.png');
    expect(screenshotFileName('x'.repeat(100), 'sm1', 0)).toBe(`${'x'.repeat(80)}[sm1]00-00.png`);
  });
});

describe('containSize', () => {
  test('letterboxes a wider frame', () => {
    expect(containSize(1920, 1080, 800, 600)).toEqual({ dw: 800, dh: 450 });
  });

  test('pillarboxes a taller frame', () => {
    expect(containSize(1080, 1920, 800, 600)).toEqual({ dw: 338, dh: 600 });
  });
});
