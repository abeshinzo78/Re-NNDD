// @vitest-environment node
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { deflateRawSync } from 'node:zlib';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  download,
  findOnPath,
  installSidecar,
  linkFromPath,
  loadManifest,
  resolveTarget,
  sha256,
  sidecarFileName,
  updateManifestHashes,
  validateManifest,
} from './lib.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..', '..');

function storedZip(name, data) {
  const fileName = Buffer.from(name);
  const body = deflateRawSync(data);
  const local = Buffer.alloc(30);
  local.writeUInt32LE(0x04034b50, 0);
  local.writeUInt16LE(8, 8);
  local.writeUInt32LE(body.length, 18);
  local.writeUInt32LE(data.length, 22);
  local.writeUInt16LE(fileName.length, 26);
  const central = Buffer.alloc(46);
  central.writeUInt32LE(0x02014b50, 0);
  central.writeUInt16LE(8, 10);
  central.writeUInt32LE(body.length, 20);
  central.writeUInt32LE(data.length, 24);
  central.writeUInt16LE(fileName.length, 28);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(1, 8);
  end.writeUInt16LE(1, 10);
  end.writeUInt32LE(central.length + fileName.length, 12);
  end.writeUInt32LE(local.length + fileName.length + body.length, 16);
  return Buffer.concat([local, fileName, body, central, fileName, end]);
}

function fakeFetch(routes) {
  const calls = [];
  const impl = async (url) => {
    calls.push(url);
    const route = routes[url];
    const next = Array.isArray(route) ? route.shift() : route;
    if (next === undefined) return new Response('not found', { status: 404 });
    if (next instanceof Error) throw next;
    if (typeof next === 'number') return new Response('error', { status: next });
    return new Response(next);
  };
  return { impl, calls };
}

let binDir;
beforeEach(() => {
  binDir = mkdtempSync(path.join(tmpdir(), 'fetch-binaries-'));
});
afterEach(() => {
  rmSync(binDir, { recursive: true, force: true });
});

describe('sidecars.json', () => {
  it('検証を通り、tauri.conf.json の externalBin と同じバイナリを持つ', async () => {
    const manifest = await loadManifest(path.join(here, 'sidecars.json'));
    const conf = JSON.parse(readFileSync(path.join(root, 'src-tauri', 'tauri.conf.json'), 'utf8'));
    const externalBins = conf.bundle.externalBin.map((bin) => path.posix.basename(bin)).sort();
    expect(Object.keys(manifest).sort()).toEqual(externalBins);
  });

  it('リリース用ワークフローがビルドする全 target を持つ', async () => {
    const manifest = await loadManifest(path.join(here, 'sidecars.json'));
    for (const workflow of ['release.yml', 'release-dryrun.yml']) {
      const yaml = readFileSync(path.join(root, '.github', 'workflows', workflow), 'utf8');
      const targets = [...yaml.matchAll(/^\s+target:\s*(\S+)\s*$/gm)].map((match) => match[1]);
      expect(targets.length).toBeGreaterThan(0);
      for (const target of targets) {
        for (const [tool, spec] of Object.entries(manifest)) {
          expect(spec.targets[target], `${workflow}: ${tool} (${target})`).toBeDefined();
        }
      }
    }
  });
});

describe('validateManifest', () => {
  const hash = 'a'.repeat(64);

  it('ハッシュの抜けや不正な URL・形式をまとめて報告する', () => {
    const manifest = {
      ffmpeg: {
        version: '9.1',
        targets: {
          'x86_64-pc-windows-msvc': { url: 'http://example.com/ffmpeg.zip', sha256: hash },
          'x86_64-apple-darwin': { url: 'https://example.com/ffmpeg.zip', sha256: 'ABC' },
          'x86_64-unknown-linux-gnu': {
            url: 'https://example.com/ffmpeg.7z',
            sha256: hash,
            extract: { format: '7z', path: '', sha256: hash },
          },
        },
      },
    };
    let message = '';
    try {
      validateManifest(manifest);
    } catch (error) {
      message = error.message;
    }
    expect(message).toContain('ffmpeg (x86_64-pc-windows-msvc): url');
    expect(message).toContain('ffmpeg (x86_64-apple-darwin): sha256');
    expect(message).toContain('ffmpeg (x86_64-unknown-linux-gnu): extract.format');
    expect(message).toContain('ffmpeg (x86_64-unknown-linux-gnu): extract.path');
  });

  it('--update-hashes 用にはハッシュの空欄を許す', () => {
    const manifest = {
      ffmpeg: {
        version: '9.1',
        targets: {
          'x86_64-apple-darwin': {
            url: 'https://example.com/ffmpeg.zip',
            extract: { format: 'zip', path: 'ffmpeg' },
          },
        },
      },
    };
    expect(() => validateManifest(manifest)).toThrow('sha256');
    expect(validateManifest(manifest, { requireHashes: false })).toBe(manifest);
  });
});

