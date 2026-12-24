import type {
  CompiledPlan,
  DensityGrid,
  DensityHotspot,
  FabricType,
  ThreadColor,
  ViewMode,
  ViewportCamera,
} from '../types';
import { getFabricVisualSpec } from './fabricTexture';

const LUSTER_BINS = 8;
const SPEC_BINS = 4;

// Studio top-left lamp half-vector H = normalize(L + (0,0,1)), matching render_png.rs.
const HX = -0.2907;
const HY = -0.3354;
const LX = -0.5178;
const LY = -0.5974;

interface ThreadShadeTable {
  thread: ThreadColor;
  baseCss: string;
  underlayCss: string;
  edgeCss: string;
  bodyBins: string[];
  specBins: string[];
  weightScale: number;
  sheen: number;
  isDarkTextOnSwatch: boolean;
}

interface RenderChunk {
  start: number;
  end: number;
  threadIndex: number;
  isUnderlay: boolean;
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
  firstStitchIdx: number;
  lastStitchIdx: number;
}

interface JumpRecord {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  lenMm: number;
  stitchIdx: number;
}

interface TrimRecord {
  x: number;
  y: number;
  stitchIdx: number;
}

interface StopEntryRecord {
  stopNumber: number;
  x: number;
  y: number;
  threadIndex: number;
  stitchIdx: number;
}

interface PlanRenderCache {
  count: number;
  x0: Float32Array;
  y0: Float32Array;
  x1: Float32Array;
  y1: Float32Array;
  tx: Float32Array;
  ty: Float32Array;
  len: Float32Array;
  lusterBin: Uint8Array;
  specBin: Uint8Array;
  stitchIdx: Int32Array;
  chunks: RenderChunk[];
  jumps: JumpRecord[];
  trims: TrimRecord[];
  stopEntries: StopEntryRecord[];
  shades: ThreadShadeTable[];
  densityCanvas: HTMLCanvasElement | null;
}

const planCache = new WeakMap<CompiledPlan, PlanRenderCache>();

const FALLBACK_THREAD: ThreadColor = {
  id: 't_fallback',
  brand: 'madeira_rayon40',
  code: '1043',
  name: 'Midnight Navy',
  hex: '#1B2A4A',
  r: 27,
  g: 42,
  b: 74,
  weight: 40,
  sheen: 0.82,
};

function clampByte(v: number): number {
  return v < 0 ? 0 : v > 255 ? 255 : Math.round(v);
}

function rgbCss(r: number, g: number, b: number, a?: number): string {
  const rr = clampByte(r);
  const gg = clampByte(g);
  const bb = clampByte(b);
  return a === undefined ? `rgb(${rr},${gg},${bb})` : `rgba(${rr},${gg},${bb},${a.toFixed(3)})`;
}

function buildShadeTable(thread: ThreadColor): ThreadShadeTable {
  const { r, g, b } = thread;
  const sheen = Math.max(0, Math.min(1, Number.isFinite(thread.sheen) ? thread.sheen : 0.82));
  const weight = Math.max(20, Math.min(80, thread.weight || 40));
  const weightScale = Math.sqrt(40 / weight);
  const luma = 0.299 * r + 0.587 * g + 0.114 * b;

  // Recessed underlay & darker cylindrical thread edge shadow
  const underlayCss = rgbCss(r * 0.68, g * 0.68, b * 0.68);
  const edgeCss = rgbCss(r * 0.60, g * 0.60, b * 0.60);

  // Kajiya-Kay directional diffuse + satin sheen luster bins (dark parallel -> bright perpendicular)
  const bodyBins: string[] = [];
  for (let i = 0; i < LUSTER_BINS; i++) {
    const t = i / (LUSTER_BINS - 1);
    const gain = 0.72 + 0.36 * t;
    const satinLift = Math.pow(t, 2.2) * (16 + 34 * sheen);
    bodyBins.push(
      rgbCss(
        r * gain + satinLift * (0.45 + 0.55 * (r / 255)),
        g * gain + satinLift * (0.45 + 0.55 * (g / 255)),
        b * gain + satinLift * (0.45 + 0.55 * (b / 255)),
      ),
    );
  }

  // Glossy specular ridge bins tinted slightly with thread hue (silk/rayon character)
  const specTintR = r * 0.36 + 255 * 0.64;
  const specTintG = g * 0.36 + 255 * 0.64;
  const specTintB = b * 0.36 + 255 * 0.64;
  const specBins: string[] = [];
  for (let i = 0; i < SPEC_BINS; i++) {
    const frac = (i + 1) / SPEC_BINS;
    const alpha = Math.min(0.72, (0.14 + 0.48 * sheen) * Math.pow(frac, 1.45));
    specBins.push(rgbCss(specTintR, specTintG, specTintB, alpha));
  }

  return {
    thread,
    baseCss: rgbCss(r, g, b),
    underlayCss,
    edgeCss,
    bodyBins,
    specBins,
    weightScale,
    sheen,
    isDarkTextOnSwatch: luma > 152,
  };
}

function buildDensityCanvas(grid: DensityGrid): HTMLCanvasElement | null {
  if (grid.cols <= 0 || grid.rows <= 0 || grid.values.length < grid.cols * grid.rows) {
    return null;
  }
  const canvas = document.createElement('canvas');
  canvas.width = grid.cols;
  canvas.height = grid.rows;
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;

  const img = ctx.createImageData(grid.cols, grid.rows);
  const data = img.data;

  for (let r = 0; r < grid.rows; r++) {
    // World +Y is up, so grid row 0 sits at the bottom of the offscreen canvas.
    const py = grid.rows - 1 - r;
    const srcRow = r * grid.cols;
    const dstRow = py * grid.cols;
    for (let c = 0; c < grid.cols; c++) {
      const v = grid.values[srcRow + c];
      if (v <= 0.05) continue;
      let rr = 46;
      let gg = 111;
      let bb = 78;
      let aa = 92;

      if (v >= 9.0) {
        // Crimson needle-break danger (>=9/mm^2)
        const t = Math.min(1, (v - 9.0) / 6.0);
        rr = Math.round(196 + 28 * t);
        gg = Math.round(38 - 14 * t);
        bb = Math.round(32 - 10 * t);
        aa = Math.round(212 + 30 * t);
      } else if (v >= 6.0) {
        // Orange caution (6-8/mm^2)
        const t = (v - 6.0) / 3.0;
        rr = Math.round(230 + 14 * t);
        gg = Math.round(118 - 44 * t);
        bb = Math.round(34 - 8 * t);
        aa = Math.round(176 + 28 * t);
      } else if (v >= 4.0) {
        // Warm amber moderate-heavy (4-5/mm^2)
        const t = (v - 4.0) / 2.0;
        rr = Math.round(212 + 16 * t);
        gg = Math.round(162 - 22 * t);
        bb = Math.round(62 - 18 * t);
        aa = Math.round(138 + 30 * t);
      } else {
        // Sage green safe density (1-3/mm^2)
        const t = Math.min(1, (v - 1.0) / 2.5);
        rr = Math.round(46 + 44 * t);
        gg = Math.round(111 + 38 * t);
        bb = Math.round(78 + 8 * t);
        aa = Math.round(74 + 50 * t);
      }

      const idx = (dstRow + c) * 4;
      data[idx] = rr;
      data[idx + 1] = gg;
      data[idx + 2] = bb;
      data[idx + 3] = aa;
    }
  }

  ctx.putImageData(img, 0, 0);
  return canvas;
}

