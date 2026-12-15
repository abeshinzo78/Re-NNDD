import { DEFAULT_EXTRACTOR_CHAIN, type Extractor, type ExtractorName } from './extractors/index';
import { ExtractError, type ExtractorAttempt, NicoRankingError, describeError } from './errors';

export type ExtractResult<T> = {
  readonly value: T;
  readonly extractorUsed: ExtractorName;
  readonly attempts: ReadonlyArray<ExtractorAttempt>;
};

export function extractServerResponse<T>(
  html: string,
  parse: (jsonText: string) => T,
  extractors: readonly Extractor[] = DEFAULT_EXTRACTOR_CHAIN,
): ExtractResult<T> {
  if (extractors.length === 0) {
    throw new NicoRankingError('No extractors configured');
  }
  const attempts: ExtractorAttempt[] = [];
  let lastError: unknown;
  for (const extractor of extractors) {
    try {
      const value = parse(extractor.extract(html));
      return { value, extractorUsed: extractor.name, attempts };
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
