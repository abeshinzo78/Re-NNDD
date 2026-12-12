import { ZodError } from 'zod';
import { ValidationError } from '../errors';
import { ServerResponseSchema, type ServerResponse } from '../types';
import { parseJsonText } from './json';

export function parseServerResponseJson(jsonText: string): ServerResponse {
  const raw = parseJsonText(jsonText);
  try {
    return ServerResponseSchema.parse(raw);
  } catch (error) {
    if (error instanceof ZodError) {
      throw new ValidationError('server-response payload failed schema validation', error.issues, {
        cause: error,
      });
    }
    throw error;
  }
}
