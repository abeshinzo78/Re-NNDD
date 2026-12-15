import { ParseError } from '../errors';

export function parseJsonText(jsonText: string): unknown {
  try {
    return JSON.parse(jsonText);
  } catch (error) {
    const snippet = jsonText.length > 200 ? `${jsonText.slice(0, 200)}…` : jsonText;
    throw new ParseError('Failed to JSON.parse server-response content', {
      cause: error,
      snippet,
    });
  }
}
