#!/usr/bin/env node

import { spawn } from 'node:child_process';
import { writeFileSync, mkdirSync, existsSync, openSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, resolve, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
export const REPO = resolve(HERE, '..', '..');
const PORT = Number(process.env.PORT || 4444);
const NATIVE_PORT = Number(process.env.NATIVE_PORT || PORT + 1);
const BASE = `http://127.0.0.1:${PORT}`;
const APP_BIN = process.env.APP_BIN || resolve(REPO, 'target/debug/nndd-next');
const OUT_DIR = process.env.OUT_DIR || '/tmp/re-nndd-shots';

const ELEMENT_KEY = 'element-6066-11e4-a52e-4f735466cecf';

export const ROUTES = [
  ['/', 'home'],
  ['/library', 'library'],
  ['/ranking', 'ranking'],
  ['/search', 'search'],
  ['/playlists', 'playlists'],
  ['/downloads', 'downloads'],
  ['/history', 'history'],
  ['/ng', 'ng'],
  ['/settings', 'settings'],
];

for (const [k, v] of Object.entries({
  WEBKIT_DISABLE_COMPOSITING_MODE: '1',
  WEBKIT_DISABLE_DMABUF_RENDERER: '1',
  LIBGL_ALWAYS_SOFTWARE: '1',
  GDK_BACKEND: 'x11',
})) {
  if (!process.env[k]) process.env[k] = v;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function wd(method, path, body) {
  const res = await fetch(BASE + path, {
    method,
    headers: { 'Content-Type': 'application/json' },
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  let json;
  try {
    json = text ? JSON.parse(text) : {};
  } catch {
    json = { raw: text };
  }
  if (!res.ok) {
    const err = json?.value?.error || json?.value?.message || text;
    throw new Error(`WD ${method} ${path} -> ${res.status}: ${err}`);
  }
  return json.value;
}

async function waitForDriver(proc, timeoutMs = 20000) {
  const t0 = Date.now();
  while (Date.now() - t0 < timeoutMs) {
    if (proc.spawnError || proc.exitCode !== null || proc.signalCode) {
      throw new Error(
        `tauri-driver exited before binding ${BASE} ` +
          `(${proc.spawnError || `code ${proc.exitCode ?? proc.signalCode}`}). ` +
          `Is it installed (cargo install tauri-driver) and is the port free?`,
      );
    }
    try {
      const r = await fetch(BASE + '/status');
      if (r.ok || r.status === 500) return;
    } catch {
      /* not up yet */
    }
    await sleep(250);
  }
  throw new Error(`tauri-driver did not open ${BASE} within ${timeoutMs}ms`);
}

async function httpUp(url) {
  try {
    await fetch(url, { signal: AbortSignal.timeout(1000) });
    return true;
  } catch {
    return false;
  }
}

async function ensureVite() {
  if (process.env.NO_VITE) return null;
  if (await httpUp('http://127.0.0.1:1420')) {
    if (process.env.REUSE_VITE) {
      console.log('reusing the server already on :1420 (REUSE_VITE set)');
      return null;
    }
    throw new Error(
      'port 1420 is already in use — a dev-mode binary loads whatever lives ' +
        'there (devUrl=localhost:1420), which may be a stale or unrelated app, ' +
        'so the run could drive the wrong thing. Free it ' +
        '(pkill -f node_modules/.bin/vite), or set REUSE_VITE=1 to use it as-is, ' +
        'or NO_VITE=1 if you built a prod binary (npx tauri build).',
    );
  }
  console.log('starting Vite dev server (this repo) for dev-mode binary…');
  const log = join(mkdtempSync(join(tmpdir(), 're-nndd-')), 'vite.log');
  const out = openSync(log, 'w');
  const vite = spawn(resolve(REPO, 'node_modules/.bin/vite'), [], {
    cwd: REPO,
    stdio: ['ignore', out, out],
    env: process.env,
    detached: true,
  });
  const t0 = Date.now();
  while (Date.now() - t0 < 40000) {
    if (await httpUp('http://127.0.0.1:1420')) {
      console.log('Vite up on :1420');
      return vite;
    }
    await sleep(400);
  }
  killGroup(vite);
  throw new Error(`Vite did not come up on :1420 in 40s (see ${log})`);
}

async function startDriver() {
  if (await httpUp(BASE + '/status')) {
    throw new Error(
      `something is already listening on ${BASE} — refusing to attach. ` +
        `Free it (pkill -f tauri-driver) or set PORT to a free port.`,
    );
  }
  const proc = spawn(
    'tauri-driver',
    ['--port', String(PORT), '--native-port', String(NATIVE_PORT)],
    {
      stdio: ['ignore', 'inherit', 'inherit'],
      env: process.env,
    },
  );
  proc.spawnError = null;
  proc.on('error', (e) => {
    proc.spawnError = e.message;
  });
  return proc;
}

async function newSession() {
  let lastErr;
  for (let i = 0; i < 3; i++) {
    try {
      const value = await wd('POST', '/session', {
        capabilities: {
          firstMatch: [{}],
          alwaysMatch: { 'tauri:options': { application: APP_BIN } },
        },
      });
      return value.sessionId;
    } catch (e) {
      lastErr = e;
      await sleep(1000);
    }
  }
  throw lastErr;
}

const css = (sid, selector) =>
  wd('POST', `/session/${sid}/element`, { using: 'css selector', value: selector });
const cssAll = (sid, selector) =>
  wd('POST', `/session/${sid}/elements`, { using: 'css selector', value: selector });
const elClick = (sid, eid) => wd('POST', `/session/${sid}/element/${eid}/click`, {});
const execute = (sid, script, args = []) =>
  wd('POST', `/session/${sid}/execute/sync`, { script, args });

async function waitForCss(sid, selector, timeoutMs = 15000) {
  const t0 = Date.now();
  while (Date.now() - t0 < timeoutMs) {
    try {
      return await css(sid, selector);
    } catch {
      await sleep(200);
    }
  }
  throw new Error(`selector not found in ${timeoutMs}ms: ${selector}`);
}

async function elementText(sid, selector, timeoutMs = 15000) {
  const el = await waitForCss(sid, selector, timeoutMs);
  return wd('GET', `/session/${sid}/element/${el[ELEMENT_KEY]}/text`);
}

async function waitForText(sid, selector, predicate, timeoutMs = 15000) {
  const t0 = Date.now();
  let last = '';
  while (Date.now() - t0 < timeoutMs) {
    try {
      last = await elementText(sid, selector, 1000);
      if (predicate(last)) return last;
    } catch {
      /* not present / not settled yet */
    }
    await sleep(200);
  }
  throw new Error(
    `text predicate not met in ${timeoutMs}ms for ${selector} (last: ${JSON.stringify(last)})`,
  );
}

async function screenshot(sid, file) {
  const b64 = await wd('GET', `/session/${sid}/screenshot`);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, Buffer.from(b64, 'base64'));
  return file;
}

async function waitForPath(sid, route, timeoutMs = 12000) {
  const t0 = Date.now();
  let at = '';
  while (Date.now() - t0 < timeoutMs) {
    at = await execute(sid, 'return location.pathname;');
    if (at === route) return;
    await sleep(150);
  }
  throw new Error(`navigation to ${route} did not settle (still at ${at})`);
}

async function navTo(sid, route) {
  const links = await cssAll(sid, 'a.nav-item');
  for (const l of links) {
    const eid = l[ELEMENT_KEY];
    const href = await wd('GET', `/session/${sid}/element/${eid}/attribute/href`);
    if (href && new URL(href, 'http://x').pathname === route) {
      await elClick(sid, eid);
      await waitForPath(sid, route);
      return;
    }
  }
  await execute(sid, 'window.location.assign(arguments[0]);', [route]);
  await waitForPath(sid, route);
}

function killGroup(proc) {
  if (!proc) return;
  try {
    process.kill(-proc.pid, 'SIGTERM');
  } catch {
    proc.kill('SIGTERM');
  }
}

async function teardownRaw(sid, driver, vite) {
  try {
    if (sid) await wd('DELETE', `/session/${sid}`);
  } catch {
    /* session may already be gone */
  }
  if (driver) driver.kill('SIGTERM');
  if (vite) killGroup(vite);
}

export async function launch() {
  if (!existsSync(APP_BIN)) {
    throw new Error(
      `app binary not found: ${APP_BIN}\n` + `Build it first: npx tauri build --debug --no-bundle`,
    );
  }
  let vite = null;
  let driver = null;
  let sid = null;
  try {
    vite = await ensureVite();
    driver = await startDriver();
    await waitForDriver(driver);
    sid = await newSession();
    await waitForCss(sid, '.brand', 45000);
    await sleep(800);
  } catch (e) {
    await teardownRaw(sid, driver, vite);
    throw e;
  }
  return {
    sid,
    execute: (script, args) => execute(sid, script, args),
    css: (selector) => css(sid, selector),
    cssAll: (selector) => cssAll(sid, selector),
    text: (selector, timeoutMs) => elementText(sid, selector, timeoutMs),
    waitForCss: (selector, timeoutMs) => waitForCss(sid, selector, timeoutMs),
    waitForText: (selector, predicate, timeoutMs) =>
      waitForText(sid, selector, predicate, timeoutMs),
    navTo: (route) => navTo(sid, route),
    screenshot: (file) => screenshot(sid, file),
    teardown: () => teardownRaw(sid, driver, vite),
  };
}

async function main() {
  const [cmd = 'tour', a1, a2] = process.argv.slice(2);
  const app = await launch();
  try {
    if (cmd === 'tour') {
      const dir = a1 || OUT_DIR;
      let i = 0;
      for (const [route, name] of ROUTES) {
        await app.navTo(route);
        await sleep(600);
        const f = `${dir}/${String(i).padStart(2, '0')}-${name}.png`;
        await app.screenshot(f);
        const title = await app.execute('return document.title || location.pathname;');
        console.log(`shot ${route.padEnd(12)} -> ${f}  (${title})`);
        i++;
      }
    } else if (cmd === 'shot') {
      if (!a1 || !a2) throw new Error('usage: shot <route> <file>');
      await app.navTo(a1);
      await sleep(600);
      console.log('wrote', await app.screenshot(a2));
    } else if (cmd === 'eval') {
      if (!a1 || !a2) throw new Error('usage: eval <route> <js>');
      await app.navTo(a1);
      await sleep(600);
      const script = a2.trim().startsWith('return') ? a2 : `return (${a2});`;
      console.log(JSON.stringify(await app.execute(script), null, 2));
    } else {
      throw new Error(`unknown command: ${cmd}`);
    }
  } finally {
    await app.teardown();
  }
}

const invokedDirectly =
  process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (invokedDirectly) {
  main().catch((e) => {
    console.error('DRIVER ERROR:', e.message);
    process.exit(1);
  });
}
