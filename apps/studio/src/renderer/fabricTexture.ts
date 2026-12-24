import type { FabricType } from '../types';

export interface FabricVisualSpec {
  bgHex: string;
  weaveHex: string;
  bgRgb: [number, number, number];
  weaveRgb: [number, number, number];
  isDark: boolean;
  /** Physical width/height of one seamless procedural tile in millimeters. */
  tileMm: number;
}

const TILE_PX = 160;

const FABRIC_SPECS: Record<FabricType, FabricVisualSpec> = {
  raw_linen: {
    bgHex: '#EFE7D6',
    weaveHex: '#DFD3BC',
    bgRgb: [239, 231, 214],
    weaveRgb: [223, 211, 188],
    isDark: false,
    tileMm: 16,
  },
  indigo_denim: {
    bgHex: '#29384D',
    weaveHex: '#364A66',
    bgRgb: [41, 56, 77],
    weaveRgb: [54, 74, 102],
    isDark: true,
    tileMm: 12,
  },
  cream_felt: {
    bgHex: '#F2ECE0',
    weaveHex: '#E2D9C8',
    bgRgb: [242, 236, 224],
    weaveRgb: [226, 217, 200],
    isDark: false,
    tileMm: 18,
  },
  black_pique: {
    bgHex: '#1E2229',
    weaveHex: '#2B303A',
    bgRgb: [30, 34, 41],
    weaveRgb: [43, 48, 58],
    isDark: true,
    tileMm: 12,
  },
  duck_canvas: {
    bgHex: '#DDD3BE',
    weaveHex: '#C8BBA2',
    bgRgb: [221, 211, 190],
    weaveRgb: [200, 187, 162],
    isDark: false,
    tileMm: 16,
  },
  dark_velvet: {
    bgHex: '#1B1A24',
    weaveHex: '#292738',
    bgRgb: [27, 26, 36],
    weaveRgb: [41, 39, 56],
    isDark: true,
    tileMm: 28,
  },
  cotton_twill: {
    bgHex: '#EAE5D8',
    weaveHex: '#D6CFC0',
    bgRgb: [234, 229, 216],
    weaveRgb: [214, 207, 192],
    isDark: false,
    tileMm: 12,
  },
  terry_towel: {
    bgHex: '#F4F1EA',
    weaveHex: '#DDD8CC',
    bgRgb: [244, 241, 234],
    weaveRgb: [221, 216, 204],
    isDark: false,
    tileMm: 16,
  },
};

const tileCache = new Map<FabricType, HTMLCanvasElement>();

export function getFabricVisualSpec(fabric: FabricType): FabricVisualSpec {
  return FABRIC_SPECS[fabric] ?? FABRIC_SPECS.raw_linen;
}

function hash2(x: number, y: number): number {
  let h = (Math.imul(x, 374761393) ^ Math.imul(y, 668265263)) >>> 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177) >>> 0;
  h = (h ^ (h >>> 16)) >>> 0;
  return (h & 0x00ffffff) / 16777215;
}

function wrapMod(i: number, period: number): number {
  const m = i % period;
  return m < 0 ? m + period : m;
}

/** Seamless periodic 2D value noise in [0, 1] with exact wrap at `period`. */
function periodicNoise(u: number, v: number, period: number, seed: number): number {
  const x = u * period;
  const y = v * period;
  const ix = Math.floor(x);
  const iy = Math.floor(y);
  const fx = x - ix;
  const fy = y - iy;
  const ux = fx * fx * (3 - 2 * fx);
  const uy = fy * fy * (3 - 2 * fy);

  const x0 = wrapMod(ix, period) + seed * 97;
  const x1 = wrapMod(ix + 1, period) + seed * 97;
  const y0 = wrapMod(iy, period) + seed * 193;
  const y1 = wrapMod(iy + 1, period) + seed * 193;

  const a = hash2(x0, y0);
  const b = hash2(x1, y0);
  const c = hash2(x0, y1);
  const d = hash2(x1, y1);

  return a + (b - a) * ux + (c - a + (a - b - c + d) * ux) * uy;
}