function getOrBuildCache(plan: CompiledPlan): PlanRenderCache {
  const existing = planCache.get(plan);
  if (existing) return existing;

  const palette = plan.palette.length > 0 ? plan.palette : [FALLBACK_THREAD];
  const shades = palette.map(buildShadeTable);
  const stitches = plan.stitches;

  // Pass 1: count normal stitch segments for exact typed-array allocation.
  let segCap = 0;
  {
    let hasPrev = false;
    for (let i = 0; i < stitches.length; i++) {
      const op = stitches[i].op.op;
      if (op === 'normal') {
        if (hasPrev) segCap++;
        hasPrev = true;
      } else {
        hasPrev = false;
      }
    }
  }

  const x0 = new Float32Array(segCap);
  const y0 = new Float32Array(segCap);
  const x1 = new Float32Array(segCap);
  const y1 = new Float32Array(segCap);
  const tx = new Float32Array(segCap);
  const ty = new Float32Array(segCap);
  const len = new Float32Array(segCap);
  const lusterBin = new Uint8Array(segCap);
  const specBin = new Uint8Array(segCap);
  const stitchIdx = new Int32Array(segCap);

  const chunks: RenderChunk[] = [];
  const jumps: JumpRecord[] = [];
  const trims: TrimRecord[] = [];
  const stopEntries: StopEntryRecord[] = [];

  let count = 0;
  let currentThread = 0;
  let stopCounter = 0;
  let awaitingStopEntry = true;
  let prevNormal: { x: number; y: number } | null = null;
  let lastPos: { x: number; y: number } | null = null;

  let activeChunk: RenderChunk | null = null;
  let activeObjIdx: number | null | undefined = undefined;

  const closeChunk = (): void => {
    if (activeChunk && activeChunk.end > activeChunk.start) {
      chunks.push(activeChunk);
    }
    activeChunk = null;
    activeObjIdx = undefined;
  };

  for (let i = 0; i < stitches.length; i++) {
    const st = stitches[i];
    const op = st.op;

    if (op.op === 'color_change') {
      closeChunk();
      currentThread = op.thread_index < shades.length ? op.thread_index : 0;
      awaitingStopEntry = true;
      prevNormal = null;
      lastPos = { x: st.x, y: st.y };
      continue;
    }

    if (op.op === 'trim') {
      closeChunk();
      trims.push({ x: st.x, y: st.y, stitchIdx: i });
      prevNormal = null;
      lastPos = { x: st.x, y: st.y };
      continue;
    }

    if (op.op === 'jump') {
      closeChunk();
      if (lastPos) {
        const jLen = Math.hypot(st.x - lastPos.x, st.y - lastPos.y);
        if (jLen > 0.25) {
          jumps.push({
            x0: lastPos.x,
            y0: lastPos.y,
            x1: st.x,
            y1: st.y,
            lenMm: jLen,
            stitchIdx: i,
          });
        }
      }
      prevNormal = null;
      lastPos = { x: st.x, y: st.y };
      continue;
    }

    if (op.op === 'stop' || op.op === 'end') {
      closeChunk();
      prevNormal = null;
      continue;
    }

    // Normal stitch penetration
    if (!Number.isFinite(st.x) || !Number.isFinite(st.y)) continue;

    if (awaitingStopEntry) {
      stopCounter++;
      stopEntries.push({
        stopNumber: stopCounter,
        x: st.x,
        y: st.y,
        threadIndex: currentThread,
        stitchIdx: i,
      });
      awaitingStopEntry = false;
    }

    if (prevNormal) {
      const dx = st.x - prevNormal.x;
      const dy = st.y - prevNormal.y;
      const segLen = Math.hypot(dx, dy);
      if (segLen > 1e-4) {
        const ux = dx / segLen;
        const uy = dy / segLen;

        // Kajiya-Kay directional filament anisotropy in screen orientation (screenY = -worldY).
        const tDotH = ux * HX + -uy * HY;
        const sinTH = Math.sqrt(Math.max(0, 1 - tDotH * tDotH));
        // Subtle normal orientation relative to lamp for extra sculptural contrast
        const nxScreen = uy;
        const nyScreen = ux;
        const nDotL = Math.abs(nxScreen * LX + nyScreen * LY);
        const lusterVal = Math.max(0, Math.min(1, sinTH * 0.78 + nDotL * 0.22));
        const lBin = Math.min(LUSTER_BINS - 1, Math.floor(lusterVal * LUSTER_BINS));

        // Specular ridge strength (strongest when thread runs perpendicular to top-left lamp)
        const specIntensity = Math.pow(sinTH, 3.2);
        const sBin =
          specIntensity < 0.28
            ? 0
            : Math.min(SPEC_BINS, 1 + Math.floor(((specIntensity - 0.28) / 0.72) * SPEC_BINS));

        const needNewChunk =
          !activeChunk ||
          activeChunk.threadIndex !== currentThread ||
          activeChunk.isUnderlay !== st.is_underlay ||
          activeObjIdx !== st.object_index;

        if (needNewChunk) {
          closeChunk();
          activeChunk = {
            start: count,
            end: count,
            threadIndex: currentThread,
            isUnderlay: st.is_underlay,
            minX: Math.min(prevNormal.x, st.x),
            minY: Math.min(prevNormal.y, st.y),
            maxX: Math.max(prevNormal.x, st.x),
            maxY: Math.max(prevNormal.y, st.y),
            firstStitchIdx: i,
            lastStitchIdx: i,
          };
          activeObjIdx = st.object_index;
        }

        x0[count] = prevNormal.x;
        y0[count] = prevNormal.y;
        x1[count] = st.x;
        y1[count] = st.y;
        tx[count] = ux;
        ty[count] = uy;
        len[count] = segLen;
        lusterBin[count] = lBin;
        specBin[count] = sBin;
        stitchIdx[count] = i;

        if (activeChunk) {
          activeChunk.end = count + 1;
          activeChunk.lastStitchIdx = i;
          if (prevNormal.x < activeChunk.minX) activeChunk.minX = prevNormal.x;
          if (st.x < activeChunk.minX) activeChunk.minX = st.x;
          if (prevNormal.x > activeChunk.maxX) activeChunk.maxX = prevNormal.x;
          if (st.x > activeChunk.maxX) activeChunk.maxX = st.x;
          if (prevNormal.y < activeChunk.minY) activeChunk.minY = prevNormal.y;
          if (st.y < activeChunk.minY) activeChunk.minY = st.y;
          if (prevNormal.y > activeChunk.maxY) activeChunk.maxY = prevNormal.y;
          if (st.y > activeChunk.maxY) activeChunk.maxY = st.y;
        }

        count++;
      }
    }

    prevNormal = { x: st.x, y: st.y };
    lastPos = prevNormal;
  }

  closeChunk();

  const cache: PlanRenderCache = {
    count,
    x0,
    y0,
    x1,
    y1,
    tx,
    ty,
    len,
    lusterBin,
    specBin,
    stitchIdx,
    chunks,
    jumps,
    trims,
    stopEntries,
    shades,
    densityCanvas: buildDensityCanvas(plan.density_grid),
  };

  planCache.set(plan, cache);
  return cache;
}

