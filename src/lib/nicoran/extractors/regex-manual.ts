import { decodeHtmlEntitiesManual } from './manual-decode';
import type { Extractor, ExtractorName } from './types';

const META_RE_NAME_FIRST =
  /<meta\s+name=["']server-response["']\s+content=(?:"([^"]*)"|'([^']*)')/i;
const META_RE_CONTENT_FIRST =
  /<meta\s+content=(?:"([^"]*)"|'([^']*)')\s+name=["']server-response["']/i;

export const regexExtractor = (name: ExtractorName, decode: (s: string) => string): Extractor => ({
  name,
  extract(html: string): string {
    const m = META_RE_NAME_FIRST.exec(html) ?? META_RE_CONTENT_FIRST.exec(html);
    const captured = m ? (m[1] ?? m[2]) : undefined;
    if (captured === undefined || captured.length === 0) {
      throw new Error(`meta[name="server-response"] not found via ${name}`);
    }
    return decode(captured);
  },
});

export const regexManualExtractor = regexExtractor('regex-manual', decodeHtmlEntitiesManual);
