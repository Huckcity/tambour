// Names list, bulk conversion, and offline reopening, driven in a real browser against a local or live site.
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const here = dirname(fileURLToPath(import.meta.url));
const out = resolve(here, 'output/batch');
mkdirSync(out, { recursive: true });
const require = createRequire(import.meta.url);
let pw;
for (const c of ['playwright', '/home/adam/dev/one-marble/node_modules/playwright']) {
  try { pw = require(c); break; } catch { /* next */ }
}
const BASE = (process.env.TAMBOUR_URL || 'http://127.0.0.1:8788').replace(/\/$/, '');
const browser = await pw.chromium.launch({ headless: true });
const errors = [];
const pass = (m) => console.log(`  PASS  ${m}`);

async function studio(ctx, query = '') {
  const page = await ctx.newPage();
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(`${BASE}/studio${query}`);
  await page.waitForSelector('#btn-batch');
  return page;
}
async function saved(page, click, name) {
  const [dl] = await Promise.all([page.waitForEvent('download'), click()]);
  const file = resolve(out, name);
  await dl.saveAs(file);
  execFileSync('unzip', ['-tq', file]);
  return { file, names: execFileSync('unzip', ['-Z1', file]).toString().trim().split('\n') };
}

async function names() {
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
  const page = await studio(ctx);
  await page.click('#btn-batch');
  await page.selectOption('#batch-target', 'plain');
  await page.fill('#batch-names', "Siobhán\nEmma\nEmma\nZoë\n李");
  await page.click('#batch-check');
  await page.waitForSelector('#batch-download');
  await page.waitForTimeout(200);
  assert.equal(await page.locator('.batch-table tbody tr').count(), 3);
  await page.screenshot({ path: resolve(out, 'names.png') });
  const z = await saved(page, () => page.click('#batch-download'), 'names.zip');
  assert.deepEqual(z.names, ['siobhan.pes', 'emma.pes', 'emma-2.pes', 'list.csv']);
  assert.match(execFileSync('unzip', ['-p', z.file, 'list.csv']).toString(), /Siobhán,siobhan\.pes,\d+/);
  assert.equal(execFileSync('unzip', ['-p', z.file, 'siobhan.pes']).subarray(0, 4).toString(), '#PES');
  pass('free list makes three named files plus a list');

  await page.click('[data-batch-open="0"]');
  await page.waitForTimeout(500);
  await page.screenshot({ path: resolve(out, 'opened.png') });
  assert.equal(await page.inputValue('#project-title-input'), 'Siobhán');
  pass('a name opens in the hoop');

  await page.click('#btn-batch');
  await page.fill('#batch-names', '李\nBartholomew-Featherstonehaugh\nAva');
  await page.fill('#batch-width', '30');
  await page.keyboard.press('Tab');
  await page.click('#batch-check');
  await page.waitForSelector('.batch-table');
  const text = await page.locator('.batch-table').innerText();
  assert.match(text, /no 李/);
  assert.match(text, /Letters shrink to/);
  pass('names that cannot stitch well are held back with a reason');
  await ctx.close();
}

async function bigList() {
  const ctx = await browser.newContext({ acceptDownloads: true });
  // Lift only the free-list cap, so the long-list path runs without minting a real licence.
  await ctx.route('**/assets/index-*.js', async (route) => {
    const res = await route.fetch();
    const src = await res.text();
    const cap = src.match(/slice\(0,(\w+)\)[^]*?/) && src.match(/Free covers <strong>\$\{(\w+)\}/)?.[1];
    assert.ok(cap, 'free cap constant found in the bundle');
    await route.fulfill({ response: res, body: src.replace(new RegExp(`([,\\s])${cap}=3\\b`), `$1${cap}=99`) });
  });
  const page = await studio(ctx, '?showcase=espresso-cup');
  await page.click('#btn-batch');
  await page.selectOption('#batch-target', 'plain');
  await page.fill('#batch-names', Array.from({ length: 40 }, (_, i) => `Player ${i + 1}`).join('\n'));
  await page.selectOption('#batch-ext', 'dst');
  const t = Date.now();
  await page.click('#batch-check');
  await page.waitForSelector('#batch-download', { timeout: 50000 });
  const z = await saved(page, () => page.click('#batch-download'), 'forty.zip');
  assert.equal(z.names.length, 41);
  pass(`40 names made in ${((Date.now() - t) / 1000).toFixed(1)} s`);
  await ctx.close();
}

async function convert() {
  const ctx = await browser.newContext({ viewport: { width: 380, height: 844 }, acceptDownloads: true });
  const page = await studio(ctx);
  await page.click('#btn-batch');
  await page.click('[data-batch-tab="files"]');
  const cup = readFileSync(resolve(here, '../site/public/gallery/espresso-cup.dst'));
  await page.setInputFiles('#batch-files', [
    { name: 'Cup One.dst', mimeType: 'application/octet-stream', buffer: cup },
    { name: 'broken.pes', mimeType: 'application/octet-stream', buffer: Buffer.from('nope') },
  ]);
  await page.selectOption('#batch-ext', 'jef');
  const z = await saved(page, () => page.click('#batch-convert'), 'files.zip');
  assert.deepEqual(z.names, ['cup-one.jef', 'list.csv']);
  assert.match(await page.locator('#batch-status').innerText(), /Could not make broken\.pes/);
  const over = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  assert.ok(over <= 0, `phone layout overflows by ${over}px`);
  await page.click('[data-batch-tab="names"]');
  await page.screenshot({ path: resolve(out, 'phone.png') });
  pass('bulk conversion keeps good files and names the bad one; phone layout fits');
  await ctx.close();
}

async function offline() {
  const ctx = await browser.newContext();
  let page = await studio(ctx);
  await page.waitForSelector('html[data-offline="ready"]', { state: 'attached', timeout: 20000 });
  await page.close();
  await ctx.setOffline(true);
  page = await studio(ctx);
  assert.match(await page.locator('#metric-stitches').innerText(), /\d/);
  await page.screenshot({ path: resolve(out, 'offline.png') });
  pass('studio opens again with no internet');
  const stored = await page.evaluate(async () => (await (await caches.open('tambour-studio-v1')).keys()).map((r) => r.url));
  assert.ok(!stored.some((u) => u.includes('key=')), 'no licence link is stored');
  await ctx.close();
}

const runs = await Promise.allSettled([names(), bigList(), convert(), offline()]);
await browser.close();
const failed = runs.filter((r) => r.status === 'rejected');
failed.forEach((f) => console.error(f.reason));
if (errors.length) console.error('page errors:', errors);
writeFileSync(resolve(out, 'report.json'), JSON.stringify({ base: BASE, failed: failed.length, errors }));
process.exit(failed.length || errors.length ? 1 : 0);
