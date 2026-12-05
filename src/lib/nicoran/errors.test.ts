import { describe, expect, it } from 'vitest';
import {
  AbortError,
  ExtractError,
  FetchError,
  NicoRankingError,
  ParseError,
  TimeoutError,
  ValidationError,
  describeError,
} from './errors';

describe('error hierarchy', () => {
  it('all extend NicoRankingError and Error', () => {
    const instances = [
      new FetchError('m'),
      new ExtractError('m', []),
      new ParseError('m'),
      new ValidationError('m', []),
      new TimeoutError('m'),
      new AbortError('m'),
    ];
    for (const inst of instances) {
      expect(inst).toBeInstanceOf(NicoRankingError);
      expect(inst).toBeInstanceOf(Error);
      expect(inst.name.length).toBeGreaterThan(0);
    }
  });

  it('preserves cause via Error options', () => {
    const cause = new Error('boom');
    const e = new NicoRankingError('outer', { cause });
    expect(e.cause).toBe(cause);
  });

  it('FetchError holds status/statusText', () => {
    const e = new FetchError('hi', {
      status: 503,
      statusText: 'Service Unavailable',
      url: 'http://x',
    });
    expect(e.status).toBe(503);
    expect(e.statusText).toBe('Service Unavailable');
    expect(e.url).toBe('http://x');
  });

  it('ValidationError holds zod issues', () => {
    const e = new ValidationError('bad', [
      { code: 'custom', message: 'fail', path: ['x'] } as never,
    ]);
    expect(e.issues).toHaveLength(1);
  });

  it('describeError handles errors and primitives', () => {
    const err = new Error('boom');
    expect(describeError(err)).toBe('Error: boom');
    expect(describeError('plain')).toBe('plain');
  });
});
