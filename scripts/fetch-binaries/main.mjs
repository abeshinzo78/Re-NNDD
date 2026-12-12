#!/usr/bin/env node
import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import {
  installSidecar,
  linkFromPath,
  loadManifest,
  resolveTarget,
  updateManifestHashes,
  validateManifest,
} from './lib.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..', '..');
const manifestPath = path.join(here, 'sidecars.json');
const binDir = path.join(root, 'src-tauri', 'binaries');

const usage = `使い方: npm run fetch-binaries -- [オプション]

yt-dlp と ffmpeg を scripts/fetch-binaries/sidecars.json で固定した版で取得し、
SHA-256 を照合してから src-tauri/binaries/<名前>-<target triple> に置きます。
同じ版が置いてあれば取得しません。

  --target <triple>  取得する target triple (既定: 環境変数 TARGET_TRIPLE、なければ rustc のホスト)
  --system           PATH 上の yt-dlp / ffmpeg を置く (開発用。シンボリックリンクを作れなければコピー)
  --force            置いてあっても取得し直す
  --update-hashes    sidecars.json の各 URL を取得して SHA-256 を書き直す (版を上げるとき用)
  -h, --help         このヘルプを表示する`;

async function main(argv) {
  const { values: options } = parseArgs({
    args: argv,
    options: {
      target: { type: 'string' },
      system: { type: 'boolean', default: false },
      force: { type: 'boolean', default: false },
      'update-hashes': { type: 'boolean', default: false },
      help: { type: 'boolean', short: 'h', default: false },
    },
  });
  if (options.help) {
    console.log(usage);
    return;
  }

  if (options['update-hashes']) {
    const manifest = validateManifest(JSON.parse(await readFile(manifestPath, 'utf8')), {
      requireHashes: false,
    });
    await updateManifestHashes(manifest, { log: console.log });
    await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);
    console.log(`==> ${path.relative(root, manifestPath)} を更新しました`);
    return;
  }

  const manifest = await loadManifest(manifestPath);
  const target = resolveTarget({ explicit: options.target });
  if (!target) {
    throw new Error(
      'target triple を決められません。--target か環境変数 TARGET_TRIPLE で指定してください',
    );
  }
  console.log(`==> target triple: ${target}`);

  if (options.system) {
    for (const tool of Object.keys(manifest)) {
      await linkFromPath({ tool, target, binDir, log: console.log });
    }
    return;
  }

  const missing = Object.entries(manifest)
    .filter(([, spec]) => !spec.targets[target])
    .map(([tool, spec]) => `${tool} (対応: ${Object.keys(spec.targets).join(', ')})`);
  if (missing.length > 0) {
    throw new Error(`${target} 向けの取得元が sidecars.json にありません: ${missing.join('; ')}`);
  }
  for (const [tool, spec] of Object.entries(manifest)) {
    await installSidecar({
      tool,
      version: spec.version,
      target,
      entry: spec.targets[target],
      binDir,
      force: options.force,
      log: console.log,
    });
  }
}

main(process.argv.slice(2)).catch((error) => {
  console.error(`error: ${error?.message ?? error}`);
  process.exitCode = 1;
});
