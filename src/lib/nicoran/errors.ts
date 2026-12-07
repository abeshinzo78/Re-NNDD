import type { ZodIssue } from 'zod';

export type NicoRankingErrorOptions = {
  cause?: unknown;
  url?: string;
  attempt?: number;
};

export class NicoRankingError extends Error {
  override readonly name: string = 'NicoRankingError';
  readonly url?: string;
  readonly attempt?: number;
  constructor(message: string, options: NicoRankingErrorOptions = {}) {
    super(message, options.cause === undefined ? undefined : { cause: options.cause });
    if (options.url !== undefined) this.url = options.url;
    if (options.attempt !== undefined) this.attempt = options.attempt;
  }
}

export class FetchError extends NicoRankingError {
  override readonly name = 'FetchError';
  readonly status?: number;
  readonly statusText?: string;
  constructor(
    message: string,
    options: NicoRankingErrorOptions & { status?: number; statusText?: string } = {},
  ) {
    super(message, options);
    if (options.status !== undefined) this.status = options.status;
    if (options.statusText !== undefined) this.statusText = options.statusText;
  }
}

export class TimeoutError extends NicoRankingError {
  override readonly name = 'TimeoutError';
}

export class AbortError extends NicoRankingError {
  override readonly name = 'AbortError';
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
