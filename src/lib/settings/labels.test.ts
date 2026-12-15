import { describe, expect, test } from 'vitest';
import { binarySourceLabel, formatLastChecked } from './labels';

describe('binarySourceLabel', () => {
  test('known sources', () => {
    expect(binarySourceLabel('managed')).toBe('アップデート済');
    expect(binarySourceLabel('bundled')).toBe('バンドル済');
    expect(binarySourceLabel('sidecar')).toBe('サイドカー');
    expect(binarySourceLabel('system_path')).toBe('システム PATH');
    expect(binarySourceLabel('not_found')).toBe('未検出');
  });

  test('unknown sources are shown as is', () => {
    expect(binarySourceLabel('custom')).toBe('custom');
  });
});

describe('formatLastChecked', () => {
  test('null for missing or invalid timestamps', () => {
    expect(formatLastChecked(NaN)).toBeNull();
    expect(formatLastChecked(0)).toBeNull();
    expect(formatLastChecked(-1)).toBeNull();
  });

  test('formats a unix timestamp in seconds', () => {
    expect(formatLastChecked(1_700_000_000)).toBe(new Date(1_700_000_000_000).toLocaleString());
  });
});
