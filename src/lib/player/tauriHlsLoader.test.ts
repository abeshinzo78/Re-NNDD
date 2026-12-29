import { describe, expect, it, vi } from 'vitest';
import type { LoaderContext } from 'hls.js';

vi.mock('$lib/api', () => ({ fetchHlsResource: vi.fn() }));

import { describeResource } from './tauriHlsLoader';

const context = (path: string): LoaderContext => ({
  url: `https://delivery.domand.nicovideo.jp/${path}?session=s&Policy=p&Signature=sig`,
  responseType: 'arraybuffer',
});

describe('describeResource', () => {
  it('leaves the key bytes and the signed query out of the log line', () => {
    const line = describeResource(context('v/key'), new Uint8Array(16).fill(0xab));
    expect(line).toContain('kind=aes-key bytes=16 ');
    expect(line).not.toContain('abab');
    expect(line).not.toContain('Signature');
    expect(line).not.toContain('session=');
  });

  it('keeps the leading bytes of other resources for diagnosis', () => {
    const line = describeResource(context('v/1.cmfv'), new Uint8Array(32).fill(0xab));
    expect(line).toContain('kind=media-segment bytes=32 ');
    expect(line).toContain(`firstHex=${'ab'.repeat(16)} `);
    expect(line).toContain('/v/1.cmfv');
    expect(line).not.toContain('Signature');
  });
});
