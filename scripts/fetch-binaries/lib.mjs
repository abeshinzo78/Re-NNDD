import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createReadStream, statSync } from 'node:fs';
import {
  chmod,
  copyFile,
  mkdir,
  readFile,
  realpath,
  rename,
  rm,
  stat,
  symlink,
  writeFile,
} from 'node:fs/promises';
import path from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { ARCHIVE_FORMATS, extractEntry } from './archive.mjs';

const HOST_TARGETS = {
  'win32-x64': 'x86_64-pc-windows-msvc',
  'linux-x64': 'x86_64-unknown-linux-gnu',
  'linux-arm64': 'aarch64-unknown-linux-gnu',
  'darwin-x64': 'x86_64-apple-darwin',
  'darwin-arm64': 'aarch64-apple-darwin',
};

const SHA256_PATTERN = /^[0-9a-f]{64}$/;

export function sha256(data) {
  return createHash('sha256').update(data).digest('hex');
}

export async function fileSha256(file) {
  const hash = createHash('sha256');
  try {
    for await (const chunk of createReadStream(file)) hash.update(chunk);
  } catch (error) {
    if (error?.code === 'ENOENT') return undefined;
    throw error;
  }
  return hash.digest('hex');
}

function rustcHost() {
  try {
    const info = execFileSync('rustc', ['-vV'], {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
      timeout: 30_000,
    });
    return /^host:\s*(\S+)/m.exec(info)?.[1];
  } catch {
    return undefined;
  }
}

export function resolveTarget({
  explicit,
  env = process.env,
  readRustcHost = rustcHost,
  platform = process.platform,
  arch = process.arch,
} = {}) {
  return explicit || env.TARGET_TRIPLE || readRustcHost() || HOST_TARGETS[`${platform}-${arch}`];
}

export function sidecarFileName(tool, target) {
  return `${tool}-${target}${target.includes('windows') ? '.exe' : ''}`;
}

