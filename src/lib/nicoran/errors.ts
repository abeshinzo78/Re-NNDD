import type { ZodIssue } from 'zod';

export type NicoRankingErrorOptions = {
  cause?: unknown;
};

export class NicoRankingError extends Error {
  override readonly name: string = 'NicoRankingError';
  constructor(message: string, options: NicoRankingErrorOptions = {}) {
    super(message, options.cause === undefined ? undefined : { cause: options.cause });
  }
}

export class ExtractError extends NicoRankingError {
  override readonly name = 'ExtractError';
  readonly attempts: ReadonlyArray<ExtractorAttempt>;
  constructor(
    message: string,
    attempts: ReadonlyArray<ExtractorAttempt>,
    options: NicoRankingErrorOptions = {},
  ) {
    super(message, options);
    this.attempts = attempts;
  }
}

export type ExtractorAttempt = {
  readonly extractor: string;
  readonly error: string;
};

export class ParseError extends NicoRankingError {
  override readonly name = 'ParseError';
  readonly snippet?: string;
  constructor(message: string, options: NicoRankingErrorOptions & { snippet?: string } = {}) {
    super(message, options);
    if (options.snippet !== undefined) this.snippet = options.snippet;
  }
}

export class ValidationError extends NicoRankingError {
  override readonly name = 'ValidationError';
  readonly issues: ReadonlyArray<ZodIssue>;
  constructor(
    message: string,
    issues: ReadonlyArray<ZodIssue>,
    options: NicoRankingErrorOptions = {},
  ) {
    super(message, options);
    this.issues = issues;
  }
}

export function describeError(error: unknown): string {
  if (error instanceof Error) {
    const causeMsg = error.cause instanceof Error ? `: ${error.cause.message}` : '';
    return `${error.name}: ${error.message}${causeMsg}`;
  }
  return String(error);
}