/**
 * Draw all compiled stitches according to the active ViewMode (`realistic`, `wireframe`,
 * `density`, `jumps`) with smooth 60fps viewport culling and optional simulator stitch limit.
 */
export function drawStitchesForMode(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  camera: ViewportCamera,
  plan: CompiledPlan,
  mode: ViewMode,
  simStitchLimit: number | null,
): void {
  const cache = getOrBuildCache(plan);
  const s = camera.pxPerMm;
  const originX = cssW * 0.5 - camera.centerX * s;
  const originY = cssH * 0.5 + camera.centerY * s;

  const padMm = 6 / Math.max(0.2, s) + 2;
  const viewMinX = camera.centerX - (cssW * 0.5) / s - padMm;
  const viewMaxX = camera.centerX + (cssW * 0.5) / s + padMm;
  const viewMinY = camera.centerY - (cssH * 0.5) / s - padMm;
  const viewMaxY = camera.centerY + (cssH * 0.5) / s + padMm;

  const limit = simStitchLimit === null ? Number.MAX_SAFE_INTEGER : Math.max(0, simStitchLimit);

  if (mode === 'realistic') {
    drawRealisticPass(ctx, cache, originX, originY, s, viewMinX, viewMaxX, viewMinY, viewMaxY, limit, 1.0);
  } else if (mode === 'wireframe') {
    drawWireframePass(
      ctx,
      cache,
      plan.fabric,
      originX,
      originY,
      s,
      viewMinX,
      viewMaxX,
      viewMinY,
      viewMaxY,
      limit,
    );
  } else if (mode === 'density') {
    // Translucent realistic threads beneath the spatial needle-break heatmap
    drawRealisticPass(ctx, cache, originX, originY, s, viewMinX, viewMaxX, viewMinY, viewMaxY, limit, 0.34);
    drawDensityHeatmapOverlay(ctx, cache, plan, cssW, cssH, originX, originY, s);
  } else if (mode === 'jumps') {
    drawRealisticPass(ctx, cache, originX, originY, s, viewMinX, viewMaxX, viewMinY, viewMaxY, limit, 0.28);
    drawJumpsAndSequenceOverlay(ctx, cache, originX, originY, s, limit);
  }
}