function clamp01(v: number): number {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

function sampleFabricGrain(fabric: FabricType, u: number, v: number): number {
  const tau = Math.PI * 2;
  switch (fabric) {
    case 'raw_linen': {
      // 26 threads across 16 mm (~1.625 threads/mm), seamlessly periodic over u,v in [0,1)
      const count = 26;
      const wx = Math.sin(u * count * tau);
      const wy = Math.sin(v * count * tau);
      const ix = Math.floor(u * count);
      const iy = Math.floor(v * count);
      const checker = ((ix + iy) & 1) === 0 ? 1 : -1;
      const slubH = (hash2(3, iy) - 0.5) * 0.28;
      const slubV = (hash2(ix, 7) - 0.5) * 0.28;
      const micro = (periodicNoise(u, v, 32, 1) - 0.5) * 0.14;
      const overUnder = (wx * 0.5 + wy * 0.5) * 0.35 + checker * (wx - wy) * 0.24;
      return clamp01(0.5 + overUnder + slubH + slubV + micro);
    }

    case 'indigo_denim': {
      // 2/1 diagonal denim twill with pale raw-cotton weft flecks
      const diagCount = 28;
      const diag = (u * diagCount + v * diagCount) % 1;
      const twill = diag < 0.64 ? 0.22 : 0.84;
      const cross = Math.sin((u * 26 - v * 26) * tau) * 0.13;
      const slub = (hash2(Math.floor(u * 28), 11) - 0.5) * 0.16;
      const fleckCell = hash2(Math.floor(u * 36), Math.floor(v * 36));
      const fleck = fleckCell > 0.93 ? 0.36 : 0;
      return clamp01(twill + cross + slub + fleck);
    }

    case 'cream_felt': {
      // Soft multi-octave pressed wool felt fiber mottling
      const n1 = periodicNoise(u, v, 14, 2);
      const n2 = periodicNoise(u, v, 34, 5);
      const n3 = periodicNoise(u, v, 68, 9);
      const speck = hash2(Math.floor(u * 80), Math.floor(v * 80)) > 0.96 ? 0.26 : 0;
      return clamp01(0.18 + n1 * 0.40 + n2 * 0.28 + n3 * 0.16 + speck);
    }

    case 'black_pique': {
      // Staggered honeycomb polo knit dimples
      const cols = 18;
      const rows = 18;
      const row = Math.floor(v * rows);
      const uCell = ((u * cols + ((row & 1) ? 0.5 : 0)) % 1) - 0.5;
      const vCell = (v * rows) % 1 - 0.5;
      const diamond = (Math.abs(uCell) + Math.abs(vCell)) * 1.65;
      const knit = (periodicNoise(u, v, 36, 4) - 0.5) * 0.12;
      return clamp01(1.0 - diamond + knit);
    }

    case 'duck_canvas': {
      // Sturdy 2x2 basket weave
      const count = 22;
      const bx = Math.sin(u * count * tau);
      const by = Math.sin(v * count * tau);
      const ix = Math.floor(u * (count / 2));
      const iy = Math.floor(v * (count / 2));
      const block = ((ix + iy) & 1) === 0 ? bx : by;
      const grain = (periodicNoise(u, v, 44, 6) - 0.5) * 0.20;
      return clamp01(0.5 + block * 0.38 + grain);
    }

    case 'dark_velvet': {
      // Plush directional velvet nap sheen with fine velvet pile grain
      const nap1 = periodicNoise(u, v, 4, 3);
      const nap2 = periodicNoise(u, v, 12, 8);
      const micro = hash2(Math.floor(u * 96), Math.floor(v * 96)) * 0.16;
      return clamp01(nap1 * 0.56 + nap2 * 0.28 + micro);
    }

    case 'cotton_twill': {
      // Crisp fine diagonal patch twill ribs
      const count = 32;
      const rib = Math.sin((u * count + v * count) * tau) * 0.38;
      const cross = Math.sin((u * count - v * count) * tau) * 0.12;
      const micro = (periodicNoise(u, v, 32, 7) - 0.5) * 0.10;
      return clamp01(0.5 + rib + cross + micro);
    }

    case 'terry_towel': {
      // Looped organic terry pile clusters with warm micro-shadows
      const loop1 = periodicNoise(u, v, 24, 10);
      const loop2 = periodicNoise(u, v, 48, 13);
      const loopRidge = Math.sin(u * 20 * tau) * Math.cos(v * 20 * tau) * 0.14;
      const shadow = loop1 < 0.33 ? -0.24 : 0.16;
      return clamp01(0.42 + loop1 * 0.30 + loop2 * 0.24 + loopRidge + shadow);
    }
  }
}

function buildFabricTileCanvas(fabric: FabricType): HTMLCanvasElement {
  const existing = tileCache.get(fabric);
  if (existing) return existing;

  const spec = getFabricVisualSpec(fabric);
  const canvas = document.createElement('canvas');
  canvas.width = TILE_PX;
  canvas.height = TILE_PX;
  const ctx = canvas.getContext('2d');
  if (!ctx) return canvas;

  const img = ctx.createImageData(TILE_PX, TILE_PX);
  const data = img.data;
  const [br, bg, bb] = spec.bgRgb;
  const [wr, wg, wb] = spec.weaveRgb;

  // Give dark fabrics slightly crisper weave contrast so texture reads clearly under studio lighting.
  const weaveStrength = spec.isDark ? 0.92 : 0.84;

  let offset = 0;
  for (let py = 0; py < TILE_PX; py++) {
    const v = py / TILE_PX;
    for (let px = 0; px < TILE_PX; px++) {
      const u = px / TILE_PX;
      const grain = sampleFabricGrain(fabric, u, v);
      const t = clamp01(grain * weaveStrength);
      // Slight subtle warmth/shadow modulation around the woven thread ridges
      const microMod = 0.96 + grain * 0.07;

      data[offset] = Math.max(0, Math.min(255, Math.round((br + (wr - br) * t) * microMod)));
      data[offset + 1] = Math.max(0, Math.min(255, Math.round((bg + (wg - bg) * t) * microMod)));
      data[offset + 2] = Math.max(0, Math.min(255, Math.round((bb + (wb - bb) * t) * microMod)));
      data[offset + 3] = 255;
      offset += 4;
    }
  }

  ctx.putImageData(img, 0, 0);
  tileCache.set(fabric, canvas);
  return canvas;
}

/**
 * Create a world-space-anchored procedural fabric CanvasPattern so the woven grain
 * scales and pans smoothly with physical millimeter coordinates.
 */
export function createWorldFabricPattern(
  ctx: CanvasRenderingContext2D,
  fabric: FabricType,
  originScreenX: number,
  originScreenY: number,
  pxPerMm: number,
): CanvasPattern | null {
  const tile = buildFabricTileCanvas(fabric);
  const pattern = ctx.createPattern(tile, 'repeat');
  if (!pattern) return null;

  const spec = getFabricVisualSpec(fabric);
  // Clamp minimum texture scale slightly so extreme zoom-out avoids moiré aliasing.
  const scale = Math.max(0.18, (spec.tileMm * pxPerMm) / TILE_PX);
  if (typeof pattern.setTransform === 'function' && typeof DOMMatrix !== 'undefined') {
    const matrix = new DOMMatrix().translate(originScreenX, originScreenY).scale(scale, scale);
    pattern.setTransform(matrix);
  }
  return pattern;
}