describe('resolveTarget', () => {
  const noRustc = () => undefined;

  it('--target、TARGET_TRIPLE、rustc のホスト、Node のプラットフォームの順に決める', () => {
    const env = { TARGET_TRIPLE: 'aarch64-apple-darwin' };
    const rustc = () => 'x86_64-unknown-linux-gnu';
    expect(resolveTarget({ explicit: 'x86_64-apple-darwin', env, readRustcHost: rustc })).toBe(
      'x86_64-apple-darwin',
    );
    expect(resolveTarget({ env, readRustcHost: rustc })).toBe('aarch64-apple-darwin');
    expect(resolveTarget({ env: {}, readRustcHost: rustc })).toBe('x86_64-unknown-linux-gnu');
    expect(resolveTarget({ env: {}, readRustcHost: noRustc, platform: 'win32', arch: 'x64' })).toBe(
      'x86_64-pc-windows-msvc',
    );
    expect(
      resolveTarget({ env: {}, readRustcHost: noRustc, platform: 'darwin', arch: 'arm64' }),
    ).toBe('aarch64-apple-darwin');
    expect(
      resolveTarget({ env: {}, readRustcHost: noRustc, platform: 'freebsd', arch: 'x64' }),
    ).toBeUndefined();
  });
});

it('Windows の target だけ .exe を付ける', () => {
  expect(sidecarFileName('ffmpeg', 'x86_64-pc-windows-msvc')).toBe(
    'ffmpeg-x86_64-pc-windows-msvc.exe',
  );
  expect(sidecarFileName('yt-dlp', 'aarch64-apple-darwin')).toBe('yt-dlp-aarch64-apple-darwin');
});

describe('download', () => {
  const url = 'https://example.com/yt-dlp';

  it('5xx と通信エラーは再試行する', async () => {
    const network = new TypeError('fetch failed', { cause: new Error('ECONNRESET') });
    const { impl, calls } = fakeFetch({ [url]: [503, network, Buffer.from('ok')] });
    const log = [];
    const body = await download(url, {
      fetchImpl: impl,
      backoffMs: 0,
      log: (line) => log.push(line),
    });
    expect(body.toString()).toBe('ok');
    expect(calls).toHaveLength(3);
    expect(log.join('\n')).toContain('ECONNRESET');
  });

  it('4xx は再試行せずに失敗する', async () => {
    const { impl, calls } = fakeFetch({});
    await expect(download(url, { fetchImpl: impl, backoffMs: 0 })).rejects.toThrow('HTTP 404');
    expect(calls).toHaveLength(1);
  });

  it('回数を使い切ったら最後のエラーで失敗する', async () => {
    const { impl, calls } = fakeFetch({ [url]: [502, 502, 502] });
    await expect(download(url, { fetchImpl: impl, backoffMs: 0, attempts: 3 })).rejects.toThrow(
      'HTTP 502',
    );
    expect(calls).toHaveLength(3);
  });

  it('通信エラーで諦めたときは URL と原因を示す', async () => {
    const network = () =>
      new TypeError('fetch failed', { cause: new Error('getaddrinfo ENOTFOUND') });
    const { impl } = fakeFetch({ [url]: [network(), network()] });
    await expect(download(url, { fetchImpl: impl, backoffMs: 0, attempts: 2 })).rejects.toThrow(
      `${url} を取得できません: fetch failed (getaddrinfo ENOTFOUND)`,
    );
  });
});

