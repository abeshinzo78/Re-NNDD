import { describe, expect, it } from 'vitest';
import { GENRE_KEY_BY_NAME } from './genres';

describe('genres', () => {
  it('maps 23 genres to distinct featured keys', () => {
    const keys = Object.values(GENRE_KEY_BY_NAME);
    expect(keys).toHaveLength(23);
    expect(new Set(keys).size).toBe(keys.length);
  });
});
