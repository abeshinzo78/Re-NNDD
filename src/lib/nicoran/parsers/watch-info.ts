import { z } from 'zod';
import { ValidationError } from '../errors';
import { parseJsonText } from './json';

const WatchTagSchema = z.object({
  name: z.string(),
  isLocked: z.boolean(),
});

const WatchGenreSchema = z
  .object({
    key: z.string().nullable().optional(),
    label: z.string().nullable().optional(),
    isNotSet: z.boolean().nullable().optional(),
  })
  .nullable()
  .optional();

const WatchInfoResponseSchema = z.object({
  data: z.object({
    response: z.object({
      $watchV4: z.object({
        data: z.object({
          tags: z.object({ items: z.array(WatchTagSchema) }),
          genre: WatchGenreSchema,
        }),
      }),
    }),
  }),
});

export type WatchTag = z.infer<typeof WatchTagSchema>;

export type WatchInfo = {
  tags: WatchTag[];
  genre: string | null;
};

function genreLabel(genre: z.infer<typeof WatchGenreSchema>): string | null {
  if (!genre || genre.isNotSet) return null;
  const key = genre.key?.trim();
  if (!key || key === 'none') return null;
  return genre.label?.trim() || key;
}

export function parseWatchInfoJson(jsonText: string): WatchInfo {
  const result = WatchInfoResponseSchema.safeParse(parseJsonText(jsonText));
  if (!result.success) {
    throw new ValidationError('watch server-response carries no tag list', result.error.issues, {
      cause: result.error,
    });
  }
  const data = result.data.data.response.$watchV4.data;
  return {
    tags: data.tags.items.filter((tag) => tag.name.length > 0),
    genre: genreLabel(data.genre),
  };
}
