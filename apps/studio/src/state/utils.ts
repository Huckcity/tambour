import type {
  BezierPath,
  FillPattern,
  PathSegment,
  Point,
  RunStyle,
  SatinRail,
  SatinRung,
  StitchObject,
  StitchParams,
  TambourDocument,
  ThreadBrand,
} from '../types';

export type ShapeKind =
  | 'rectangle'
  | 'ellipse'
  | 'shield'
  | 'star5'
  | 'star8'
  | 'heart'
  | 'hexagon';

let uidCounter = 0;

export function uid(prefix: string): string {
  uidCounter += 1;
  const rnd = Math.random().toString(36).slice(2, 7);
  return `${prefix}_${Date.now().toString(36)}_${uidCounter}_${rnd}`;
}

export function escapeHtml(value: string): string {
  return value
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

export function cloneDoc(doc: TambourDocument): TambourDocument {
  if (typeof structuredClone === 'function') {
    return structuredClone(doc);
  }
  return JSON.parse(JSON.stringify(doc)) as TambourDocument;
}

export function clamp(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min;
  return Math.min(max, Math.max(min, value));
}

export function formatNumber(n: number): string {
  return Math.round(n).toLocaleString('en-GB');
}

export function formatTimeMinutes(minutes: number): string {
  if (!Number.isFinite(minutes) || minutes <= 0) return '0m 00s';
  const totalSeconds = Math.max(1, Math.round(minutes * 60));
  const mins = Math.floor(totalSeconds / 60);
  const secs = totalSeconds % 60;
  return `${mins}m ${String(secs).padStart(2, '0')}s`;
}

export function sanitizeFilename(title: string): string {
  const cleaned = title
    .toLowerCase()
    .trim()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
  return cleaned || 'tambour-design';
}

export function downloadBlob(bytes: Uint8Array, filename: string, mime: string): void {
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const blob = new Blob([copy], { type: mime });
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  document.body.removeChild(link);
  window.setTimeout(() => URL.revokeObjectURL(url), 1500);
}

export function defaultStitchParams(
  kind: 'fill' | 'satin' | 'run' | 'text' | 'motif',
  angleDeg = 25,
): StitchParams {
  const base: StitchParams = {
    density_mm: 0.42,
    stitch_length_mm: 3.5,
    min_stitch_mm: 0.4,
    max_stitch_mm: 12.0,
    angle_deg: angleDeg,
    pull_comp_mm: 0.2,
    underlay: ['edge_run'],
    auto_split_mm: 7.5,
    short_stitch_corners: true,
    lock_stitches: true,
    trim_after: true,
    stagger_offset: 0.33,
    wave_amplitude_mm: 2.2,
    wave_period_mm: 14.0,
    motif_id: null,
  };

  if (kind === 'satin' || kind === 'text') {
    return {
      ...base,
      density_mm: 0.4,
      stitch_length_mm: 3.0,
      underlay: ['center_run', 'zig_zag'],
      auto_split_mm: 7.5,
    };
  }
  if (kind === 'fill') {
    return {
      ...base,
      density_mm: 0.44,
      stitch_length_mm: 3.6,
      angle_deg: angleDeg,
      underlay: ['edge_run', 'tatami'],
    };
  }
  if (kind === 'run') {
    return {
      ...base,
      density_mm: 0.45,
      stitch_length_mm: 2.5,
      pull_comp_mm: 0.0,
      underlay: [],
    };
  }
  return base;
}

export const THREAD_BRAND_LABELS: Record<ThreadBrand, string> = {
  madeira_rayon40: 'Madeira Rayon 40',
  brother_embroidery: 'Brother Embroidery',
  sulky_rayon: 'Sulky Rayon 40',
  isacord_poly: 'Isacord Poly 40',
  dmc_cotton: 'DMC Cotton',
  gutermann: 'Gütermann Rayon',
  custom: 'Custom Thread',
};

export const CATALOG_BRANDS: ThreadBrand[] = [
  'madeira_rayon40',
  'brother_embroidery',
  'sulky_rayon',
  'isacord_poly',
  'dmc_cotton',
  'gutermann',
];

export const FILL_PATTERN_LABELS: Record<FillPattern, string> = {
  tatami_standard: 'Tatami Standard',
  tatami_brick: 'Tatami Brick',
  wave: 'Wave',
  contour: 'Contour',
  ripple: 'Ripple',
  cross_stitch: 'Cross Stitch',
  stipple: 'Stipple',
};

export const RUN_STYLE_LABELS: Record<RunStyle, string> = {
  single: 'Single Run',
  triple_bean: 'Triple Bean',
  backstitch: 'Backstitch',
  stem_stitch: 'Stem Stitch',
  satin_border: 'Satin Border',
  motif_run: 'Motif Run',
};

export const SHAPE_KIND_LABELS: Record<ShapeKind, string> = {
  rectangle: 'Rectangle',
  ellipse: 'Ellipse',
  shield: 'Rounded Shield',
  star5: '5-Point Star',
  star8: '8-Point Star',
  heart: 'Heart',
  hexagon: 'Hexagon',
};

export function polylineToBezier(points: Point[], closed: boolean): BezierPath {
  const segments: PathSegment[] = [];
  if (points.length > 0) {
    segments.push({ type: 'move_to', to: { x: points[0].x, y: points[0].y } });
    for (let i = 1; i < points.length; i += 1) {
      segments.push({ type: 'line_to', to: { x: points[i].x, y: points[i].y } });
    }
    if (closed && points.length >= 3) {
      segments.push({ type: 'close' });
    }
  }
  return { segments, closed };
}

export function translateBezierPath(path: BezierPath, dx: number, dy: number): BezierPath {
  return {
    closed: path.closed,
    segments: path.segments.map((seg): PathSegment => {
      switch (seg.type) {
        case 'move_to':
          return { type: 'move_to', to: { x: seg.to.x + dx, y: seg.to.y + dy } };
        case 'line_to':
          return { type: 'line_to', to: { x: seg.to.x + dx, y: seg.to.y + dy } };
        case 'quad_to':
          return {
            type: 'quad_to',
            ctrl: { x: seg.ctrl.x + dx, y: seg.ctrl.y + dy },
            to: { x: seg.to.x + dx, y: seg.to.y + dy },
          };
        case 'cubic_to':
          return {
            type: 'cubic_to',
            ctrl1: { x: seg.ctrl1.x + dx, y: seg.ctrl1.y + dy },
            ctrl2: { x: seg.ctrl2.x + dx, y: seg.ctrl2.y + dy },
            to: { x: seg.to.x + dx, y: seg.to.y + dy },
          };
        case 'close':
          return { type: 'close' };
      }
    }),
  };
}

export function translateObject(obj: StitchObject, dx: number, dy: number): StitchObject {
  const g = obj.geometry;
  switch (g.kind) {
    case 'run':
      return {
        ...obj,
        geometry: { ...g, path: translateBezierPath(g.path, dx, dy) },
      };
    case 'fill':
      return {
        ...obj,
        geometry: {
          ...g,
          outer: translateBezierPath(g.outer, dx, dy),
          holes: g.holes.map((h) => translateBezierPath(h, dx, dy)),
        },
      };
    case 'satin':
      return {
        ...obj,
        geometry: {
          kind: 'satin',
          rail: {
            left: translateBezierPath(g.rail.left, dx, dy),
            right: translateBezierPath(g.rail.right, dx, dy),
            rungs: g.rail.rungs.map((r) => ({
              left: { x: r.left.x + dx, y: r.left.y + dy },
              right: { x: r.right.x + dx, y: r.right.y + dy },
            })),
          },
        },
      };
    case 'text':
      return {
        ...obj,
        geometry: {
          ...g,
          origin: { x: g.origin.x + dx, y: g.origin.y + dy },
        },
      };
    case 'motif':
      return {
        ...obj,
        geometry: {
          ...g,
          origin: { x: g.origin.x + dx, y: g.origin.y + dy },
        },
      };
    case 'raw_stitches':
      return {
        ...obj,
        geometry: {
          kind: 'raw_stitches',
          points: g.points.map((p) => ({ x: p.x + dx, y: p.y + dy })),
        },
      };
  }
}

export function buildShapeOutlinePoints(shape: ShapeKind, p0: Point, p1: Point): Point[] {
  const minX = Math.min(p0.x, p1.x);
  const maxX = Math.max(p0.x, p1.x);
  const minY = Math.min(p0.y, p1.y);
  const maxY = Math.max(p0.y, p1.y);
  const cx = (minX + maxX) * 0.5;
  const cy = (minY + maxY) * 0.5;
  const rx = Math.max(1.5, (maxX - minX) * 0.5);
  const ry = Math.max(1.5, (maxY - minY) * 0.5);

  switch (shape) {
    case 'rectangle':
      return [
        { x: minX, y: minY },
        { x: maxX, y: minY },
        { x: maxX, y: maxY },
        { x: minX, y: maxY },
      ];
    case 'ellipse': {
      const pts: Point[] = [];
      const steps = 36;
      for (let i = 0; i < steps; i += 1) {
        const a = (i / steps) * Math.PI * 2;
        pts.push({ x: cx + Math.cos(a) * rx, y: cy + Math.sin(a) * ry });
      }
      return pts;
    }
    case 'shield': {
      // Classic heraldic shield (+Y up)
      const pts: Point[] = [
        { x: cx - rx * 0.88, y: maxY },
        { x: cx + rx * 0.88, y: maxY },
        { x: maxX, y: maxY - ry * 0.24 },
        { x: maxX, y: cy + ry * 0.05 },
      ];
      // Taper smoothly to bottom point
      const arcSteps = 8;
      for (let i = 1; i <= arcSteps; i += 1) {
        const t = i / arcSteps;
        const x = cx + rx * Math.cos(t * Math.PI * 0.5);
        const y = cy + ry * 0.05 - ry * 1.05 * Math.pow(t, 1.35);
        pts.push({ x, y });
      }
      for (let i = arcSteps - 1; i >= 0; i -= 1) {
        const t = i / arcSteps;
        const x = cx - rx * Math.cos(t * Math.PI * 0.5);
        const y = cy + ry * 0.05 - ry * 1.05 * Math.pow(t, 1.35);
        pts.push({ x, y });
      }
      pts.push({ x: minX, y: maxY - ry * 0.24 });
      return pts;
    }
    case 'star5':
    case 'star8': {
      const spikes = shape === 'star5' ? 5 : 8;
      const innerRatio = shape === 'star5' ? 0.42 : 0.48;
      const pts: Point[] = [];
      const total = spikes * 2;
      for (let i = 0; i < total; i += 1) {
        const angle = Math.PI * 0.5 + (i / total) * Math.PI * 2;
        const mult = i % 2 === 0 ? 1.0 : innerRatio;
        pts.push({
          x: cx + Math.cos(angle) * rx * mult,
          y: cy + Math.sin(angle) * ry * mult,
        });
      }
      return pts;
    }
    case 'heart': {
      const pts: Point[] = [];
      const steps = 40;
      for (let i = 0; i < steps; i += 1) {
        const t = (i / steps) * Math.PI * 2;
        const hx = 16 * Math.pow(Math.sin(t), 3);
        const hy =
          13 * Math.cos(t) -
          5 * Math.cos(2 * t) -
          2 * Math.cos(3 * t) -
          Math.cos(4 * t);
        pts.push({
          x: cx + (hx / 16) * rx,
          y: cy + ((hy + 2.5) / 15.5) * ry,
        });
      }
      return pts;
    }
    case 'hexagon': {
      const pts: Point[] = [];
      for (let i = 0; i < 6; i += 1) {
        const a = Math.PI / 6 + (i / 6) * Math.PI * 2;
        pts.push({ x: cx + Math.cos(a) * rx, y: cy + Math.sin(a) * ry });
      }
      return pts;
    }
  }
}

export function buildShapePath(shape: ShapeKind, p0: Point, p1: Point): BezierPath {
  if (shape === 'ellipse') {
    const cx = (p0.x + p1.x) * 0.5;
    const cy = (p0.y + p1.y) * 0.5;
    const rx = Math.max(1.5, Math.abs(p1.x - p0.x) * 0.5);
    const ry = Math.max(1.5, Math.abs(p1.y - p0.y) * 0.5);
    const k = 0.552284749831;
    const kx = rx * k;
    const ky = ry * k;
    return {
      closed: true,
      segments: [
        { type: 'move_to', to: { x: cx + rx, y: cy } },
        {
          type: 'cubic_to',
          ctrl1: { x: cx + rx, y: cy + ky },
          ctrl2: { x: cx + kx, y: cy + ry },
          to: { x: cx, y: cy + ry },
        },
        {
          type: 'cubic_to',
          ctrl1: { x: cx - kx, y: cy + ry },
          ctrl2: { x: cx - rx, y: cy + ky },
          to: { x: cx - rx, y: cy },
        },
        {
          type: 'cubic_to',
          ctrl1: { x: cx - rx, y: cy - ky },
          ctrl2: { x: cx - kx, y: cy - ry },
          to: { x: cx, y: cy - ry },
        },
        {
          type: 'cubic_to',
          ctrl1: { x: cx + kx, y: cy - ry },
          ctrl2: { x: cx + rx, y: cy - ky },
          to: { x: cx + rx, y: cy },
        },
        { type: 'close' },
      ],
    };
  }
  return polylineToBezier(buildShapeOutlinePoints(shape, p0, p1), true);
}

function perpDistance(p: Point, a: Point, b: Point): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const lenSq = dx * dx + dy * dy;
  if (lenSq <= 1e-9) {
    return Math.hypot(p.x - a.x, p.y - a.y);
  }
  const t = clamp(((p.x - a.x) * dx + (p.y - a.y) * dy) / lenSq, 0, 1);
  return Math.hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy));
}

