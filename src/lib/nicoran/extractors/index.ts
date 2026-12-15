import { cheerioExtractor } from './cheerio';
import { nodeHtmlParserExtractor } from './node-html-parser';
import { regexHeExtractor } from './regex-he';
import { regexManualExtractor } from './regex-manual';
import type { Extractor } from './types';

export { cheerioExtractor, nodeHtmlParserExtractor, regexHeExtractor, regexManualExtractor };
export type { Extractor, ExtractorName } from './types';

export const DEFAULT_EXTRACTOR_CHAIN: readonly Extractor[] = Object.freeze([
  cheerioExtractor,
  nodeHtmlParserExtractor,
  regexHeExtractor,
  regexManualExtractor,
]);
