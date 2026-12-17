import he from 'he';
import { regexExtractor } from './regex-manual';

export const regexHeExtractor = regexExtractor('regex-he', (s) => he.decode(s));