export function douglasPeucker(points: Point[], toleranceMm: number): Point[] {
  if (points.length <= 2) return points.slice();
  let maxDist = 0;
  let splitIdx = 0;
  const first = points[0];
  const last = points[points.length - 1];
  for (let i = 1; i < points.length - 1; i += 1) {
    const d = perpDistance(points[i], first, last);
    if (d > maxDist) {
      maxDist = d;
      splitIdx = i;
    }
  }
  if (maxDist > toleranceMm) {
    const left = douglasPeucker(points.slice(0, splitIdx + 1), toleranceMm);
    const right = douglasPeucker(points.slice(splitIdx), toleranceMm);
    return left.slice(0, -1).concat(right);
  }
  return [first, last];
}

/**
 * A hand-drawn stroke as a smooth curve. Hand wobble under `toleranceMm` goes, the points that are left are joined
 * with curves, and a turn sharper than `cornerDeg` stays a corner.
 */
export function freehandToBezier(raw: Point[], toleranceMm = 0.12, cornerDeg = 55): BezierPath {
  const eased = raw.map((p, i) => {
    if (i === 0 || i === raw.length - 1) return p;
    const a = raw[i - 1];
    const b = raw[i + 1];
    const turn = Math.abs(Math.atan2(
      (p.x - a.x) * (b.y - p.y) - (p.y - a.y) * (b.x - p.x),
      (p.x - a.x) * (b.x - p.x) + (p.y - a.y) * (b.y - p.y),
    ));
    if (turn > (cornerDeg * Math.PI) / 180) return p;
    return { x: (a.x + 2 * p.x + b.x) / 4, y: (a.y + 2 * p.y + b.y) / 4 };
  });
  const pts = douglasPeucker(eased, toleranceMm);
  if (pts.length < 3) return polylineToBezier(pts, false);
  const dir = (a: Point, b: Point): Point => {
    const d = Math.hypot(b.x - a.x, b.y - a.y) || 1;
    return { x: (b.x - a.x) / d, y: (b.y - a.y) / d };
  };
  // The direction of travel at each point; null at the ends and at corners, where the curve is not rounded off.
  const cosCorner = Math.cos((cornerDeg * Math.PI) / 180);
  const tangents = pts.map((p, i): Point | null => {
    if (i === 0 || i === pts.length - 1) return null;
    const u = dir(pts[i - 1], p);
    const v = dir(p, pts[i + 1]);
    if (u.x * v.x + u.y * v.y < cosCorner) return null;
    // The shorter side says more about the direction here.
    const lu = Math.hypot(p.x - pts[i - 1].x, p.y - pts[i - 1].y);
    const lv = Math.hypot(pts[i + 1].x - p.x, pts[i + 1].y - p.y);
    return dir({ x: 0, y: 0 }, { x: u.x * lv + v.x * lu, y: u.y * lv + v.y * lu });
  });
  const segments: PathSegment[] = [{ type: 'move_to', to: { ...pts[0] } }];
  for (let i = 1; i < pts.length; i += 1) {
    const a = pts[i - 1];
    const b = pts[i];
    const h = Math.hypot(b.x - a.x, b.y - a.y) / 3;
    const ta = tangents[i - 1] ?? dir(a, b);
    const tb = tangents[i] ?? dir(a, b);
    segments.push({
      type: 'cubic_to',
      ctrl1: { x: a.x + ta.x * h, y: a.y + ta.y * h },
      ctrl2: { x: b.x - tb.x * h, y: b.y - tb.y * h },
      to: { ...b },
    });
  }
  return { segments, closed: false };
}

