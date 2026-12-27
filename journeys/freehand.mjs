// A hand-drawn running stitch keeps its shape: smooth where the hand was smooth, sharp where it turned.
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const out = resolve(dirname(fileURLToPath(import.meta.url)), 'output/freehand');
mkdirSync(out, { recursive: true });
const require = createRequire(import.meta.url);
let pw;
for (const c of ['playwright', '/home/adam/dev/one-marble/node_modules/playwright']) {
  try { pw = require(c); break; } catch { /* next */ }
}
const BASE = (process.env.TAMBOUR_URL || 'http://127.0.0.1:8788').replace(/\/$/, '');
const browser = await pw.chromium.launch({ headless: true });
const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(e.message));
await page.goto(`${BASE}/studio/`);
await page.waitForSelector('#btn-batch');
await page.waitForTimeout(800);
await page.locator('header button', { hasText: 'New' }).first().click();
await page.waitForTimeout(500);
await page.keyboard.press('Escape');
await page.keyboard.press('r');

const box = await page.locator('canvas').first().boundingBox();
const cx = box.x + box.width / 2 - 40, cy = box.y + box.height / 2;
const wave = Array.from({ length: 121 }, (_, i) => [cx - 170 + i * 2.8, cy - 60 + Math.sin(i / 9) * 55]);
const zig = [[cx - 150, cy + 110], [cx - 75, cy + 50], [cx, cy + 110], [cx + 75, cy + 50], [cx + 150, cy + 110]];
const zigzag = zig.flatMap((p, i) => (i ? Array.from({ length: 20 }, (_, k) => [zig[i - 1][0] + (p[0] - zig[i - 1][0]) * ((k + 1) / 20), zig[i - 1][1] + (p[1] - zig[i - 1][1]) * ((k + 1) / 20)]) : [p]));
for (const pts of [wave, zigzag]) {
  await page.mouse.move(...pts[0]);
  await page.mouse.down();
  for (const p of pts.slice(1)) await page.mouse.move(...p);
  await page.mouse.up();
  await page.waitForTimeout(400);
}
await page.screenshot({ path: resolve(out, 'strokes.png') });

await page.waitForTimeout(1500); // the studio keeps the design in the browser as you work
const doc = await page.evaluate(() => Object.values(localStorage).map((v) => { try { const d = JSON.parse(v); return d.objects ? d : d.doc ?? d.document; } catch { return null; } }).find((d) => d?.objects));
assert.ok(doc, 'the design was kept');
const runs = doc.objects.filter((o) => o.geometry.kind === 'run').slice(-2);
assert.equal(runs.length, 2, 'both strokes became running stitches');

const flat = (path) => {
  const pts = [];
  let a;
  for (const s of path.segments) {
    if (s.type === 'cubic_to') for (let k = 1; k <= 12; k += 1) {
      const t = k / 12, u = 1 - t;
      pts.push(['x', 'y'].map((c) => u ** 3 * a[c] + 3 * u * u * t * s.ctrl1[c] + 3 * u * t * t * s.ctrl2[c] + t ** 3 * s.to[c]));
    } else if (s.to) pts.push([s.to.x, s.to.y]);
    a = s.to;
  }
  return pts;
};
// Millimetres point up and pixels down. Fit the scale from the stroke's own ends, then measure how far the curve is from the hand.
const off = (drawn, run) => {
  const c = flat(run.geometry.path), mm = (c.at(-1)[0] - c[0][0]) / (drawn.at(-1)[0] - drawn[0][0]);
  const d = drawn.map(([x, y]) => [c[0][0] + (x - drawn[0][0]) * mm, c[0][1] - (y - drawn[0][1]) * mm]);
  const seg = (p, a, b) => { const L = (b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2 || 1, t = Math.max(0, Math.min(1, ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / L)); return Math.hypot(p[0] - a[0] - t * (b[0] - a[0]), p[1] - a[1] - t * (b[1] - a[1])); };
  return Math.max(...d.map((p) => Math.min(...c.slice(1).map((q, i) => seg(p, c[i], q)))));
};
const turn = (run) => { const p = flat(run.geometry.path); let m = 0; for (let i = 1; i < p.length - 1; i += 1) { const u = [p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]], v = [p[i + 1][0] - p[i][0], p[i + 1][1] - p[i][1]]; if (Math.hypot(...u) > 1e-3 && Math.hypot(...v) > 1e-3) m = Math.max(m, Math.abs(Math.atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1])) * 57.2958); } return m; };
const [w, z] = runs, dw = off(wave, w), dz = off(zigzag, z), tw = turn(w), tz = turn(z);
console.log(`  wave: ${w.geometry.path.segments.length} points, ${dw.toFixed(2)} mm off, sharpest turn ${tw.toFixed(0)} degrees`);
console.log(`  zigzag: ${z.geometry.path.segments.length} points, ${dz.toFixed(2)} mm off, sharpest turn ${tz.toFixed(0)} degrees`);
assert.ok(dw < 0.3 && dz < 0.3, 'the curve stays within 0.3 mm of the hand');
assert.ok(tw < 15, 'a smooth stroke has no corners');
assert.ok(tz > 60, 'a sharp turn stays sharp');
assert.deepEqual(errors, []);
console.log('  PASS  hand-drawn strokes keep their shape');
await browser.close();