export function validateManifest(manifest, { requireHashes = true } = {}) {
  const problems = [];
  const tools = Object.entries(manifest ?? {});
  if (tools.length === 0) problems.push('取得するバイナリがありません');
  for (const [tool, spec] of tools) {
    if (typeof spec?.version !== 'string' || !spec.version)
      problems.push(`${tool}: version がありません`);
    const targets = Object.entries(spec?.targets ?? {});
    if (targets.length === 0) problems.push(`${tool}: targets がありません`);
    for (const [target, entry] of targets) {
      const where = `${tool} (${target})`;
      if (!/^https:\/\//.test(entry?.url ?? ''))
        problems.push(`${where}: url は https:// で始めてください`);
      if (requireHashes && !SHA256_PATTERN.test(entry?.sha256 ?? '')) {
        problems.push(`${where}: sha256 が 64 桁の小文字 16 進数ではありません`);
      }
      const extract = entry?.extract;
      if (extract !== undefined) {
        if (!ARCHIVE_FORMATS.includes(extract?.format)) {
          problems.push(
            `${where}: extract.format は ${ARCHIVE_FORMATS.join(' / ')} のどれかにしてください`,
          );
        }
        if (typeof extract?.path !== 'string' || !extract.path)
          problems.push(`${where}: extract.path が空です`);
        if (requireHashes && !SHA256_PATTERN.test(extract?.sha256 ?? '')) {
          problems.push(`${where}: extract.sha256 が 64 桁の小文字 16 進数ではありません`);
        }
      }
    }
  }
  if (problems.length > 0) throw new Error(`sidecars.json が不正です:\n  ${problems.join('\n  ')}`);
  return manifest;
}

export async function loadManifest(file, options) {
  return validateManifest(JSON.parse(await readFile(file, 'utf8')), options);
}

function describeError(error) {
  const cause = error?.cause?.message ?? error?.cause?.code;
  return cause ? `${error.message} (${cause})` : String(error?.message ?? error);
}

export async function download(
  url,
  {
    fetchImpl = fetch,
    attempts = 4,
    backoffMs = 2_000,
    timeoutMs = 15 * 60_000,
    log = () => {},
  } = {},
) {
  for (let attempt = 1; ; attempt++) {
    try {
      const response = await fetchImpl(url, {
        redirect: 'follow',
        signal: AbortSignal.timeout(timeoutMs),
      });
      if (!response.ok) {
        const status = response.status;
        throw Object.assign(new Error(`HTTP ${status}: ${url}`), {
          retryable: status === 408 || status === 429 || status >= 500,
        });
      }
      return Buffer.from(await response.arrayBuffer());
    } catch (error) {
      if (attempt >= attempts || error?.retryable === false) {
        if (error?.retryable !== undefined) throw error;
        throw new Error(`${url} を取得できません: ${describeError(error)}`, { cause: error });
      }
      log(`    再試行します (${attempt}/${attempts - 1}): ${describeError(error)}`);
      await sleep(backoffMs * 2 ** (attempt - 1));
    }
  }
}

function assertSha256(data, expected, label) {
  const actual = sha256(data);
  if (actual !== expected) {
    throw new Error(
      `${label} の SHA-256 が sidecars.json と一致しません\n    期待値: ${expected}\n    実際:   ${actual}`,
    );
  }
}

async function ensureExecutable(file) {
  if (process.platform === 'win32') return;
  const { mode } = await stat(file);
  if ((mode & 0o111) !== 0o111) await chmod(file, 0o755);
}

async function writeExecutable(dest, data) {
  await mkdir(path.dirname(dest), { recursive: true });
  const partial = `${dest}.${process.pid}.partial`;
  try {
    await writeFile(partial, data);
    await chmod(partial, 0o755);
    await rename(partial, dest);
  } catch (error) {
    await rm(partial, { force: true });
    if (error?.code === 'EPERM' || error?.code === 'EBUSY') {
      error.message += ` (${dest} を使っているプロセスを終了してから再実行してください)`;
    }
    throw error;
  }
}

export async function installSidecar({
  tool,
  version,
  target,
  entry,
  binDir,
  force = false,
  fetchImpl,
  log = () => {},
}) {
  const dest = path.join(binDir, sidecarFileName(tool, target));
  if (!force && (await fileSha256(dest)) === (entry.extract?.sha256 ?? entry.sha256)) {
    await ensureExecutable(dest);
    log(`==> ${tool} ${version}: 取得済み (${dest})`);
    return 'unchanged';
  }
  log(`==> ${tool} ${version}: ${entry.url}`);
  const started = Date.now();
  const payload = await download(entry.url, { fetchImpl, log });
  assertSha256(payload, entry.sha256, entry.url);
  let binary = payload;
  if (entry.extract) {
    binary = await extractEntry(payload, entry.extract);
    assertSha256(binary, entry.extract.sha256, `${entry.url} の ${entry.extract.path}`);
  }
  await writeExecutable(dest, binary);
  const seconds = ((Date.now() - started) / 1000).toFixed(1);
  log(`    ${(payload.length / 1e6).toFixed(1)} MB, ${seconds} 秒, SHA-256 一致 -> ${dest}`);
  return 'installed';
}

export function findOnPath(tool, { env = process.env, platform = process.platform } = {}) {
  const fileName = platform === 'win32' ? `${tool}.exe` : tool;
  const dirs = (env.PATH ?? env.Path ?? '').split(path.delimiter).filter(Boolean);
  for (const dir of dirs) {
    const candidate = path.join(dir, fileName);
    try {
      if (statSync(candidate).isFile()) return candidate;
    } catch {
      continue;
    }
  }
  return undefined;
}

export async function linkFromPath({ tool, target, binDir, env, platform, log = () => {} }) {
  const found = findOnPath(tool, { env, platform });
  if (!found) throw new Error(`${tool} が PATH にありません`);
  const source = await realpath(found);
  const dest = path.join(binDir, sidecarFileName(tool, target));
  await mkdir(binDir, { recursive: true });
  await rm(dest, { force: true });
  try {
    await symlink(source, dest);
    log(`==> ${tool}: ${dest} -> ${source}`);
  } catch (error) {
    if (error?.code !== 'EPERM') throw error;
    await copyFile(source, dest);
    log(`==> ${tool}: シンボリックリンクを作れないため ${source} を ${dest} にコピーしました`);
  }
}

export async function updateManifestHashes(manifest, { fetchImpl, log = () => {} } = {}) {
  const entriesByUrl = new Map();
  for (const spec of Object.values(manifest)) {
    for (const entry of Object.values(spec.targets)) {
      entriesByUrl.set(entry.url, [...(entriesByUrl.get(entry.url) ?? []), entry]);
    }
  }
  for (const [url, entries] of entriesByUrl) {
    log(`==> ${url}`);
    const payload = await download(url, { fetchImpl, log });
    const digest = sha256(payload);
    for (const entry of entries) {
      entry.sha256 = digest;
      if (entry.extract) entry.extract.sha256 = sha256(await extractEntry(payload, entry.extract));
    }
  }
  return manifest;
}
