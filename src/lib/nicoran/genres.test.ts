import { describe, expect, it } from 'vitest';
import {
  ALL_GENRE_KEYS,
  ALL_GENRE_NAMES,
  GENRE_KEY_BY_NAME,
  GENRE_NAME_BY_KEY,
  resolveGenreKey,
} from './genres';

describe('genres', () => {
  it('exposes 23 genres', () => {
    expect(ALL_GENRE_NAMES).toHaveLength(23);
    expect(ALL_GENRE_KEYS).toHaveLength(23);
  });

  it('GENRE_NAME_BY_KEY is the reverse of GENRE_KEY_BY_NAME', () => {
    for (const name of ALL_GENRE_NAMES) {
      const key = GENRE_KEY_BY_NAME[name];
      expect(GENRE_NAME_BY_KEY[key]).toBe(name);
    }
  });

  it('resolveGenreKey accepts genre names', () => {
    expect(resolveGenreKey('game')).toBe('4eet3ca4');
    expect(resolveGenreKey('all')).toBe('e9uj2uks');
    expect(resolveGenreKey('vtuber')).toBe('6mkdo4xd');
  });

  it('resolveGenreKey passes through unknown keys (assumed featuredKey)', () => {
    expect(resolveGenreKey('zc49b03a')).toBe('zc49b03a');
    expect(resolveGenreKey('xx00xx00')).toBe('xx00xx00');
  });

  it('resolveGenreKey is case-insensitive for names', () => {
    expect(resolveGenreKey('GAME')).toBe('4eet3ca4');
    expect(resolveGenreKey('Anime')).toBe('zc49b03a');
  });
});
