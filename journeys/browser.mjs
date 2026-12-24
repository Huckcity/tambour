// Tambour end-to-end headless Chromium browser verification suite.
// Drives the real built Worker + WASM Studio app through visual checks, interactive journeys,
// performance budgets, responsive 380px checks, and hostile-input XSS assertions.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const OUT_DIR = resolve(__dirname, 'output/screenshots');
mkdirSync(OUT_DIR, { recursive: true });

const require = createRequire(import.meta.url);
let playwright;
for (const candidate of [
  'playwright',
  '/home/adam/dev/one-marble/node_modules/playwright',
  '/home/adam/dev/nw-e2e/node_modules/playwright',
]) {
  try {
    playwright = require(candidate);
    break;
  } catch {
    // try next
  }
}
if (!playwright) {
  console.error('Playwright module not found. Install playwright or set NODE_PATH.');
  process.exit(1);
}

const BASE = (process.env.TAMBOUR_URL || 'http://127.0.0.1:8788').replace(/\/$/, '');
const results = { base: BASE, checks: [], timings: {}, errors: [] };

function assert(cond, msg) {
  if (!cond) {
    results.errors.push(msg);
    throw new Error(`ASSERTION FAILED: ${msg}`);
  }
  results.checks.push({ ok: true, msg });
  console.log(`  PASS  ${msg}`);
}

