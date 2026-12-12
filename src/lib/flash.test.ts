import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createFlash } from './flash.svelte';

describe('createFlash', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('shows a value and clears it after the duration', () => {
    const flash = createFlash<string>(1000);
    expect(flash.value).toBeNull();
    flash.show('saved');
    expect(flash.value).toBe('saved');
    vi.advanceTimersByTime(999);
    expect(flash.value).toBe('saved');
    vi.advanceTimersByTime(1);
    expect(flash.value).toBeNull();
  });

  it('restarts the timer when shown again', () => {
    const flash = createFlash<string>(1000);
    flash.show('a');
    vi.advanceTimersByTime(800);
    flash.show('b');
    vi.advanceTimersByTime(800);
    expect(flash.value).toBe('b');
    vi.advanceTimersByTime(200);
    expect(flash.value).toBeNull();
  });

  it('dispose cancels the pending clear', () => {
    const flash = createFlash<string>(1000);
    flash.show('a');
    flash.dispose();
    vi.advanceTimersByTime(5000);
    expect(flash.value).toBe('a');
  });
});