function drawRealisticPass(
  ctx: CanvasRenderingContext2D,
  cache: PlanRenderCache,
  originX: number,
  originY: number,
  s: number,
  viewMinX: number,
  viewMaxX: number,
  viewMinY: number,
  viewMaxY: number,
  limit: number,
  opacity: number,
): void {
  if (cache.count === 0) return;

  ctx.save();
  if (opacity < 0.99) {
    ctx.globalAlpha = opacity;
  }
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  const { x0, y0, x1, y1, tx, ty, len, lusterBin, specBin, stitchIdx } = cache;

  // Shadow offset in screen pixels (top-left lamp casts soft shadow down-right)
  const shDx = 0.14 * s + 0.3;
  const shDy = 0.21 * s + 0.4;
  // Specular highlight offset toward top-left studio lamp
  const hiDx = -0.055 * s;
  const hiDy = -0.068 * s;

  const drawTwist = opacity > 0.8 && s >= 4.2;
  const drawPinholes = opacity > 0.8 && s >= 2.8;
  const twistAlpha = Math.min(1, (s - 4.2) / 4.0);

  // Draw chunk-by-chunk in exact machine execution order so upper layers cast real
  // contact shadows onto lower layers and underlay stays recessed beneath top stitches.
  for (let ci = 0; ci < cache.chunks.length; ci++) {
    const ch = cache.chunks[ci];
    if (ch.firstStitchIdx > limit) break;
    if (
      ch.maxX < viewMinX ||
      ch.minX > viewMaxX ||
      ch.maxY < viewMinY ||
      ch.minY > viewMaxY
    ) {
      continue;
    }

    const shade = cache.shades[ch.threadIndex] ?? cache.shades[0];
    const endIdx = ch.lastStitchIdx <= limit ? ch.end : findLimitIndex(stitchIdx, ch.start, ch.end, limit);
    if (endIdx <= ch.start) continue;

    // Physical 40wt rayon thread width ~0.46 mm (matching render_png.rs 0.47 mm physical gauge)
    const baseWidthMm = 0.46 * shade.weightScale * (ch.isUnderlay ? 0.76 : 1.0);
    const threadPx = Math.max(0.95, Math.min(30, baseWidthMm * s));

    if (ch.isUnderlay) {
      // Recessed underlay: subtle shadow + darker, narrower thread pass
      ctx.beginPath();
      for (let i = ch.start; i < endIdx; i++) {
        const ax = x0[i];
        const ay = y0[i];
        const bx = x1[i];
        const by = y1[i];
        if (
          (ax < viewMinX && bx < viewMinX) ||
          (ax > viewMaxX && bx > viewMaxX) ||
          (ay < viewMinY && by < viewMinY) ||
          (ay > viewMaxY && by > viewMaxY)
        ) {
          continue;
        }
        ctx.moveTo(originX + ax * s, originY - ay * s);
        ctx.lineTo(originX + bx * s, originY - by * s);
      }
      ctx.strokeStyle = shade.underlayCss;
      ctx.lineWidth = threadPx;
      ctx.stroke();
      continue;
    }

    // --- TOP STITCHES ---

    // Pass A0: Subtle fabric needle-entry micro-dimples beneath stitch penetration ends
    if (drawPinholes) {
      const holeR = Math.max(0.85, Math.min(3.2, 0.125 * s));
      ctx.fillStyle = 'rgba(18, 14, 10, 0.24)';
      ctx.beginPath();
      for (let i = ch.start; i < endIdx; i++) {
        const bx = x1[i];
        const by = y1[i];
        if (bx < viewMinX || bx > viewMaxX || by < viewMinY || by > viewMaxY) continue;
        const sx = originX + bx * s;
        const sy = originY - by * s;
        ctx.moveTo(sx + holeR, sy);
        ctx.arc(sx, sy, holeR, 0, Math.PI * 2);
      }
      ctx.fill();
    }

    // Pass A: Soft contact drop shadow onto woven fabric & lower stitch passes
    if (opacity > 0.5) {
      ctx.beginPath();
      for (let i = ch.start; i < endIdx; i++) {
        const ax = x0[i];
        const ay = y0[i];
        const bx = x1[i];
        const by = y1[i];
        if (
          (ax < viewMinX && bx < viewMinX) ||
          (ax > viewMaxX && bx > viewMaxX) ||
          (ay < viewMinY && by < viewMinY) ||
          (ay > viewMaxY && by > viewMaxY)
        ) {
          continue;
        }
        ctx.moveTo(originX + ax * s + shDx, originY - ay * s + shDy);
        ctx.lineTo(originX + bx * s + shDx, originY - by * s + shDy);
      }
      ctx.strokeStyle = 'rgba(10, 8, 6, 0.25)';
      ctx.lineWidth = threadPx * 1.12;
      ctx.stroke();
    }

    // Pass B: Cylindrical darker edge core (gives sculpted depth where threads sit side-by-side)
    ctx.beginPath();
    for (let i = ch.start; i < endIdx; i++) {
      const ax = x0[i];
      const ay = y0[i];
      const bx = x1[i];
      const by = y1[i];
      if (
        (ax < viewMinX && bx < viewMinX) ||
        (ax > viewMaxX && bx > viewMaxX) ||
        (ay < viewMinY && by < viewMinY) ||
        (ay > viewMaxY && by > viewMaxY)
      ) {
        continue;
      }
      ctx.moveTo(originX + ax * s, originY - ay * s);
      ctx.lineTo(originX + bx * s, originY - by * s);
    }
    ctx.strokeStyle = shade.edgeCss;
    ctx.lineWidth = threadPx;
    ctx.stroke();

    // Pass C: Kajiya-Kay directional anisotropic lit thread crown (batched across 8 luster bins)
    const crownPx = Math.max(0.75, threadPx * 0.78);
    for (let b = 0; b < LUSTER_BINS; b++) {
      let hasAny = false;
      for (let i = ch.start; i < endIdx; i++) {
        if (lusterBin[i] !== b) continue;
        const ax = x0[i];
        const ay = y0[i];
        const bx = x1[i];
        const by = y1[i];
        if (
          (ax < viewMinX && bx < viewMinX) ||
          (ax > viewMaxX && bx > viewMaxX) ||
          (ay < viewMinY && by < viewMinY) ||
          (ay > viewMaxY && by > viewMaxY)
        ) {
          continue;
        }
        if (!hasAny) {
          ctx.beginPath();
          hasAny = true;
        }
        ctx.moveTo(originX + ax * s + hiDx * 0.5, originY - ay * s + hiDy * 0.5);
        ctx.lineTo(originX + bx * s + hiDx * 0.5, originY - by * s + hiDy * 0.5);
      }
      if (hasAny) {
        ctx.strokeStyle = shade.bodyBins[b];
        ctx.lineWidth = crownPx;
        ctx.stroke();
      }
    }

    // Pass D: Glossy anisotropic specular highlight band along thread crown
    if (shade.sheen > 0.18 && threadPx >= 1.35) {
      const specPx = Math.max(0.55, threadPx * 0.30);
      for (let sb = 1; sb <= SPEC_BINS; sb++) {
        let hasAny = false;
        for (let i = ch.start; i < endIdx; i++) {
          if (specBin[i] !== sb) continue;
          const ax = x0[i];
          const ay = y0[i];
          const bx = x1[i];
          const by = y1[i];
          if (
            (ax < viewMinX && bx < viewMinX) ||
            (ax > viewMaxX && bx > viewMaxX) ||
            (ay < viewMinY && by < viewMinY) ||
            (ay > viewMaxY && by > viewMaxY)
          ) {
            continue;
          }
          // Inset highlight slightly from needle-entry dip ends so ends taper naturally into fabric
          const segLen = len[i];
          const inset = segLen > 0.8 ? Math.min(0.28, segLen * 0.16) : 0;
          const ux = tx[i] * inset;
          const uy = ty[i] * inset;
          if (!hasAny) {
            ctx.beginPath();
            hasAny = true;
          }
          ctx.moveTo(originX + (ax + ux) * s + hiDx, originY - (ay + uy) * s + hiDy);
          ctx.lineTo(originX + (bx - ux) * s + hiDx, originY - (by - uy) * s + hiDy);
        }
        if (hasAny) {
          ctx.strokeStyle = shade.specBins[sb - 1];
          ctx.lineWidth = specPx;
          ctx.stroke();
        }
      }
    }

    // Pass E: 3-ply spiral twist bright flecks along longer stitches when zoomed in
    if (drawTwist) {
      const plyPitchMm = 0.78;
      const halfTickPx = threadPx * 0.28;
      let hasFlecks = false;
      ctx.beginPath();
      for (let i = ch.start; i < endIdx; i++) {
        const segLen = len[i];
        if (segLen < 1.0) continue;
        const ax = x0[i];
        const ay = y0[i];
        const bx = x1[i];
        const by = y1[i];
        if (
          (ax < viewMinX && bx < viewMinX) ||
          (ax > viewMaxX && bx > viewMaxX) ||
          (ay < viewMinY && by < viewMinY) ||
          (ay > viewMaxY && by > viewMaxY)
        ) {
          continue;
        }
        const ux = tx[i];
        const uy = ty[i];
        // Diagonal 3-ply angle (~38 deg relative to thread tangent in screen coords)
        const stx = ux;
        const sty = -uy;
        const snx = -sty;
        const sny = stx;
        const diagX = (stx * 0.55 + snx * 0.83) * halfTickPx;
        const diagY = (sty * 0.55 + sny * 0.83) * halfTickPx;

        for (let d = plyPitchMm * 0.6; d < segLen - 0.35; d += plyPitchMm) {
          const px = originX + (ax + ux * d) * s + hiDx * 0.6;
          const py = originY - (ay + uy * d) * s + hiDy * 0.6;
          ctx.moveTo(px - diagX, py - diagY);
          ctx.lineTo(px + diagX, py + diagY);
          hasFlecks = true;
        }
      }
      if (hasFlecks) {
        ctx.strokeStyle = `rgba(255, 252, 244, ${(0.22 * shade.sheen * twistAlpha).toFixed(3)})`;
        ctx.lineWidth = Math.max(0.65, threadPx * 0.14);
        ctx.stroke();
      }
    }
  }

  ctx.restore();
}