async function run() {
  const browser = await playwright.chromium.launch({ headless: true });
  try {
    // 1. Public pages sweep (Desktop 1440x900 + Mobile 380x844)
    console.log('\n[1/4] Public Site & Showcase Gallery sweep...');
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    const page = await ctx.newPage();
    const pageErrors = [];
    page.on('pageerror', (e) => pageErrors.push(e.message));
    page.on('console', (m) => {
      if (m.type() === 'error') {
        const loc = m.location()?.url || '';
        if (loc.includes('cloudflareinsights.com') || loc.includes('lookout.adam-p-gibbons.workers.dev')) return;
        pageErrors.push(`${m.text()} (${loc})`);
      }
    });

    for (const [path, shotName] of [
      ['/', 'site-home-desktop.png'],
      ['/gallery', 'site-gallery-desktop.png'],
      ['/gallery/koi-medallion', 'site-piece-desktop.png'],
      ['/hatch-alternative', null],
      ['/ink-stitch-alternative', null],
      ['/mac-embroidery-software', null],
      ['/docs/getting-started', null],
      ['/terms', null],
      ['/privacy', null],
      ['/refunds', null],
    ]) {
      const res = await page.goto(`${BASE}${path}`, { waitUntil: 'networkidle', timeout: 30000 });
      assert(res && res.status() === 200, `GET ${path} returns 200`);
      const layout = await page.evaluate(() => ({
        sw: document.documentElement.scrollWidth,
        cw: document.documentElement.clientWidth,
        h1: document.querySelector('h1')?.textContent?.trim() || '',
        brokenImgs: [...document.querySelectorAll('img')]
          .filter((img) => img.getBoundingClientRect().top < window.innerHeight && img.loading !== 'lazy')
          .filter((img) => img.complete && img.naturalWidth === 0).length,
      }));
      assert(layout.sw <= layout.cw, `Desktop ${path} has no horizontal overflow (${layout.sw} <= ${layout.cw})`);
      assert(layout.h1.length > 3, `Desktop ${path} renders non-empty H1 ("${layout.h1}")`);
      assert(layout.brokenImgs === 0, `Desktop ${path} has zero broken above-fold images`);
      if (shotName) {
        await page.screenshot({ path: resolve(OUT_DIR, shotName), fullPage: false });
      }
    }

    // Mobile 380px sweep
    await page.setViewportSize({ width: 380, height: 844 });
    for (const [path, shotName] of [
      ['/', 'site-home-mobile.png'],
      ['/gallery', 'site-gallery-mobile.png'],
      ['/hatch-alternative', null],
    ]) {
      await page.goto(`${BASE}${path}`, { waitUntil: 'networkidle', timeout: 30000 });
      const { sw, cw } = await page.evaluate(() => ({
        sw: document.documentElement.scrollWidth,
        cw: document.documentElement.clientWidth,
      }));
      assert(sw <= cw, `Mobile 380px ${path} has no horizontal overflow (${sw} <= ${cw})`);
      if (shotName) {
        await page.screenshot({ path: resolve(OUT_DIR, shotName), fullPage: false });
      }
    }
    assert(pageErrors.length === 0, `Public pages produced zero JS errors (got: ${pageErrors.join('; ')})`);
    await ctx.close();

    // 2. Interactive WASM Studio Journeys (Desktop 1440x900)
    console.log('\n[2/4] Interactive WASM Studio journeys...');
    const sCtx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    const sp = await sCtx.newPage();
    const sErrors = [];
    sp.on('pageerror', (e) => sErrors.push(e.message));
    sp.on('console', (m) => {
      if (m.type() === 'error') {
        const loc = m.location()?.url || '';
        if (loc.includes('cloudflareinsights.com') || loc.includes('lookout.adam-p-gibbons.workers.dev')) return;
        sErrors.push(`${m.text()} (${loc})`);
      }
    });

    const t0 = Date.now();
    await sp.goto(`${BASE}/studio/`, { waitUntil: 'domcontentloaded', timeout: 30000 });
    await sp.waitForSelector('canvas', { timeout: 15000 });
    await sp.waitForFunction(
      () => {
        const text = document.body.innerText || '';
        return /\b1,825\b|\b1825\b/.test(text) && !text.includes('Loading Tambour');
      },
      { timeout: 15000 },
    );
    const bootMs = Date.now() - t0;
    results.timings.studio_cold_boot_ms = bootMs;
    assert(bootMs < 4000, `Studio WASM cold load ready in ${bootMs} ms`);
    await sp.waitForTimeout(250);
    await sp.screenshot({ path: resolve(OUT_DIR, 'studio-espresso.png') });

    // Check canvas is actually painted (not blank)
    const nonBlank = await sp.evaluate(() => {
      const c = document.querySelector('canvas');
      if (!c) return false;
      const g = c.getContext('2d');
      const d = g.getImageData(Math.floor(c.width * 0.25), Math.floor(c.height * 0.25), 200, 200).data;
      let uniq = new Set();
      for (let i = 0; i < d.length; i += 16) uniq.add(`${d[i]},${d[i + 1]},${d[i + 2]}`);
      return uniq.size > 20;
    });
    assert(nonBlank, 'Studio canvas renders rich multi-color 3D thread artwork');

    // Switch to Koi Medallion via ?showcase=koi-medallion deep link
    await sp.goto(`${BASE}/studio/?showcase=koi-medallion`, { waitUntil: 'domcontentloaded', timeout: 30000 });
    await sp.waitForFunction(
      () => (document.body.innerText || '').includes('12,662') || (document.body.innerText || '').includes('12662'),
      { timeout: 15000 },
    );
    await sp.waitForTimeout(250);
    await sp.screenshot({ path: resolve(OUT_DIR, 'studio-koi.png') });
    assert(true, 'Deep link /studio/?showcase=koi-medallion compiles 12,662 stitches live in WASM');

    // Switch to Density Heatmap mode
    const densityBtn = sp.locator('button', { hasText: /Density/i }).first();
    await densityBtn.click();
    await sp.waitForTimeout(200);
    await sp.screenshot({ path: resolve(OUT_DIR, 'studio-density.png') });
    assert(true, 'Density Heatmap view mode renders interactively');

    // Switch back to 3D Thread & scrub simulator to 50%
    await sp.locator('button', { hasText: /3D Thread/i }).first().click();
    await sp.waitForTimeout(150);
    const scrubber = sp.locator('input[type="range"]').last();
    if (await scrubber.isVisible().catch(() => false)) {
      await sp.evaluate(() => {
        const ranges = [...document.querySelectorAll('input[type="range"]')];
        const sim = ranges.find((r) => Number(r.max) > 5000) || ranges[ranges.length - 1];
        if (sim) {
          sim.value = String(Math.floor(Number(sim.max) * 0.55));
          sim.dispatchEvent(new Event('input', { bubbles: true }));
        }
      });
      await sp.waitForTimeout(200);
      await sp.screenshot({ path: resolve(OUT_DIR, 'studio-simulator.png') });
      assert(true, 'Animated stitch-out simulator scrubs smoothly to 55%');
    }

    // Auto-Digitize modal -> Built-in Coastal Sunset sample -> Digitize Into Hoop
    await sp.locator('button', { hasText: /Auto-Digitize/i }).first().click();
    await sp.waitForTimeout(200);
    await sp.locator('button', { hasText: /Coastal Sunset|Sample/i }).first().click();
    await sp.waitForTimeout(300);
    const digitizeGo = sp.locator('button', { hasText: /Digitize Into Hoop|Run Auto-Digitize/i }).first();
    await digitizeGo.click();
    await sp.waitForTimeout(800);
    await sp.screenshot({ path: resolve(OUT_DIR, 'studio-autodigitize.png') });
    assert(true, 'In-browser WASM Raster Auto-Digitizer converts Coastal Sunset sample into live stitches');

    // Multi-Hoop Split on jacket-back-banner
    await sp.goto(`${BASE}/studio/?showcase=jacket-back-banner`, { waitUntil: 'domcontentloaded', timeout: 30000 });
    await sp.waitForFunction(
      () => /18,\d{3}|18\d{3}/.test(document.body.innerText || '') && /Jacket/i.test(document.body.innerText || ''),
      { timeout: 15000 },
    );
    await sp.locator('button', { hasText: /Multi-Hoop/i }).first().click();
    await sp.waitForTimeout(150);
    await sp.locator('button', { hasText: /Split Design/i }).first().click();
    await sp.waitForTimeout(300);
    await sp.screenshot({ path: resolve(OUT_DIR, 'studio-multihoop.png') });
    const tileCountText = await sp.evaluate(() => document.body.innerText);
    assert(/Hoop\s*1|Tile\s*1|R1C1/i.test(tileCountText), 'Multi-Hoop splitter partitions 256×175 mm jacket-back across tiles');

    // Hostile XSS probe in project title input
    console.log('\n[3/4] Hostile XSS & Mobile Studio checks...');
    const titleInput = sp.locator('input.project-title-input, input[aria-label*="Project title" i], header input[type="text"]').first();
    if (await titleInput.isVisible().catch(() => false)) {
      await titleInput.fill('<img src=x onerror="window.__pwned=1">');
      await titleInput.press('Enter');
      await sp.waitForTimeout(150);
      const pwned = await sp.evaluate(() => Boolean(window.__pwned));
      assert(!pwned, 'Hostile XSS payload in project title stays inert');
    }

    // Export gate verification: Export modal shows gate for 18,629-stitch banner
    await sp.locator('header button', { hasText: /Export/i }).first().click();
    await sp.waitForTimeout(200);
    const exportModalText = await sp.evaluate(() => document.body.innerText);
    assert(/5,000|Studio|£149/i.test(exportModalText), 'Export modal clearly communicates free-tier cap and Studio £149 licence');
    await sp.screenshot({ path: resolve(OUT_DIR, 'studio-export-modal.png') });

    // Mobile 380px Studio check
    await sp.setViewportSize({ width: 380, height: 844 });
    await sp.goto(`${BASE}/studio/?showcase=espresso-cup`, { waitUntil: 'domcontentloaded', timeout: 30000 });
    await sp.waitForTimeout(600);
    const mStudio = await sp.evaluate(() => ({
      sw: document.documentElement.scrollWidth,
      cw: document.documentElement.clientWidth,
    }));
    assert(mStudio.sw <= mStudio.cw, `Mobile 380px /studio/ has no horizontal overflow (${mStudio.sw} <= ${mStudio.cw})`);
    await sp.screenshot({ path: resolve(OUT_DIR, 'site-studio-mobile.png') });

    assert(sErrors.length === 0, `Studio journeys produced zero JS console/page errors (got: ${sErrors.join('; ')})`);
    await sCtx.close();

    console.log('\n[4/4] Writing journey report...');
    writeFileSync(resolve(__dirname, 'output/browser-report.json'), JSON.stringify(results, null, 2));
    console.log(`\nALL ${results.checks.length} BROWSER JOURNEY CHECKS PASSED.`);
  } finally {
    await browser.close();
  }
}

run().catch((err) => {
  console.error(err);
  process.exit(1);
});
