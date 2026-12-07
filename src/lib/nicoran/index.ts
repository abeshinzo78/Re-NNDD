export { extractAndParse, type ParseHtmlResult } from './ranking';

export {
  GENRE_KEY_BY_NAME,
  GENRE_NAME_BY_KEY,
  ALL_GENRE_NAMES,
  ALL_GENRE_KEYS,
  GenreInputSchema,
  GenreKeySchema,
  GenreNameSchema,
  resolveGenreKey,
  type GenreInput,
  type GenreKey,
  type GenreName,
} from './genres';

export {
  TERMS,
  TermSchema,
  RankingItemSchema,
  RankingItemCountSchema,
  RankingItemThumbnailSchema,
  RankingItemOwnerSchema,
  RankingDataSchema,
  RankingPageInfoSchema,
  RankingPaginationSchema,
  ServerResponseSchema,
  FeaturedKeyEntrySchema,
  type Term,
  type RankingItem,
  type RankingData,
  type RankingPageInfo,
  type ServerResponse,
  type FeaturedKeyEntry,
} from './types';

export {
  NicoRankingError,
  FetchError,
  TimeoutError,
  AbortError,
  ExtractError,
  ParseError,
  ValidationError,
  describeError,
  type ExtractorAttempt,
  type NicoRankingErrorOptions,
} from './errors';

export {
  cheerioExtractor,
  nodeHtmlParserExtractor,
  regexHeExtractor,
  regexManualExtractor,
  DEFAULT_EXTRACTOR_CHAIN,
  getExtractor,
  type Extractor,
  type ExtractorName,
} from './extractors/index';

export { parseServerResponseJson } from './parsers/server-response';

export { decodeHtmlEntitiesManual } from './extractors/manual-decode';