function drawWireframePass(
  ctx: CanvasRenderingContext2D,
  cache: PlanRenderCache,
  fabric: FabricType,
  originX: number,
  originY: number,
  s: number,
  viewMinX: number,
  viewMaxX: number,
  viewMinY: number,
  viewMaxY: number,
  limit: number,
): void {
  const { x0, y0, x1, y1, stitchIdx } = cache;
  const spec = getFabricVisualSpec(fabric);

  ctx.save();
  ctx.lineCap = 'round';

  // 1. Crisp architectural stitch vectors colored by thread stop
  for (let ci = 0; ci < cache.chunks.length; ci++) {
    const ch = cache.chunks[ci];
    if (ch.firstStitchIdx > limit) break;
    if (
      ch.maxX < viewMinX ||
      ch.minX > viewMaxX ||
      ch.maxY < viewMinY ||
      ch.minY > viewMaxY
    ) {
      continue;
    }
    const shade = cache.shades[ch.threadIndex] ?? cache.shades[0];
    const endIdx = ch.lastStitchIdx <= limit ? ch.end : findLimitIndex(stitchIdx, ch.start, ch.end, limit);
    if (endIdx <= ch.start) continue;

    ctx.beginPath();
    for (let i = ch.start; i < endIdx; i++) {
      const ax = x0[i];
      const ay = y0[i];
      const bx = x1[i];
      const by = y1[i];
      if (
        (ax < viewMinX && bx < viewMinX) ||
        (ax > viewMaxX && bx > viewMaxX) ||
        (ay < viewMinY && by < viewMinY) ||
        (ay > viewMaxY && by > viewMaxY)
      ) {
        continue;
      }
      ctx.moveTo(originX + ax * s, originY - ay * s);
      ctx.lineTo(originX + bx * s, originY - by * s);
    }

    ctx.strokeStyle = shade.baseCss;
    ctx.lineWidth = ch.isUnderlay ? 0.8 : 1.25;
    ctx.globalAlpha = ch.isUnderlay ? 0.48 : 0.94;
    if (ch.isUnderlay) {
      ctx.setLineDash([3, 3]);
    }
    ctx.stroke();
    if (ch.isUnderlay) {
      ctx.setLineDash([]);
    }

    // Needle-drop penetration dots
    if (!ch.isUnderlay && s >= 1.4) {
      const dotR = Math.max(1.2, Math.min(2.6, 0.24 * s));
      ctx.fillStyle = shade.baseCss;
      ctx.globalAlpha = 0.9;
      ctx.beginPath();
      for (let i = ch.start; i < endIdx; i++) {
        const bx = x1[i];
        const by = y1[i];
        if (bx < viewMinX || bx > viewMaxX || by < viewMinY || by > viewMaxY) continue;
        const sx = originX + bx * s;
        const sy = originY - by * s;
        ctx.moveTo(sx + dotR, sy);
        ctx.arc(sx, sy, dotR, 0, Math.PI * 2);
      }
      ctx.fill();
    }
  }

  ctx.globalAlpha = 1;

  // 2. Dashed cyan jump vectors
  const jumpColor = spec.isDark ? '#38BDF8' : '#0284C7';
  ctx.strokeStyle = jumpColor;
  ctx.lineWidth = 1.2;
  ctx.setLineDash([5, 4]);
  ctx.beginPath();
  for (let i = 0; i < cache.jumps.length; i++) {
    const j = cache.jumps[i];
    if (j.stitchIdx > limit) break;
    ctx.moveTo(originX + j.x0 * s, originY - j.y0 * s);
    ctx.lineTo(originX + j.x1 * s, originY - j.y1 * s);
  }
  ctx.stroke();
  ctx.setLineDash([]);

  // 3. Scissor trim markers
  for (let i = 0; i < cache.trims.length; i++) {
    const tr = cache.trims[i];
    if (tr.stitchIdx > limit) break;
    const sx = originX + tr.x * s;
    const sy = originY - tr.y * s;
    drawTrimScissorMarker(ctx, sx, sy, 5.5, '#D49B42');
  }

  ctx.restore();
}

