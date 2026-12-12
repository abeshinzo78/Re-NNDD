import { DEFAULT_EXTRACTOR_CHAIN, type Extractor, type ExtractorName } from './extractors/index';
import type { ExtractorAttempt } from './errors';
import { extractServerResponse } from './extract';
import { parseServerResponseJson } from './parsers/server-response';
import type { ServerResponse } from './types';

export type ParseHtmlResult = {
  readonly parsed: ServerResponse;
  readonly extractorUsed: ExtractorName;
  readonly attempts: ReadonlyArray<ExtractorAttempt>;
};

export function extractAndParse(
  html: string,
  extractors: readonly Extractor[] = DEFAULT_EXTRACTOR_CHAIN,
): ParseHtmlResult {
  const { value, extractorUsed, attempts } = extractServerResponse(
    html,
    parseServerResponseJson,
    extractors,
  );
  return { parsed: value, extractorUsed, attempts };
}
