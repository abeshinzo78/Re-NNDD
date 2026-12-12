import { DEFAULT_EXTRACTOR_CHAIN, type Extractor, type ExtractorName } from './extractors/index';
import type { ExtractorAttempt } from './errors';
import { extractServerResponse } from './extract';
import { parseWatchInfoJson, type WatchInfo } from './parsers/watch-info';

export type WatchInfoResult = {
  readonly info: WatchInfo;
  readonly extractorUsed: ExtractorName;
  readonly attempts: ReadonlyArray<ExtractorAttempt>;
};

export function extractWatchInfo(
  html: string,
  extractors: readonly Extractor[] = DEFAULT_EXTRACTOR_CHAIN,
): WatchInfoResult {
  const { value, extractorUsed, attempts } = extractServerResponse(
    html,
    parseWatchInfoJson,
    extractors,
  );
  return { info: value, extractorUsed, attempts };
}
