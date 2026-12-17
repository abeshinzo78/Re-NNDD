// @vitest-environment node
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { extractEntry } from './archive.mjs';
import { makeZip } from './testZip.mjs';

const binary = Buffer.from('\u007fELF fake ffmpeg binary '.repeat(64));

describe('zip', () => {
  it('取り出したいパスのエントリだけを展開する', async () => {
    const zip = makeZip([
      { name: 'ffmpeg-9.1/bin/ffprobe.exe', data: Buffer.from('ffprobe') },
      { name: 'ffmpeg-9.1/bin/ffmpeg.exe', data: binary },
      { name: 'ffmpeg-9.1/LICENSE', data: Buffer.from('GPL'), method: 0 },
    ]);
    await expect(
      extractEntry(zip, { format: 'zip', path: 'ffmpeg-9.1/bin/ffmpeg.exe' }),
    ).resolves.toEqual(binary);
    await expect(extractEntry(zip, { format: 'zip', path: 'ffmpeg-9.1/LICENSE' })).resolves.toEqual(
      Buffer.from('GPL'),
    );
  });

  it('ZIP64 の終端レコードと拡張フィールドを読む', async () => {
    const zip = makeZip([{ name: 'ffmpeg', data: binary }], { zip64: true });
    await expect(extractEntry(zip, { format: 'zip', path: 'ffmpeg' })).resolves.toEqual(binary);
  });

  it('末尾にコメントがあっても終端レコードを見つける', async () => {
    const zip = makeZip([{ name: 'ffmpeg', data: binary, method: 0 }], {
      comment: 'built by test',
    });
    await expect(extractEntry(zip, { format: 'zip', path: 'ffmpeg' })).resolves.toEqual(binary);
  });

  it('無いパスを指定すると同名のファイルを挙げて失敗する', async () => {
    const zip = makeZip([{ name: 'ffmpeg-9.2/bin/ffmpeg.exe', data: binary }]);
    await expect(
      extractEntry(zip, { format: 'zip', path: 'ffmpeg-9.1/bin/ffmpeg.exe' }),
    ).rejects.toThrow('ffmpeg-9.2/bin/ffmpeg.exe');
  });

  it('暗号化されたエントリと未対応の圧縮方式は展開しない', async () => {
    const encrypted = makeZip([{ name: 'ffmpeg', data: binary, method: 0, flags: 0x1 }]);
    await expect(extractEntry(encrypted, { format: 'zip', path: 'ffmpeg' })).rejects.toThrow(
      '暗号化',
    );
    const lzma = makeZip([{ name: 'ffmpeg', data: binary, method: 14 }]);
    await expect(extractEntry(lzma, { format: 'zip', path: 'ffmpeg' })).rejects.toThrow(
      '圧縮方式 (14)',
    );
  });

  it('zip でないデータは終端レコードが無いとして失敗する', async () => {
    await expect(extractEntry(Buffer.alloc(64), { format: 'zip', path: 'ffmpeg' })).rejects.toThrow(
      '終端レコード',
    );
  });
});

describe('tar.xz', () => {
  let workDir;
  afterEach(() => {
    if (workDir) rmSync(workDir, { recursive: true, force: true });
    workDir = undefined;
  });

  function makeTarXz() {
    workDir = mkdtempSync(path.join(tmpdir(), 'fetch-binaries-tar-'));
    mkdirSync(path.join(workDir, 'ffmpeg-n9.1-linux64-gpl', 'bin'), { recursive: true });
    writeFileSync(path.join(workDir, 'ffmpeg-n9.1-linux64-gpl', 'bin', 'ffmpeg'), binary);
    writeFileSync(path.join(workDir, 'ffmpeg-n9.1-linux64-gpl', 'LICENSE.txt'), 'GPL');
    return execFileSync('tar', ['-cJf', '-', 'ffmpeg-n9.1-linux64-gpl'], {
      cwd: workDir,
      maxBuffer: 64 * 1024 * 1024,
    });
  }

  it('指定したメンバーだけを取り出す', async () => {
    const archive = makeTarXz();
    await expect(
      extractEntry(archive, { format: 'tar.xz', path: 'ffmpeg-n9.1-linux64-gpl/bin/ffmpeg' }),
    ).resolves.toEqual(binary);
  });

  it('無いメンバーを指定すると失敗する', async () => {
    const archive = makeTarXz();
    await expect(
      extractEntry(archive, { format: 'tar.xz', path: 'ffmpeg-n9.2-linux64-gpl/bin/ffmpeg' }),
    ).rejects.toThrow('ffmpeg-n9.2-linux64-gpl/bin/ffmpeg');
  });
});

it('未対応のアーカイブ形式は失敗する', async () => {
  await expect(extractEntry(Buffer.alloc(0), { format: '7z', path: 'ffmpeg.exe' })).rejects.toThrow(
    '7z',
  );
});
