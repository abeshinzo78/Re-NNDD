import { spawn } from 'node:child_process';
import { inflateRawSync } from 'node:zlib';

const END_OF_CENTRAL_DIRECTORY = 0x06054b50;
const ZIP64_LOCATOR = 0x07064b50;
const ZIP64_END_OF_CENTRAL_DIRECTORY = 0x06064b50;
const CENTRAL_DIRECTORY_HEADER = 0x02014b50;
const LOCAL_FILE_HEADER = 0x04034b50;
const ZIP64_EXTRA_FIELD = 0x0001;
const U16_MAX = 0xffff;
const U32_MAX = 0xffffffff;

function findEndOfCentralDirectory(zip) {
  const lowest = Math.max(0, zip.length - 22 - U16_MAX);
  for (let offset = zip.length - 22; offset >= lowest; offset--) {
    if (zip.readUInt32LE(offset) === END_OF_CENTRAL_DIRECTORY) return offset;
  }
  throw new Error('zip の終端レコードが見つかりません');
}

function locateCentralDirectory(zip) {
  const end = findEndOfCentralDirectory(zip);
  const count = zip.readUInt16LE(end + 10);
  const offset = zip.readUInt32LE(end + 16);
  if (count !== U16_MAX && offset !== U32_MAX) return { count, offset };

  const locator = end - 20;
  if (locator < 0 || zip.readUInt32LE(locator) !== ZIP64_LOCATOR) {
    throw new Error('zip の ZIP64 ロケータが見つかりません');
  }
  const record = Number(zip.readBigUInt64LE(locator + 8));
  if (zip.readUInt32LE(record) !== ZIP64_END_OF_CENTRAL_DIRECTORY) {
    throw new Error('zip の ZIP64 終端レコードが壊れています');
  }
  return {
    count: Number(zip.readBigUInt64LE(record + 32)),
    offset: Number(zip.readBigUInt64LE(record + 48)),
  };
}

function applyZip64Extra(zip, start, end, entry) {
  for (let field = start; field + 4 <= end; ) {
    const id = zip.readUInt16LE(field);
    const size = zip.readUInt16LE(field + 2);
    if (id === ZIP64_EXTRA_FIELD) {
      let cursor = field + 4;
      for (const key of ['size', 'compressedSize', 'localOffset']) {
        if (entry[key] === U32_MAX) {
          entry[key] = Number(zip.readBigUInt64LE(cursor));
          cursor += 8;
        }
      }
      return;
    }
    field += 4 + size;
  }
}

function* centralDirectoryEntries(zip) {
  const { count, offset } = locateCentralDirectory(zip);
  let cursor = offset;
  for (let index = 0; index < count; index++) {
    if (zip.readUInt32LE(cursor) !== CENTRAL_DIRECTORY_HEADER) {
      throw new Error('zip のセントラルディレクトリが壊れています');
    }
    const nameLength = zip.readUInt16LE(cursor + 28);
    const extraLength = zip.readUInt16LE(cursor + 30);
    const commentLength = zip.readUInt16LE(cursor + 32);
    const nameStart = cursor + 46;
    const entry = {
      name: zip.toString('utf8', nameStart, nameStart + nameLength),
      flags: zip.readUInt16LE(cursor + 8),
      method: zip.readUInt16LE(cursor + 10),
      compressedSize: zip.readUInt32LE(cursor + 20),
      size: zip.readUInt32LE(cursor + 24),
      localOffset: zip.readUInt32LE(cursor + 42),
    };
    const extraStart = nameStart + nameLength;
    applyZip64Extra(zip, extraStart, extraStart + extraLength, entry);
    yield entry;
    cursor = extraStart + extraLength + commentLength;
  }
}

function readEntryData(zip, entry) {
  if (entry.flags & 0x1) throw new Error(`zip の ${entry.name} は暗号化されています`);
  const header = entry.localOffset;
  if (zip.readUInt32LE(header) !== LOCAL_FILE_HEADER) {
    throw new Error(`zip の ${entry.name} のローカルヘッダが壊れています`);
  }
  const start = header + 30 + zip.readUInt16LE(header + 26) + zip.readUInt16LE(header + 28);
  const raw = zip.subarray(start, start + entry.compressedSize);
  let data;
  if (entry.method === 0) data = raw;
  else if (entry.method === 8) data = inflateRawSync(raw);
  else throw new Error(`zip の ${entry.name} の圧縮方式 (${entry.method}) には対応していません`);
  if (data.length !== entry.size) {
    throw new Error(`zip の ${entry.name} を展開したサイズが一致しません`);
  }
  return data;
}

function extractZipEntry(zip, name) {
  const baseName = name.slice(name.lastIndexOf('/') + 1);
  const similar = [];
  for (const entry of centralDirectoryEntries(zip)) {
    if (entry.name === name) return readEntryData(zip, entry);
    if (entry.name.endsWith(`/${baseName}`) || entry.name === baseName) similar.push(entry.name);
  }
  const hint = similar.length > 0 ? ` (同名のファイル: ${similar.join(', ')})` : '';
  throw new Error(`zip に ${name} がありません${hint}`);
}

function extractTarXzEntry(archive, name) {
  return new Promise((resolve, reject) => {
    const tar = spawn('tar', ['-xJO', '-f', '-', name], { stdio: ['pipe', 'pipe', 'pipe'] });
    const chunks = [];
    let stderr = '';
    tar.stdout.on('data', (chunk) => chunks.push(chunk));
    tar.stderr.on('data', (chunk) => {
      stderr += chunk;
    });
    tar.stdin.on('error', () => {});
    tar.on('error', (error) => {
      reject(
        error.code === 'ENOENT'
          ? new Error('tar.xz の展開に使う tar コマンドが見つかりません')
          : error,
      );
    });
    tar.on('close', (code) => {
      if (code === 0) resolve(Buffer.concat(chunks));
      else
        reject(
          new Error(
            `tar.xz から ${name} を取り出せません (tar の終了コード ${code}): ${stderr.trim()}`,
          ),
        );
    });
    tar.stdin.end(archive);
  });
}

export const ARCHIVE_FORMATS = ['zip', 'tar.xz'];

export async function extractEntry(archive, { format, path }) {
  if (format === 'zip') return extractZipEntry(archive, path);
  if (format === 'tar.xz') return extractTarXzEntry(archive, path);
  throw new Error(`アーカイブ形式 ${format} には対応していません`);
}