function drawDensityHeatmapOverlay(
  ctx: CanvasRenderingContext2D,
  cache: PlanRenderCache,
  plan: CompiledPlan,
  cssW: number,
  cssH: number,
  originX: number,
  originY: number,
  s: number,
): void {
  const grid = plan.density_grid;
  ctx.save();

  if (cache.densityCanvas && grid.cols > 0 && grid.rows > 0) {
    const x = originX + grid.origin_x * s;
    const y = originY - (grid.origin_y + grid.rows * grid.cell_mm) * s;
    const w = grid.cols * grid.cell_mm * s;
    const h = grid.rows * grid.cell_mm * s;

    ctx.imageSmoothingEnabled = s < 5;
    ctx.drawImage(cache.densityCanvas, x, y, w, h);
  }

  // Pulsing callout rings + exact penetration/mm^2 labels on worst hotspots (collision-free)
  const placedBoxes: Array<{ x0: number; y0: number; x1: number; y1: number }> = [];
  const placedRings: Array<{ x: number; y: number }> = [];
  const pulse = 0.5 + 0.5 * Math.sin(performance.now() * 0.005);
  const maxCallouts = 12;

  const overlapsAny = (x0: number, y0: number, x1: number, y1: number): boolean => {
    for (let j = 0; j < placedBoxes.length; j++) {
      const b = placedBoxes[j];
      if (x0 < b.x1 && x1 > b.x0 && y0 < b.y1 && y1 > b.y0) return true;
    }
    return false;
  };

  ctx.font = '600 10px "IBM Plex Mono", ui-monospace, monospace';
  for (let i = 0; i < plan.hotspots.length && placedRings.length < maxCallouts; i++) {
    const hs: DensityHotspot = plan.hotspots[i];
    const sx = originX + hs.x * s;
    const sy = originY - hs.y * s;

    let tooClose = false;
    for (let j = 0; j < placedRings.length; j++) {
      if (Math.hypot(placedRings[j].x - sx, placedRings[j].y - sy) < 38) {
        tooClose = true;
        break;
      }
    }
    if (tooClose) continue;

    const isDanger = hs.severity === 'danger' || hs.penetrations_per_mm2 >= 9;
    const ringCol = isDanger ? '#E53935' : '#F58220';
    const baseR = Math.max(7, Math.min(18, 1.8 * s));
    const label = `${Math.round(hs.penetrations_per_mm2)}/mm²`;
    const pillW = ctx.measureText(label).width + 10;
    const pillH = 17;

    // Pick first collision-free label anchor (right, left, above, below)
    const candidates: Array<[number, number]> = [
      [sx + baseR + 5, sy - pillH * 0.5],
      [sx - baseR - pillW - 5, sy - pillH * 0.5],
      [sx - pillW * 0.5, sy - baseR - pillH - 4],
      [sx - pillW * 0.5, sy + baseR + 4],
    ];
    let chosen: [number, number] | null = null;
    for (const [cx, cy] of candidates) {
      if (!overlapsAny(cx - 3, cy - 3, cx + pillW + 3, cy + pillH + 3)) {
        chosen = [cx, cy];
        break;
      }
    }
    if (!chosen) continue;

    placedRings.push({ x: sx, y: sy });
    placedBoxes.push({
      x0: sx - baseR - 2,
      y0: sy - baseR - 2,
      x1: sx + baseR + 2,
      y1: sy + baseR + 2,
    });
    placedBoxes.push({
      x0: chosen[0] - 2,
      y0: chosen[1] - 2,
      x1: chosen[0] + pillW + 2,
      y1: chosen[1] + pillH + 2,
    });

    // Outer pulsing warning halo
    ctx.beginPath();
    ctx.arc(sx, sy, baseR + 3 + pulse * 4, 0, Math.PI * 2);
    ctx.strokeStyle = isDanger
      ? `rgba(229, 57, 53, ${(0.55 - pulse * 0.30).toFixed(2)})`
      : `rgba(245, 130, 32, ${(0.45 - pulse * 0.25).toFixed(2)})`;
    ctx.lineWidth = 2;
    ctx.stroke();

    // Inner crisp target ring
    ctx.beginPath();
    ctx.arc(sx, sy, baseR, 0, Math.PI * 2);
    ctx.strokeStyle = ringCol;
    ctx.lineWidth = 1.8;
    ctx.stroke();

    // Exact penetration density pill label
    const [px, py] = chosen;
    ctx.fillStyle = 'rgba(22, 24, 29, 0.92)';
    ctx.beginPath();
    ctx.roundRect(px, py, pillW, pillH, 4);
    ctx.fill();
    ctx.strokeStyle = ringCol;
    ctx.lineWidth = 1.1;
    ctx.stroke();

    ctx.fillStyle = '#F5F0E6';
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.fillText(label, px + 5, py + pillH * 0.5 + 0.5);
  }

  // Compact Atelier Density Legend pill in bottom-right corner
  drawDensityLegend(ctx, cssW, cssH, plan.metrics.max_density_per_mm2);

  ctx.restore();
}

function drawDensityLegend(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  maxDensity: number,
): void {
  const items = [
    { label: '1–3 Safe', color: '#2E6F4E' },
    { label: '4–5 Heavy', color: '#D49B42' },
    { label: '6–8 Caution', color: '#EA7222' },
    { label: '≥9 Break Risk', color: '#C42620' },
  ];

  const w = 312;
  const h = 44;
  const x = Math.max(32, cssW - w - 14);
  const y = Math.max(30, cssH - h - 14);

  ctx.fillStyle = 'rgba(27, 30, 35, 0.92)';
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, 6);
  ctx.fill();
  ctx.strokeStyle = '#3A404D';
  ctx.lineWidth = 1;
  ctx.stroke();

  ctx.font = '600 10px "IBM Plex Mono", ui-monospace, monospace';
  ctx.fillStyle = '#F5F0E6';
  ctx.textAlign = 'left';
  ctx.textBaseline = 'top';
  ctx.fillText(`DENSITY HEATMAP · PEAK ${maxDensity.toFixed(1)}/mm²`, x + 10, y + 6);

  ctx.font = '500 9.5px "Plus Jakarta Sans", system-ui, sans-serif';
  let curX = x + 10;
  const rowY = y + 25;
  for (const item of items) {
    ctx.fillStyle = item.color;
    ctx.fillRect(curX, rowY, 9, 9);
    ctx.fillStyle = '#D8D3C8';
    ctx.fillText(item.label, curX + 13, rowY - 1);
    curX += ctx.measureText(item.label).width + 22;
  }
}

