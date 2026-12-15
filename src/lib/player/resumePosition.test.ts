import { afterEach, describe, expect, it, vi } from 'vitest';
import { readResumePosition, writeResumePosition } from './resumePosition';

describe('resumePosition', () => {
  afterEach(() => {
    localStorage.clear();
    vi.restoreAllMocks();
  });

  it('stores whole seconds under resume:<videoId>', () => {
    writeResumePosition('sm9', 12.9);
    expect(localStorage.getItem('resume:sm9')).toBe('12');
    expect(readResumePosition('sm9')).toBe(12);
  });

  it('reads missing or garbage values as 0', () => {
    expect(readResumePosition('sm1')).toBe(0);
    localStorage.setItem('resume:sm2', 'abc');
    expect(readResumePosition('sm2')).toBe(0);
  });

  it('swallows storage errors', () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new Error('denied');
    });
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('denied');
    });
    expect(readResumePosition('sm9')).toBe(0);
    expect(() => writeResumePosition('sm9', 1)).not.toThrow();
  });
});