export function satinCenterlineRails(
  points: Point[],
  widthMm: number,
): { left: Point[]; right: Point[] } {
  const half = Math.max(0.4, widthMm * 0.5);
  const left: Point[] = [];
  const right: Point[] = [];
  for (let i = 0; i < points.length; i += 1) {
    let tx = 1;
    let ty = 0;
    if (points.length >= 2) {
      if (i === 0) {
        tx = points[1].x - points[0].x;
        ty = points[1].y - points[0].y;
      } else if (i === points.length - 1) {
        tx = points[i].x - points[i - 1].x;
        ty = points[i].y - points[i - 1].y;
      } else {
        const dx1 = points[i].x - points[i - 1].x;
        const dy1 = points[i].y - points[i - 1].y;
        const l1 = Math.hypot(dx1, dy1) || 1;
        const dx2 = points[i + 1].x - points[i].x;
        const dy2 = points[i + 1].y - points[i].y;
        const l2 = Math.hypot(dx2, dy2) || 1;
        tx = dx1 / l1 + dx2 / l2;
        ty = dy1 / l1 + dy2 / l2;
        if (Math.hypot(tx, ty) < 1e-4) {
          tx = dx1;
          ty = dy1;
        }
      }
    }
    const len = Math.hypot(tx, ty) || 1;
    const nx = -ty / len;
    const ny = tx / len;
    left.push({ x: points[i].x + nx * half, y: points[i].y + ny * half });
    right.push({ x: points[i].x - nx * half, y: points[i].y - ny * half });
  }
  return { left, right };
}

export function satinFromPairedPoints(leftPts: Point[], rightPts: Point[]): SatinRail {
  const count = Math.min(leftPts.length, rightPts.length);
  const rungs: SatinRung[] = [];
  for (let i = 0; i < count; i += 1) {
    rungs.push({ left: leftPts[i], right: rightPts[i] });
  }
  return {
    left: polylineToBezier(leftPts.slice(0, count), false),
    right: polylineToBezier(rightPts.slice(0, count), false),
    rungs,
  };
}

export function satinFromCenterline(points: Point[], widthMm: number): SatinRail {
  const { left, right } = satinCenterlineRails(points, widthMm);
  return satinFromPairedPoints(left, right);
}

export function parseHexColor(hex: string): { r: number; g: number; b: number } | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return {
    r: (n >> 16) & 0xff,
    g: (n >> 8) & 0xff,
    b: n & 0xff,
  };
}

export function hexFromRgb(r: number, g: number, b: number): string {
  const hex = (v: number) => clamp(Math.round(v), 0, 255).toString(16).padStart(2, '0');
  return `#${hex(r)}${hex(g)}${hex(b)}`.toUpperCase();
}