function drawJumpsAndSequenceOverlay(
  ctx: CanvasRenderingContext2D,
  cache: PlanRenderCache,
  originX: number,
  originY: number,
  s: number,
  limit: number,
): void {
  ctx.save();

  // Reserve boxes around numbered stop entry pins so jump mm labels never cover stop badges
  const occupied: Array<{ x0: number; y0: number; x1: number; y1: number }> = [];
  for (let i = 0; i < cache.stopEntries.length; i++) {
    const entry = cache.stopEntries[i];
    if (entry.stitchIdx > limit) break;
    const sx = originX + entry.x * s;
    const sy = originY - entry.y * s;
    occupied.push({ x0: sx - 13, y0: sy - 13, x1: sx + 13, y1: sy + 13 });
  }

  const hitsOccupied = (x0: number, y0: number, x1: number, y1: number): boolean => {
    for (let j = 0; j < occupied.length; j++) {
      const b = occupied[j];
      if (x0 < b.x1 && x1 > b.x0 && y0 < b.y1 && y1 > b.y0) return true;
    }
    return false;
  };

  // 1. Bold crimson jump vectors with directional arrowheads & collision-free mm distance labels
  ctx.strokeStyle = '#D93B30';
  ctx.fillStyle = '#D93B30';
  ctx.lineWidth = 1.9;

  for (let i = 0; i < cache.jumps.length; i++) {
    const j = cache.jumps[i];
    if (j.stitchIdx > limit) break;
    const sx0 = originX + j.x0 * s;
    const sy0 = originY - j.y0 * s;
    const sx1 = originX + j.x1 * s;
    const sy1 = originY - j.y1 * s;
    const distPx = Math.hypot(sx1 - sx0, sy1 - sy0);
    if (distPx < 3) continue;

    ctx.save();
    ctx.setLineDash([6, 4]);
    ctx.beginPath();
    ctx.moveTo(sx0, sy0);
    ctx.lineTo(sx1, sy1);
    ctx.stroke();
    ctx.restore();

    // Directional arrowhead at midpoint or destination
    const angle = Math.atan2(sy1 - sy0, sx1 - sx0);
    const arrowX = distPx > 26 ? sx0 + (sx1 - sx0) * 0.56 : sx1;
    const arrowY = distPx > 26 ? sy0 + (sy1 - sy0) * 0.56 : sy1;
    const headLen = Math.min(8, Math.max(5, distPx * 0.25));

    ctx.beginPath();
    ctx.moveTo(arrowX, arrowY);
    ctx.lineTo(
      arrowX - headLen * Math.cos(angle - 0.42),
      arrowY - headLen * Math.sin(angle - 0.42),
    );
    ctx.lineTo(
      arrowX - headLen * Math.cos(angle + 0.42),
      arrowY - headLen * Math.sin(angle + 0.42),
    );
    ctx.closePath();
    ctx.fill();

    // Show jump length badge on notable jumps (> 10 mm) when collision-free
    if (j.lenMm >= 10 && distPx >= 44) {
      const mx = (sx0 + sx1) * 0.5;
      const my = (sy0 + sy1) * 0.5 - 10;
      const lbl = `${j.lenMm.toFixed(0)}mm`;
      ctx.font = '600 9.5px "IBM Plex Mono", ui-monospace, monospace';
      const tw = ctx.measureText(lbl).width;
      const bx0 = mx - tw * 0.5 - 4;
      const by0 = my - 7;
      const bw = tw + 8;
      const bh = 14;
      if (!hitsOccupied(bx0 - 2, by0 - 2, bx0 + bw + 2, by0 + bh + 2)) {
        occupied.push({ x0: bx0 - 2, y0: by0 - 2, x1: bx0 + bw + 2, y1: by0 + bh + 2 });
        ctx.fillStyle = 'rgba(27, 30, 35, 0.88)';
        ctx.beginPath();
        ctx.roundRect(bx0, by0, bw, bh, 3);
        ctx.fill();
        ctx.fillStyle = '#F8B4AE';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(lbl, mx, my);
        ctx.fillStyle = '#D93B30';
      }
    }
  }

  // 2. Crisp trim scissor badges
  for (let i = 0; i < cache.trims.length; i++) {
    const tr = cache.trims[i];
    if (tr.stitchIdx > limit) break;
    drawTrimScissorMarker(ctx, originX + tr.x * s, originY - tr.y * s, 7, '#F0B44C');
  }

  // 3. Numbered color-stop entry pins
  for (let i = 0; i < cache.stopEntries.length; i++) {
    const entry = cache.stopEntries[i];
    if (entry.stitchIdx > limit) break;
    const shade = cache.shades[entry.threadIndex] ?? cache.shades[0];
    const sx = originX + entry.x * s;
    const sy = originY - entry.y * s;
    const r = 9.5;

    ctx.save();
    ctx.shadowColor = 'rgba(0, 0, 0, 0.45)';
    ctx.shadowBlur = 5;
    ctx.beginPath();
    ctx.arc(sx, sy, r, 0, Math.PI * 2);
    ctx.fillStyle = shade.baseCss;
    ctx.fill();
    ctx.restore();

    ctx.beginPath();
    ctx.arc(sx, sy, r, 0, Math.PI * 2);
    ctx.strokeStyle = '#D49B42';
    ctx.lineWidth = 1.8;
    ctx.stroke();

    ctx.font = '700 10px "IBM Plex Mono", ui-monospace, monospace';
    ctx.fillStyle = shade.isDarkTextOnSwatch ? '#1B1E23' : '#F5F0E6';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(String(entry.stopNumber), sx, sy + 0.5);
  }

  ctx.restore();
}

function drawTrimScissorMarker(
  ctx: CanvasRenderingContext2D,
  sx: number,
  sy: number,
  radius: number,
  accentColor: string,
): void {
  ctx.save();
  ctx.beginPath();
  ctx.arc(sx, sy, radius, 0, Math.PI * 2);
  ctx.fillStyle = 'rgba(27, 30, 35, 0.90)';
  ctx.fill();
  ctx.strokeStyle = accentColor;
  ctx.lineWidth = 1.3;
  ctx.stroke();

  // Miniature crossed scissor blades + ring handles
  const arm = radius * 0.52;
  ctx.strokeStyle = '#F5F0E6';
  ctx.lineWidth = 1.25;
  ctx.beginPath();
  ctx.moveTo(sx - arm, sy - arm * 0.8);
  ctx.lineTo(sx + arm, sy + arm * 0.8);
  ctx.moveTo(sx - arm, sy + arm * 0.8);
  ctx.lineTo(sx + arm, sy - arm * 0.8);
  ctx.stroke();
  ctx.restore();
}

/**
 * Draw the live animated machined metallic presser-foot ring, needle point,
 * and trailing colored thread filament when the stitch-out simulator is active.
 */
