import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { launch, ROUTES, REPO } from './driver.mjs';

const SEMVER = /^\d+\.\d+\.\d+$/;
const pkg = JSON.parse(readFileSync(resolve(REPO, 'package.json'), 'utf8'));

const LAUNCH_TIMEOUT = 180_000;
const STEP_TIMEOUT = 60_000;

let app;

before(
  async () => {
    app = await launch();
  },
  { timeout: LAUNCH_TIMEOUT },
);

after(async () => {
  if (app) await app.teardown();
});

test('boots and mounts the Svelte shell', { timeout: STEP_TIMEOUT }, async () => {
  const brand = (await app.text('.brand')).trim();
  assert.equal(brand, 'Re:NNDD');

  const links = await app.cssAll('a.nav-item');
  assert.ok(
    links.length >= ROUTES.length,
    `expected >= ${ROUTES.length} nav items, got ${links.length}`,
  );
});

test(
  'home reports the app version from the Rust backend over IPC',
  { timeout: STEP_TIMEOUT },
  async () => {
    await app.navTo('/');
    const shown = (await app.waitForText('.env dd', (t) => SEMVER.test(t.trim()))).trim();

    assert.equal(shown, pkg.version, `live app version ${shown} != package.json ${pkg.version}`);
  },
);

for (const [route, name] of ROUTES) {
  test(`route ${route} (${name}) navigates and renders`, { timeout: STEP_TIMEOUT }, async () => {
    await app.navTo(route);

    const at = await app.execute('return location.pathname;');
    assert.equal(at, route, `pathname did not settle on ${route}`);

    const childCount = await app.execute(
      'return document.querySelector("main.content")?.childElementCount ?? 0;',
    );
    assert.ok(childCount > 0, `main.content is empty on ${route}`);

    const activeHref = await app.execute(
      'return document.querySelector("a.nav-item.active")?.getAttribute("href") ?? null;',
    );
    assert.equal(activeHref, route, `active nav item is ${activeHref}, expected ${route}`);
  });
}
