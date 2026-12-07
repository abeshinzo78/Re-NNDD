import { z } from 'zod';

export const GENRE_KEY_BY_NAME = {
  all: 'e9uj2uks',
  game: '4eet3ca4',
  anime: 'zc49b03a',
  vocaloid: 'dshv5do5',
  voicesynth: 'wnm2mhv0',
  entertainment: '8kjl94d9',
  music: 'wq76qdin',
  sing: '1ya6bnqd',
  dance: '6yuf530c',
  play: '6r5jr8nd',
  commentary: 'v6wdx6p5',
  cooking: 'lq8d5918',
  travel: 'k1libcse',
  nature: '24aa8fkw',
  vehicle: '3d8zlls9',
  technology: 'n46kcz9u',
  society: 'lzicx0y6',
  mmd: 'p1acxuoz',
  vtuber: '6mkdo4xd',
  radio: 'oxzi6bje',
  sports: '4w3p65pf',
  animal: 'ne72lua2',
  other: 'ramuboyn',
} as const;

export type GenreName = keyof typeof GENRE_KEY_BY_NAME;
export type GenreKey = (typeof GENRE_KEY_BY_NAME)[GenreName];

export const GENRE_NAME_BY_KEY: Readonly<Record<GenreKey, GenreName>> = Object.freeze(
  Object.fromEntries(Object.entries(GENRE_KEY_BY_NAME).map(([n, k]) => [k, n])) as Record<
    GenreKey,
    GenreName
  >,
);

export const ALL_GENRE_NAMES: readonly GenreName[] = Object.freeze(
  Object.keys(GENRE_KEY_BY_NAME) as GenreName[],
);

export const ALL_GENRE_KEYS: readonly GenreKey[] = Object.freeze(Object.values(GENRE_KEY_BY_NAME));

export const GenreNameSchema = z.enum(
  Object.keys(GENRE_KEY_BY_NAME) as [GenreName, ...GenreName[]],
);

export const GenreKeySchema = z
  .string()
  .min(4)
  .max(32)
  .regex(/^[a-z0-9]+$/i, 'genre key must be alphanumeric');

export const GenreInputSchema = z.union([GenreNameSchema, GenreKeySchema]);
export type GenreInput = z.infer<typeof GenreInputSchema>;

export function resolveGenreKey(input: GenreInput): GenreKey {
  if (input in GENRE_KEY_BY_NAME) {
    return GENRE_KEY_BY_NAME[input as GenreName];
  }
  const lower = input.toLowerCase();
  if (lower in GENRE_KEY_BY_NAME) {
    return GENRE_KEY_BY_NAME[lower as GenreName];
  }
  return input as GenreKey;
}