export function drawNeedleSimulator(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  camera: ViewportCamera,
  plan: CompiledPlan,
  simStitchLimit: number,
  simPlaying: boolean,
): void {
  if (plan.stitches.length === 0) return;

  const clampedIdx = Math.max(0, Math.min(plan.stitches.length - 1, Math.floor(simStitchLimit)));

  // Locate active needle position & thread color at `clampedIdx`.
  let activeX = 0;
  let activeY = 0;
  let foundPos = false;
  let activeThreadIdx = 0;
  let normalCount = 0;

  for (let i = 0; i <= clampedIdx; i++) {
    const st = plan.stitches[i];
    if (st.op.op === 'color_change') {
      activeThreadIdx = st.op.thread_index;
    } else if (st.op.op === 'normal') {
      normalCount++;
      activeX = st.x;
      activeY = st.y;
      foundPos = true;
    } else if (st.op.op === 'jump') {
      activeX = st.x;
      activeY = st.y;
      foundPos = true;
    }
  }

  if (!foundPos) return;

  const thread = plan.palette[activeThreadIdx] ?? plan.palette[0] ?? FALLBACK_THREAD;
  const s = camera.pxPerMm;
  const originX = cssW * 0.5 - camera.centerX * s;
  const originY = cssH * 0.5 + camera.centerY * s;
  const nx = originX + activeX * s;
  const ny = originY - activeY * s;

  const footR = Math.max(11, Math.min(24, 2.8 * s));
  const bob = simPlaying ? Math.sin(performance.now() * 0.032) * 3.5 : 0;

  ctx.save();

  // 1. Metallic presser-foot shadow on fabric
  ctx.save();
  ctx.beginPath();
  ctx.arc(nx + 2.5, ny + 3.5, footR, 0.35, Math.PI * 2 - 0.35);
  ctx.strokeStyle = 'rgba(0, 0, 0, 0.36)';
  ctx.lineWidth = Math.max(3.5, footR * 0.28);
  ctx.lineCap = 'round';
  ctx.stroke();
  ctx.restore();

  // 2. Machined brushed-steel presser-foot U-ring
  const footGrad = ctx.createLinearGradient(nx - footR, ny - footR, nx + footR, ny + footR);
  footGrad.addColorStop(0, '#F4F6F8');
  footGrad.addColorStop(0.35, '#B7C0CC');
  footGrad.addColorStop(0.7, '#75808E');
  footGrad.addColorStop(1, '#D2D8E0');

  // Vertical shank bar extending behind the presser foot
  ctx.strokeStyle = '#6E7785';
  ctx.lineWidth = Math.max(3, footR * 0.24);
  ctx.lineCap = 'round';
  ctx.beginPath();
  ctx.moveTo(nx, ny - footR);
  ctx.lineTo(nx + footR * 0.45, ny - footR * 2.2);
  ctx.stroke();

  // Open-front circular presser foot ring (opening toward bottom-front)
  ctx.beginPath();
  ctx.arc(nx, ny, footR, Math.PI * 0.65, Math.PI * 2.35);
  ctx.strokeStyle = footGrad;
  ctx.lineWidth = Math.max(3.2, footR * 0.25);
  ctx.stroke();

  // Inner metallic rim highlight
  ctx.beginPath();
  ctx.arc(nx, ny, footR - 1, Math.PI * 0.7, Math.PI * 2.3);
  ctx.strokeStyle = 'rgba(255, 255, 255, 0.48)';
  ctx.lineWidth = 1;
  ctx.stroke();

  // 3. Live trailing colored thread filament leading from penetration through needle eye
  const eyeX = nx + 5;
  const eyeY = ny - 10 - bob;
  ctx.beginPath();
  ctx.moveTo(nx, ny);
  ctx.quadraticCurveTo(nx - 3, ny - 5, eyeX, eyeY);
  ctx.bezierCurveTo(eyeX + 12, eyeY - 12, eyeX + 6, eyeY - 28, eyeX + 20, eyeY - 46);
  ctx.strokeStyle = `rgb(${thread.r}, ${thread.g}, ${thread.b})`;
  ctx.lineWidth = 2.1;
  ctx.lineCap = 'round';
  ctx.stroke();

  // Crisp highlight on live thread filament
  ctx.beginPath();
  ctx.moveTo(nx, ny);
  ctx.quadraticCurveTo(nx - 3, ny - 5, eyeX, eyeY);
  ctx.strokeStyle = 'rgba(255, 255, 255, 0.38)';
  ctx.lineWidth = 0.8;
  ctx.stroke();

  // 4. Tapered steel needle descending to penetration point
  const tipX = nx;
  const tipY = ny - bob * 0.55;
  const topX = nx + 14;
  const topY = ny - 32 - bob;

  ctx.beginPath();
  ctx.moveTo(tipX, tipY);
  ctx.lineTo(topX, topY);
  ctx.strokeStyle = '#3D444E';
  ctx.lineWidth = 3.2;
  ctx.lineCap = 'round';
  ctx.stroke();

  ctx.beginPath();
  ctx.moveTo(tipX, tipY);
  ctx.lineTo(topX, topY);
  ctx.strokeStyle = '#E8EDF2';
  ctx.lineWidth = 1.6;
  ctx.stroke();

  // Active penetration highlight ring
  ctx.beginPath();
  ctx.arc(nx, ny, 3.2, 0, Math.PI * 2);
  ctx.fillStyle = `rgb(${thread.r}, ${thread.g}, ${thread.b})`;
  ctx.fill();
  ctx.strokeStyle = '#F5F0E6';
  ctx.lineWidth = 1.1;
  ctx.stroke();

  // 5. Compact simulator HUD pill at bottom-left (above rulers)
  const hudText = `STITCH ${normalCount.toLocaleString()} / ${plan.metrics.total_stitches.toLocaleString()}  ·  ${thread.code} ${thread.name}`;
  ctx.font = '500 10.5px "IBM Plex Mono", ui-monospace, monospace';
  const tw = ctx.measureText(hudText).width;
  const hx = 34;
  const hy = cssH - 36;
  const hw = tw + 30;
  const hh = 24;

  ctx.fillStyle = 'rgba(27, 30, 35, 0.92)';
  ctx.beginPath();
  ctx.roundRect(hx, hy, hw, hh, 5);
  ctx.fill();
  ctx.strokeStyle = '#D49B42';
  ctx.lineWidth = 1;
  ctx.stroke();

  ctx.beginPath();
  ctx.arc(hx + 12, hy + hh * 0.5, 4.5, 0, Math.PI * 2);
  ctx.fillStyle = `rgb(${thread.r}, ${thread.g}, ${thread.b})`;
  ctx.fill();
  ctx.strokeStyle = 'rgba(245, 240, 230, 0.6)';
  ctx.lineWidth = 1;
  ctx.stroke();

  ctx.fillStyle = '#F5F0E6';
  ctx.textAlign = 'left';
  ctx.textBaseline = 'middle';
  ctx.fillText(hudText, hx + 22, hy + hh * 0.5 + 0.5);

  ctx.restore();
}

function findLimitIndex(
  stitchIdx: Int32Array,
  start: number,
  end: number,
  limit: number,
): number {
  let lo = start;
  let hi = end;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (stitchIdx[mid] <= limit) {
      lo = mid + 1;
    } else {
      hi = mid;
    }
  }
  return lo;
}
