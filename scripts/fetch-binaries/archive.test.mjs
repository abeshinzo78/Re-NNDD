// @vitest-environment node
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { deflateRawSync } from 'node:zlib';
import { afterEach, describe, expect, it } from 'vitest';
import { extractEntry } from './archive.mjs';

const U32_MAX = 0xffffffff;

function makeZip(files, { zip64 = false, comment = '' } = {}) {
  const locals = [];
  const centrals = [];
  let offset = 0;
  for (const { name, data, method = 8, flags = 0 } of files) {
    const body = method === 8 ? deflateRawSync(data) : data;
    const fileName = Buffer.from(name);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(flags, 6);
    local.writeUInt16LE(method, 8);
    local.writeUInt32LE(body.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(fileName.length, 26);

    let extra = Buffer.alloc(0);
    if (zip64) {
      extra = Buffer.alloc(28);
      extra.writeUInt16LE(0x0001, 0);
      extra.writeUInt16LE(24, 2);
      extra.writeBigUInt64LE(BigInt(data.length), 4);
      extra.writeBigUInt64LE(BigInt(body.length), 12);
      extra.writeBigUInt64LE(BigInt(offset), 20);
    }
    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(flags, 8);
    central.writeUInt16LE(method, 10);
    central.writeUInt32LE(zip64 ? U32_MAX : body.length, 20);
    central.writeUInt32LE(zip64 ? U32_MAX : data.length, 24);
    central.writeUInt16LE(fileName.length, 28);
    central.writeUInt16LE(extra.length, 30);
    central.writeUInt32LE(zip64 ? U32_MAX : offset, 42);

    locals.push(local, fileName, body);
    centrals.push(central, fileName, extra);
    offset += local.length + fileName.length + body.length;
  }
  const centralDirectory = Buffer.concat(centrals);
  const tail = [];
  if (zip64) {
    const record = Buffer.alloc(56);
    record.writeUInt32LE(0x06064b50, 0);
    record.writeBigUInt64LE(44n, 4);
    record.writeBigUInt64LE(BigInt(files.length), 24);
    record.writeBigUInt64LE(BigInt(files.length), 32);
    record.writeBigUInt64LE(BigInt(centralDirectory.length), 40);
    record.writeBigUInt64LE(BigInt(offset), 48);
    const locator = Buffer.alloc(20);
    locator.writeUInt32LE(0x07064b50, 0);
    locator.writeBigUInt64LE(BigInt(offset + centralDirectory.length), 8);
    locator.writeUInt32LE(1, 16);
    tail.push(record, locator);
  }
  const commentBytes = Buffer.from(comment);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(zip64 ? 0xffff : files.length, 8);
  end.writeUInt16LE(zip64 ? 0xffff : files.length, 10);
  end.writeUInt32LE(zip64 ? U32_MAX : centralDirectory.length, 12);
  end.writeUInt32LE(zip64 ? U32_MAX : offset, 16);
  end.writeUInt16LE(commentBytes.length, 20);
  return Buffer.concat([...locals, centralDirectory, ...tail, end, commentBytes]);
}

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
