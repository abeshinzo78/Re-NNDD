import { describe, expect, test } from 'vitest';
import { SETTING_DEFS, type SettingDef } from '$lib/stores/settings.svelte';
import { selectedOptionValue } from './sections';

const def = (key: string) => SETTING_DEFS.find((d) => d.key === key) as SettingDef<unknown>;

describe('selectedOptionValue', () => {
  test('picks the option of a numeric value written differently', () => {
    const rate = def('playback.default_rate');
    expect(selectedOptionValue(rate, 1)).toBe('1.0');
    expect(selectedOptionValue(rate, 2)).toBe('2.0');
    expect(selectedOptionValue(rate, 1.25)).toBe('1.25');
    expect(selectedOptionValue(rate, '1.5')).toBe('1.5');
    expect(selectedOptionValue(rate, '1')).toBe('1.0');
  });

  test('keeps string options and unknown values as they are', () => {
    expect(selectedOptionValue(def('comment.mode'), 'flash')).toBe('flash');
    expect(selectedOptionValue(def('playback.default_rate'), 3)).toBe('3');
    expect(selectedOptionValue({ options: [{ value: '' }, { value: '0' }] }, '')).toBe('');
    expect(selectedOptionValue({}, 'x')).toBe('x');
  });
});