describe('installSidecar', () => {
  const ytdlp = Buffer.from('#!/usr/bin/env python3\nprint("yt-dlp")\n');
  const url = 'https://example.com/yt-dlp_linux';
  const entry = { url, sha256: sha256(ytdlp) };
  const target = 'x86_64-unknown-linux-gnu';
  const dest = () => path.join(binDir, 'yt-dlp-x86_64-unknown-linux-gnu');
  const install = (fetchImpl, options = {}) =>
    installSidecar({
      tool: 'yt-dlp',
      version: '2026.12.06',
      target,
      entry,
      binDir,
      fetchImpl,
      ...options,
    });

  it('取得して照合したものを実行可能にして置き、同じ版なら取り直さない', async () => {
    const { impl, calls } = fakeFetch({ [url]: [ytdlp, ytdlp] });
    await expect(install(impl)).resolves.toBe('installed');
    expect(readFileSync(dest())).toEqual(ytdlp);
    if (process.platform !== 'win32') expect(statSync(dest()).mode & 0o777).toBe(0o755);
    await expect(install(impl)).resolves.toBe('unchanged');
    expect(calls).toHaveLength(1);
    await expect(install(impl, { force: true })).resolves.toBe('installed');
    expect(calls).toHaveLength(2);
  });

  it.skipIf(process.platform === 'win32')(
    '照合の通るファイルに実行権限が無ければ付け直す',
    async () => {
      const { impl, calls } = fakeFetch({ [url]: ytdlp });
      await install(impl);
      chmodSync(dest(), 0o644);
      await expect(install(impl)).resolves.toBe('unchanged');
      expect(statSync(dest()).mode & 0o777).toBe(0o755);
      expect(calls).toHaveLength(1);
    },
  );

  it('中身が違うもの (空のスタブや別の版) が置いてあれば取り直す', async () => {
    writeFileSync(dest(), '');
    const { impl } = fakeFetch({ [url]: ytdlp });
    await expect(install(impl)).resolves.toBe('installed');
    expect(readFileSync(dest())).toEqual(ytdlp);
  });

  it('SHA-256 が合わなければ失敗し、置いてあったファイルに触らない', async () => {
    writeFileSync(dest(), 'previous');
    const { impl } = fakeFetch({ [url]: Buffer.from('tampered') });
    await expect(install(impl)).rejects.toThrow('SHA-256');
    expect(readFileSync(dest(), 'utf8')).toBe('previous');
    expect(readdirSync(binDir)).toEqual(['yt-dlp-x86_64-unknown-linux-gnu']);
  });

  it('アーカイブから取り出したバイナリも照合する', async () => {
    const ffmpeg = Buffer.from('ffmpeg binary');
    const archive = storedZip('ffmpeg', ffmpeg);
    const zipUrl = 'https://example.com/ffmpeg.zip';
    const zipEntry = (binarySha) => ({
      url: zipUrl,
      sha256: sha256(archive),
      extract: { format: 'zip', path: 'ffmpeg', sha256: binarySha },
    });
    const run = (zipSpec) =>
      installSidecar({
        tool: 'ffmpeg',
        version: '9.1',
        target: 'aarch64-apple-darwin',
        entry: zipSpec,
        binDir,
        fetchImpl: fakeFetch({ [zipUrl]: archive }).impl,
      });

    await expect(run(zipEntry('b'.repeat(64)))).rejects.toThrow('ffmpeg.zip の ffmpeg の SHA-256');
    expect(existsSync(path.join(binDir, 'ffmpeg-aarch64-apple-darwin'))).toBe(false);
    await expect(run(zipEntry(sha256(ffmpeg)))).resolves.toBe('installed');
    expect(readFileSync(path.join(binDir, 'ffmpeg-aarch64-apple-darwin'))).toEqual(ffmpeg);
  });
});

describe('--system', () => {
  it('PATH 上のバイナリを target 名で置く', async () => {
    const pathDir = path.join(binDir, 'path');
    mkdirSync(pathDir);
    const exe = process.platform === 'win32' ? 'yt-dlp.exe' : 'yt-dlp';
    writeFileSync(path.join(pathDir, exe), 'system yt-dlp');
    const env = { PATH: ['/nonexistent', pathDir].join(path.delimiter) };

    expect(findOnPath('yt-dlp', { env })).toBe(path.join(pathDir, exe));
    await linkFromPath({ tool: 'yt-dlp', target: 'x86_64-pc-windows-msvc', binDir, env });
    expect(readFileSync(path.join(binDir, 'yt-dlp-x86_64-pc-windows-msvc.exe'), 'utf8')).toBe(
      'system yt-dlp',
    );
    await expect(
      linkFromPath({ tool: 'ffmpeg', target: 'x86_64-pc-windows-msvc', binDir, env }),
    ).rejects.toThrow('PATH');
  });
});

it('--update-hashes は URL ごとに 1 回だけ取得してハッシュを書き直す', async () => {
  const ffmpeg = Buffer.from('ffmpeg binary');
  const archive = storedZip('ffmpeg', ffmpeg);
  const mac = Buffer.from('yt-dlp macos');
  const manifest = {
    'yt-dlp': {
      version: '2026.12.06',
      targets: {
        'x86_64-apple-darwin': { url: 'https://example.com/yt-dlp_macos', sha256: '' },
        'aarch64-apple-darwin': { url: 'https://example.com/yt-dlp_macos', sha256: '' },
      },
    },
    ffmpeg: {
      version: '9.1',
      targets: {
        'aarch64-apple-darwin': {
          url: 'https://example.com/ffmpeg.zip',
          sha256: '',
          extract: { format: 'zip', path: 'ffmpeg', sha256: '' },
        },
      },
    },
  };
  const { impl, calls } = fakeFetch({
    'https://example.com/yt-dlp_macos': mac,
    'https://example.com/ffmpeg.zip': archive,
  });
  await updateManifestHashes(manifest, { fetchImpl: impl });
  expect(calls).toEqual(['https://example.com/yt-dlp_macos', 'https://example.com/ffmpeg.zip']);
  expect(manifest['yt-dlp'].targets['aarch64-apple-darwin'].sha256).toBe(sha256(mac));
  expect(manifest.ffmpeg.targets['aarch64-apple-darwin'].sha256).toBe(sha256(archive));
  expect(manifest.ffmpeg.targets['aarch64-apple-darwin'].extract.sha256).toBe(sha256(ffmpeg));
  expect(validateManifest(manifest)).toBe(manifest);
});
