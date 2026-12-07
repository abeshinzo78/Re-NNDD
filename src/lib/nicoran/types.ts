import { z } from 'zod';

export const TERMS = ['hour', '24h', 'week', 'month', 'total'] as const;
export type Term = (typeof TERMS)[number];
export const TermSchema = z.enum(TERMS);

const NullableUrl = z.string().url().nullable().optional();

export const RankingItemThumbnailSchema = z
  .object({
    url: NullableUrl,
    middleUrl: NullableUrl,
    largeUrl: NullableUrl,
    listingUrl: NullableUrl,
    nHdUrl: NullableUrl,
    shortUrl: NullableUrl,
  })
  .partial()
  .passthrough();

export const RankingItemCountSchema = z
  .object({
    view: z.number().int().nonnegative(),
    comment: z.number().int().nonnegative(),
    mylist: z.number().int().nonnegative(),
    like: z.number().int().nonnegative(),
  })
  .partial()
  .passthrough();

export const RankingItemOwnerSchema = z
  .object({
    ownerType: z.string().nullable().optional(),
    type: z.string().nullable().optional(),
    visibility: z.string().nullable().optional(),
    id: z.string().nullable().optional(),
    name: z.string().nullable().optional(),
    iconUrl: z.string().nullable().optional(),
  })
  .partial()
  .passthrough()
  .nullable();

export const RankingItemSchema = z
  .object({
    type: z.string().optional(),
    id: z.string().min(1),
    contentType: z.string().nullable().optional(),
    title: z.string(),
    registeredAt: z.string().nullable().optional(),
    count: RankingItemCountSchema.optional(),
    thumbnail: RankingItemThumbnailSchema.optional(),
    duration: z.number().int().nonnegative().nullable().optional(),
    shortDescription: z.string().nullable().optional(),
    latestCommentSummary: z.string().nullable().optional(),
    isChannelVideo: z.boolean().nullable().optional(),
    isPaymentRequired: z.boolean().nullable().optional(),
    playbackPosition: z.number().nullable().optional(),
    owner: RankingItemOwnerSchema.optional(),
    requireSensitiveMasking: z.boolean().nullable().optional(),
    videoLive: z.unknown().nullable().optional(),
    isMuted: z.boolean().nullable().optional(),
  })
  .passthrough();

export type RankingItem = z.infer<typeof RankingItemSchema>;

export const RankingDataSchema = z
  .object({
    featuredKey: z.string(),
    label: z.string(),
    tag: z.string().nullable().optional(),
    maxItemCount: z.number().int().nonnegative(),
    items: z.array(RankingItemSchema),
    hasNext: z.boolean(),
  })
  .passthrough();

export type RankingData = z.infer<typeof RankingDataSchema>;

export const RankingPaginationSchema = z
  .object({
    page: z.number().int().positive().optional(),
    pageSize: z.number().int().positive().optional(),
    totalCount: z.number().int().nonnegative().optional(),
    maxPage: z.number().int().nullable().optional(),
  })
  .partial()
  .passthrough();

export const RankingPageInfoSchema = z
  .object({
    pagination: RankingPaginationSchema.optional(),
    currentTag: z.string().nullable().optional(),
    currentTerm: TermSchema.optional(),
    availableTerms: z
      .array(
        z
          .object({
            label: z.string(),
            value: TermSchema,
          })
          .passthrough(),
      )
      .optional(),
  })
  .passthrough();

export type RankingPageInfo = z.infer<typeof RankingPageInfoSchema>;

export type ServerResponseMeta = {
  status: number;
  code?: string;
  [key: string]: unknown;
};

export type ServerResponseDataMetadata = {
  title?: string;
  [key: string]: unknown;
};

export type ServerResponseInnerResponse = {
  $getTeibanRanking: { data: RankingData; [key: string]: unknown };
  page?: RankingPageInfo | undefined;
  [key: string]: unknown;
};

export type ServerResponseData = {
  metadata?: ServerResponseDataMetadata | undefined;
  response: ServerResponseInnerResponse;
  [key: string]: unknown;
};

export type ServerResponse = {
  meta: ServerResponseMeta;
  data: ServerResponseData;
  [key: string]: unknown;
};

export const ServerResponseSchema: z.ZodType<ServerResponse> = z
  .object({
    meta: z
      .object({
        status: z.number().int(),
        code: z.string().optional(),
      })
      .passthrough(),
    data: z
      .object({
        metadata: z
          .object({
            title: z.string().optional(),
          })
          .passthrough()
          .optional(),
        response: z
          .object({
            $getTeibanRanking: z
              .object({
                data: RankingDataSchema,
              })
              .passthrough(),
            page: RankingPageInfoSchema.optional(),
          })
          .passthrough(),
      })
      .passthrough(),
  })
  .passthrough() as z.ZodType<ServerResponse>;

export const FeaturedKeyEntrySchema = z
  .object({
    featuredKey: z.string(),
    label: z.string(),
  })
  .passthrough();

export type FeaturedKeyEntry = z.infer<typeof FeaturedKeyEntrySchema>;
