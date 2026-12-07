import { DEFAULT_EXTRACTOR_CHAIN, type Extractor, type ExtractorName } from './extractors/index';
import { ExtractError, type ExtractorAttempt, NicoRankingError, describeError } from './errors';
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
  if (extractors.length === 0) {
    throw new NicoRankingError('No extractors configured');
  }
  const attempts: ExtractorAttempt[] = [];
  let lastError: unknown;
  for (const extractor of extractors) {
    try {
      const jsonText = extractor.extract(html);
      const parsed = parseServerResponseJson(jsonText);
      return { parsed, extractorUsed: extractor.name, attempts };
    } catch (error) {
      attempts.push({ extractor: extractor.name, error: describeError(error) });
      lastError = error;
    }
  }
  throw new ExtractError(
    `All ${extractors.length} extractors failed to parse server-response from HTML`,
    attempts,
    { cause: lastError },
  );
}
