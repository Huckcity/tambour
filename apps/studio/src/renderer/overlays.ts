import type {
  BBox,
  BezierPath,
  CompiledPlan,
  Point,
  SatinRail,
  StitchObject,
  TambourDocument,
  ToolOverlayState,
  ViewportCamera,
} from '../types';

function distSq(a: Point, b: Point): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  return dx * dx + dy * dy;
}

function lerpPt(a: Point, b: Point, t: number): Point {
  return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
}

function pointToSegmentDistSq(p: Point, a: Point, b: Point): number {
  const abx = b.x - a.x;
  const aby = b.y - a.y;
  const lenSq = abx * abx + aby * aby;
  if (lenSq <= 1e-12) return distSq(p, a);
  const t = Math.max(0, Math.min(1, ((p.x - a.x) * abx + (p.y - a.y) * aby) / lenSq));
  const px = a.x + abx * t;
  const py = a.y + aby * t;
  const dx = p.x - px;
  const dy = p.y - py;
  return dx * dx + dy * dy;
}

function flattenQuad(
  p0: Point,
  p1: Point,
  p2: Point,
  tolSq: number,
  depth: number,
  out: Point[],
): void {
  if (depth >= 9 || pointToSegmentDistSq(p1, p0, p2) <= tolSq) {
    out.push(p2);
    return;
  }
  const p01 = lerpPt(p0, p1, 0.5);
  const p12 = lerpPt(p1, p2, 0.5);
  const mid = lerpPt(p01, p12, 0.5);
  flattenQuad(p0, p01, mid, tolSq, depth + 1, out);
  flattenQuad(mid, p12, p2, tolSq, depth + 1, out);
}

function flattenCubic(
  p0: Point,
  p1: Point,
  p2: Point,
  p3: Point,
  tolSq: number,
  depth: number,
  out: Point[],
): void {
  if (
    depth >= 9 ||
    (pointToSegmentDistSq(p1, p0, p3) <= tolSq && pointToSegmentDistSq(p2, p0, p3) <= tolSq)
  ) {
    out.push(p3);
    return;
  }
  const p01 = lerpPt(p0, p1, 0.5);
  const p12 = lerpPt(p1, p2, 0.5);
  const p23 = lerpPt(p2, p3, 0.5);
  const p012 = lerpPt(p01, p12, 0.5);
  const p123 = lerpPt(p12, p23, 0.5);
  const mid = lerpPt(p012, p123, 0.5);
  flattenCubic(p0, p01, p012, mid, tolSq, depth + 1, out);
  flattenCubic(mid, p123, p23, p3, tolSq, depth + 1, out);
}

/** Flatten a Bézier path into polylines within `toleranceMm` (matching Rust `BezierPath::flatten`). */
export function flattenBezierPath(path: BezierPath, toleranceMm = 0.3): Point[][] {
  const tol = Math.max(0.05, Math.min(5, toleranceMm));
  const tolSq = tol * tol;
  const polylines: Point[][] = [];
  let current: Point[] = [];
  let start: Point = { x: 0, y: 0 };
  let cursor: Point = { x: 0, y: 0 };

  for (const seg of path.segments) {
    switch (seg.type) {
      case 'move_to':
        if (current.length >= 2) polylines.push(current);
        current = [seg.to];
        start = seg.to;
        cursor = seg.to;
        break;
      case 'line_to':
        if (current.length === 0) current.push(cursor);
        if (distSq(cursor, seg.to) > 1e-10) current.push(seg.to);
        cursor = seg.to;
        break;
      case 'quad_to':
        if (current.length === 0) current.push(cursor);
        flattenQuad(cursor, seg.ctrl, seg.to, tolSq, 0, current);
        cursor = seg.to;
        break;
      case 'cubic_to':
        if (current.length === 0) current.push(cursor);
        flattenCubic(cursor, seg.ctrl1, seg.ctrl2, seg.to, tolSq, 0, current);
        cursor = seg.to;
        break;
      case 'close':
        if (current.length > 0 && distSq(cursor, start) > 1e-10) {
          current.push(start);
        }
        cursor = start;
        if (current.length >= 2) polylines.push(current);
        current = [];
        break;
    }
  }

  if (current.length >= 2) {
    if (path.closed) {
      const first = current[0];
      const last = current[current.length - 1];
      if (distSq(first, last) > 1e-10) current.push(first);
    }
    polylines.push(current);
  }
  return polylines;
}

function emptyBBox(): BBox {
  return {
    min_x: Infinity,
    min_y: Infinity,
    max_x: -Infinity,
    max_y: -Infinity,
  };
}

function includePt(b: BBox, p: Point): void {
  if (!Number.isFinite(p.x) || !Number.isFinite(p.y)) return;
  if (p.x < b.min_x) b.min_x = p.x;
  if (p.y < b.min_y) b.min_y = p.y;
  if (p.x > b.max_x) b.max_x = p.x;
  if (p.y > b.max_y) b.max_y = p.y;
}

function isValidBBox(b: BBox): boolean {
  return (
    Number.isFinite(b.min_x) &&
    Number.isFinite(b.min_y) &&
    Number.isFinite(b.max_x) &&
    Number.isFinite(b.max_y) &&
    b.min_x <= b.max_x &&
    b.min_y <= b.max_y
  );
}

function expandBBox(b: BBox, margin: number): BBox {
  return {
    min_x: b.min_x - margin,
    min_y: b.min_y - margin,
    max_x: b.max_x + margin,
    max_y: b.max_y + margin,
  };
}

function pointInBBox(p: Point, b: BBox, pad = 0): boolean {
  return (
    p.x >= b.min_x - pad &&
    p.x <= b.max_x + pad &&
    p.y >= b.min_y - pad &&
    p.y <= b.max_y + pad
  );
}

function boundsFromCompiledObject(plan: CompiledPlan | null, objIndex: number): BBox | null {
  if (!plan) return null;
  const b = emptyBBox();
  for (let i = 0; i < plan.stitches.length; i++) {
    const st = plan.stitches[i];
    if (st.object_index === objIndex && st.op.op === 'normal') {
      includePt(b, { x: st.x, y: st.y });
    }
  }
  return isValidBBox(b) ? b : null;
}

/** Compute an accurate world-space bounding box for any `StitchObject`. */
export function computeObjectBounds(
  obj: StitchObject,
  plan: CompiledPlan | null = null,
  objIndex = -1,
): BBox | null {
  const geom = obj.geometry;
  switch (geom.kind) {
    case 'run': {
      const b = emptyBBox();
      for (const poly of flattenBezierPath(geom.path, 0.35)) {
        for (const pt of poly) includePt(b, pt);
      }
      if (!isValidBBox(b)) return null;
      return expandBBox(b, Math.max(0.5, geom.width_mm * 0.5));
    }
    case 'satin': {
      const b = emptyBBox();
      for (const poly of flattenBezierPath(geom.rail.left, 0.35)) {
        for (const pt of poly) includePt(b, pt);
      }
      for (const poly of flattenBezierPath(geom.rail.right, 0.35)) {
        for (const pt of poly) includePt(b, pt);
      }
      return isValidBBox(b) ? b : null;
    }
    case 'fill': {
      const b = emptyBBox();
      for (const poly of flattenBezierPath(geom.outer, 0.35)) {
        for (const pt of poly) includePt(b, pt);
      }
      return isValidBBox(b) ? b : null;
    }
    case 'raw_stitches': {
      const b = emptyBBox();
      for (const pt of geom.points) includePt(b, pt);
      return isValidBBox(b) ? b : null;
    }
    case 'text': {
      if (objIndex >= 0) {
        const compiled = boundsFromCompiledObject(plan, objIndex);
        if (compiled) return compiled;
      }
      const n = Math.max(1, [...geom.text].length);
      const w = n * (geom.height_mm * 0.68 + geom.letter_spacing_mm);
      const hw = w * 0.55;
      const hh = geom.height_mm * 0.75;
      return {
        min_x: geom.origin.x - hw,
        min_y: geom.origin.y - hh,
        max_x: geom.origin.x + hw,
        max_y: geom.origin.y + hh,
      };
    }
    case 'motif': {
      if (objIndex >= 0) {
        const compiled = boundsFromCompiledObject(plan, objIndex);
        if (compiled) return compiled;
      }
      const r = 14.0 * Math.max(0.1, Math.abs(geom.scale));
      return {
        min_x: geom.origin.x - r,
        min_y: geom.origin.y - r,
        max_x: geom.origin.x + r,
        max_y: geom.origin.y + r,
      };
    }
  }
}

function pointInPolygon(p: Point, ring: Point[]): boolean {
  let inside = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const xi = ring[i].x;
    const yi = ring[i].y;
    const xj = ring[j].x;
    const yj = ring[j].y;
    const intersect = yi > p.y !== yj > p.y && p.x < ((xj - xi) * (p.y - yi)) / (yj - yi + 1e-12) + xi;
    if (intersect) inside = !inside;
  }
  return inside;
}

function minDistSqToPolyline(p: Point, pts: Point[]): number {
  let best = Infinity;
  for (let i = 1; i < pts.length; i++) {
    const d = pointToSegmentDistSq(p, pts[i - 1], pts[i]);
    if (d < best) best = d;
  }
  if (pts.length === 1) {
    best = distSq(p, pts[0]);
  }
  return best;
}

function hitTestSatinRail(rail: SatinRail, p: Point, tolMm: number): boolean {
  const leftPolys = flattenBezierPath(rail.left, 0.4);
  const rightPolys = flattenBezierPath(rail.right, 0.4);
  const tolSq = tolMm * tolMm;

  for (const poly of leftPolys) {
    if (minDistSqToPolyline(p, poly) <= tolSq) return true;
  }
  for (const poly of rightPolys) {
    if (minDistSqToPolyline(p, poly) <= tolSq) return true;
  }

  // Build closed ribbon polygon (left forward + right reversed) to test interior clicks.
  const left = leftPolys[0];
  const right = rightPolys[0];
  if (left && right && left.length >= 2 && right.length >= 2) {
    const ribbon: Point[] = [...left];
    for (let i = right.length - 1; i >= 0; i--) {
      ribbon.push(right[i]);
    }
    if (pointInPolygon(p, ribbon)) return true;
  }
  return false;
}

/**
 * Hit-test visible objects in reverse z-order (topmost object first) against exact
 * flattened contours, satin ribbons, stitch polylines, and compiled bounding boxes.
 */
export function hitTestDocumentObject(
  doc: TambourDocument,
  worldPt: Point,
  toleranceMm = 3.0,
  plan: CompiledPlan | null = null,
): string | null {
  const tol = Math.max(0.5, toleranceMm);
  const tolSq = tol * tol;

  for (let i = doc.objects.length - 1; i >= 0; i--) {
    const obj = doc.objects[i];
    if (!obj.visible) continue;

    const bounds = computeObjectBounds(obj, plan, i);
    if (!bounds || !pointInBBox(worldPt, bounds, tol)) continue;

    const geom = obj.geometry;
    switch (geom.kind) {
      case 'fill': {
        const outerPolys = flattenBezierPath(geom.outer, 0.35);
        let hit = false;
        for (const poly of outerPolys) {
          if (pointInPolygon(worldPt, poly) || minDistSqToPolyline(worldPt, poly) <= tolSq) {
            hit = true;
            break;
          }
        }
        if (hit && geom.holes.length > 0) {
          for (const hole of geom.holes) {
            const holePolys = flattenBezierPath(hole, 0.35);
            for (const hp of holePolys) {
              if (pointInPolygon(worldPt, hp) && minDistSqToPolyline(worldPt, hp) > tolSq) {
                hit = false;
                break;
              }
            }
            if (!hit) break;
          }
        }
        if (hit) return obj.id;
        break;
      }

      case 'satin': {
        if (hitTestSatinRail(geom.rail, worldPt, tol)) {
          return obj.id;
        }
        break;
      }

      case 'run': {
        const effTol = Math.max(tol, geom.width_mm * 0.5 + 1.0);
        const effTolSq = effTol * effTol;
        for (const poly of flattenBezierPath(geom.path, 0.35)) {
          if (minDistSqToPolyline(worldPt, poly) <= effTolSq) {
            return obj.id;
          }
        }
        break;
      }

      case 'raw_stitches': {
        if (minDistSqToPolyline(worldPt, geom.points) <= tolSq) {
          return obj.id;
        }
        break;
      }

      case 'text':
      case 'motif': {
        // Already checked tight compiled or analytic bounding box above.
        return obj.id;
      }
    }
  }

  return null;
}

/**
 * Draw selection bounding box, resize handles, Bézier anchors/handles, satin rails & rungs,
 * and live tool draft previews (polyline, satin rails, fill angle indicator).
 */
export function drawEditorOverlays(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  camera: ViewportCamera,
  doc: TambourDocument,
  plan: CompiledPlan,
  overlay: ToolOverlayState,
): void {
  const s = camera.pxPerMm;
  const originX = cssW * 0.5 - camera.centerX * s;
  const originY = cssH * 0.5 + camera.centerY * s;

  const toScreen = (pt: Point): Point => ({
    x: originX + pt.x * s,
    y: originY - pt.y * s,
  });

  // 1. Selected object box & node handles
  if (overlay.selectedObjectId) {
    const idx = doc.objects.findIndex((o) => o.id === overlay.selectedObjectId);
    if (idx >= 0) {
      const obj = doc.objects[idx];
      drawSelectedObjectOverlay(ctx, obj, idx, plan, toScreen, overlay.showNodes);
    }
  }

  // 2. Live draft polyline (Run / Fill tool)
  if (overlay.draftPolyline.length > 0) {
    drawDraftPolyline(ctx, overlay.draftPolyline, toScreen);
  }

  // 3. Live draft satin left & right rails
  if (overlay.draftSatinLeft.length > 0 || overlay.draftSatinRight.length > 0) {
    drawDraftSatinRails(ctx, overlay.draftSatinLeft, overlay.draftSatinRight, toScreen);
  }

  // 4. Live fill stitch-angle line preview
  if (overlay.angleLinePreview) {
    drawAngleLinePreview(ctx, overlay.angleLinePreview.from, overlay.angleLinePreview.to, toScreen);
  }
}

function drawSelectedObjectOverlay(
  ctx: CanvasRenderingContext2D,
  obj: StitchObject,
  objIdx: number,
  plan: CompiledPlan,
  toScreen: (p: Point) => Point,
  showNodes: boolean,
): void {
  const bounds = computeObjectBounds(obj, plan, objIdx);
  ctx.save();

  if (bounds) {
    const tl = toScreen({ x: bounds.min_x, y: bounds.max_y });
    const br = toScreen({ x: bounds.max_x, y: bounds.min_y });
    const pad = 5;
    const x = tl.x - pad;
    const y = tl.y - pad;
    const w = Math.max(8, br.x - tl.x + pad * 2);
    const h = Math.max(8, br.y - tl.y + pad * 2);

    // High-contrast dark halo + crisp dashed brass bounding box
    ctx.strokeStyle = 'rgba(20, 22, 27, 0.72)';
    ctx.lineWidth = 3;
    ctx.strokeRect(x, y, w, h);

    ctx.strokeStyle = '#D49B42';
    ctx.lineWidth = 1.4;
    ctx.setLineDash([5, 3]);
    ctx.strokeRect(x, y, w, h);
    ctx.setLineDash([]);

    // 8 crisp corner & edge handles
    const handles: Array<[number, number]> = [
      [x, y],
      [x + w * 0.5, y],
      [x + w, y],
      [x + w, y + h * 0.5],
      [x + w, y + h],
      [x + w * 0.5, y + h],
      [x, y + h],
      [x, y + h * 0.5],
    ];
    for (const [hx, hy] of handles) {
      ctx.fillStyle = '#FBF8F1';
      ctx.fillRect(hx - 3.5, hy - 3.5, 7, 7);
      ctx.strokeStyle = '#1B1E23';
      ctx.lineWidth = 1.25;
      ctx.strokeRect(hx - 3.5, hy - 3.5, 7, 7);
    }

    // Subtle object name & size tag above selection box
    const widthMm = (bounds.max_x - bounds.min_x).toFixed(1);
    const heightMm = (bounds.max_y - bounds.min_y).toFixed(1);
    const tag = `${obj.name} · ${widthMm}×${heightMm} mm`;
    ctx.font = '600 10px "IBM Plex Mono", ui-monospace, monospace';
    const tw = ctx.measureText(tag).width;
    const tx = x;
    const ty = y - 22;
    ctx.fillStyle = 'rgba(27, 30, 35, 0.90)';
    ctx.beginPath();
    ctx.roundRect(tx, ty, tw + 12, 18, 4);
    ctx.fill();
    ctx.strokeStyle = '#D49B42';
    ctx.lineWidth = 1;
    ctx.stroke();
    ctx.fillStyle = '#F5F0E6';
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.fillText(tag, tx + 6, ty + 9.5);

    // Subtle stitch-angle arrow indicator inside selected fill object
    if (obj.geometry.kind === 'fill') {
      const cx = (tl.x + br.x) * 0.5;
      const cy = (tl.y + br.y) * 0.5;
      const rad = (obj.params.angle_deg * Math.PI) / 180;
      const arm = Math.max(14, Math.min(32, Math.min(w, h) * 0.25));
      const dx = Math.cos(rad) * arm;
      const dy = -Math.sin(rad) * arm;

      ctx.strokeStyle = 'rgba(27, 30, 35, 0.72)';
      ctx.lineWidth = 3.2;
      ctx.beginPath();
      ctx.moveTo(cx - dx, cy - dy);
      ctx.lineTo(cx + dx, cy + dy);
      ctx.stroke();

      ctx.strokeStyle = '#F5F0E6';
      ctx.lineWidth = 1.4;
      ctx.beginPath();
      ctx.moveTo(cx - dx, cy - dy);
      ctx.lineTo(cx + dx, cy + dy);
      ctx.stroke();
    }
  }

  if (showNodes) {
    const geom = obj.geometry;
    if (geom.kind === 'run') {
      drawBezierPathNodes(ctx, geom.path, toScreen, '#D49B42', false);
    } else if (geom.kind === 'fill') {
      drawBezierPathNodes(ctx, geom.outer, toScreen, '#D49B42', false);
      for (const hole of geom.holes) {
        drawBezierPathNodes(ctx, hole, toScreen, '#E06C58', true);
      }
    } else if (geom.kind === 'satin') {
      drawBezierPathNodes(ctx, geom.rail.left, toScreen, '#D49B42', false);
      drawBezierPathNodes(ctx, geom.rail.right, toScreen, '#38BDF8', false);
      drawSatinRungs(ctx, geom.rail, toScreen);
    }
  }

  ctx.restore();
}

function drawBezierPathNodes(
  ctx: CanvasRenderingContext2D,
  path: BezierPath,
  toScreen: (p: Point) => Point,
  strokeColor: string,
  dashed: boolean,
): void {
  // Trace flattened curve outline
  const polys = flattenBezierPath(path, 0.25);
  ctx.save();
  ctx.strokeStyle = 'rgba(20, 22, 27, 0.65)';
  ctx.lineWidth = 2.8;
  for (const poly of polys) {
    if (poly.length < 2) continue;
    ctx.beginPath();
    const s0 = toScreen(poly[0]);
    ctx.moveTo(s0.x, s0.y);
    for (let i = 1; i < poly.length; i++) {
      const sp = toScreen(poly[i]);
      ctx.lineTo(sp.x, sp.y);
    }
    ctx.stroke();
  }

  ctx.strokeStyle = strokeColor;
  ctx.lineWidth = 1.4;
  if (dashed) ctx.setLineDash([4, 3]);
  for (const poly of polys) {
    if (poly.length < 2) continue;
    ctx.beginPath();
    const s0 = toScreen(poly[0]);
    ctx.moveTo(s0.x, s0.y);
    for (let i = 1; i < poly.length; i++) {
      const sp = toScreen(poly[i]);
      ctx.lineTo(sp.x, sp.y);
    }
    ctx.stroke();
  }
  ctx.setLineDash([]);

  // Draw Bézier control handles & anchor nodes
  let cursor: Point = { x: 0, y: 0 };
  const anchors: Point[] = [];
  const controls: Array<{ anchor: Point; ctrl: Point }> = [];

  for (const seg of path.segments) {
    switch (seg.type) {
      case 'move_to':
      case 'line_to':
        anchors.push(seg.to);
        cursor = seg.to;
        break;
      case 'quad_to':
        controls.push({ anchor: cursor, ctrl: seg.ctrl });
        controls.push({ anchor: seg.to, ctrl: seg.ctrl });
        anchors.push(seg.to);
        cursor = seg.to;
        break;
      case 'cubic_to':
        controls.push({ anchor: cursor, ctrl: seg.ctrl1 });
        controls.push({ anchor: seg.to, ctrl: seg.ctrl2 });
        anchors.push(seg.to);
        cursor = seg.to;
        break;
      case 'close':
        break;
    }
  }

  // Control tangent arms & diamond handles
  ctx.strokeStyle = 'rgba(245, 240, 230, 0.72)';
  ctx.lineWidth = 1;
  for (const { anchor, ctrl } of controls) {
    const sa = toScreen(anchor);
    const sc = toScreen(ctrl);
    ctx.beginPath();
    ctx.moveTo(sa.x, sa.y);
    ctx.lineTo(sc.x, sc.y);
    ctx.stroke();

    ctx.fillStyle = '#D49B42';
    ctx.strokeStyle = '#1B1E23';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(sc.x, sc.y - 4);
    ctx.lineTo(sc.x + 4, sc.y);
    ctx.lineTo(sc.x, sc.y + 4);
    ctx.lineTo(sc.x - 4, sc.y);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
  }

  // Anchor nodes (crisp ivory circles with dark ink outline)
  for (const pt of anchors) {
    const sp = toScreen(pt);
    ctx.beginPath();
    ctx.arc(sp.x, sp.y, 4.2, 0, Math.PI * 2);
    ctx.fillStyle = '#FBF8F1';
    ctx.fill();
    ctx.strokeStyle = '#1B1E23';
    ctx.lineWidth = 1.5;
    ctx.stroke();
  }

  ctx.restore();
}

function drawSatinRungs(
  ctx: CanvasRenderingContext2D,
  rail: SatinRail,
  toScreen: (p: Point) => Point,
): void {
  if (rail.rungs.length === 0) return;
  ctx.save();
  for (const rung of rail.rungs) {
    const sl = toScreen(rung.left);
    const sr = toScreen(rung.right);

    ctx.strokeStyle = 'rgba(20, 22, 27, 0.75)';
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.moveTo(sl.x, sl.y);
    ctx.lineTo(sr.x, sr.y);
    ctx.stroke();

    ctx.strokeStyle = '#E8C478';
    ctx.lineWidth = 1.4;
    ctx.setLineDash([4, 3]);
    ctx.beginPath();
    ctx.moveTo(sl.x, sl.y);
    ctx.lineTo(sr.x, sr.y);
    ctx.stroke();
    ctx.setLineDash([]);

    // Midpoint rung handle dot
    const mx = (sl.x + sr.x) * 0.5;
    const my = (sl.y + sr.y) * 0.5;
    ctx.beginPath();
    ctx.arc(mx, my, 3.2, 0, Math.PI * 2);
    ctx.fillStyle = '#D49B42';
    ctx.fill();
    ctx.strokeStyle = '#1B1E23';
    ctx.lineWidth = 1.1;
    ctx.stroke();
  }
  ctx.restore();
}

function drawDraftPolyline(
  ctx: CanvasRenderingContext2D,
  pts: Point[],
  toScreen: (p: Point) => Point,
): void {
  ctx.save();
  let totalMm = 0;

  if (pts.length >= 2) {
    ctx.beginPath();
    const s0 = toScreen(pts[0]);
    ctx.moveTo(s0.x, s0.y);
    for (let i = 1; i < pts.length; i++) {
      totalMm += Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y);
      const sp = toScreen(pts[i]);
      ctx.lineTo(sp.x, sp.y);
    }
    ctx.strokeStyle = 'rgba(20, 22, 27, 0.72)';
    ctx.lineWidth = 3.5;
    ctx.stroke();

    ctx.strokeStyle = '#D49B42';
    ctx.lineWidth = 1.8;
    ctx.setLineDash([6, 4]);
    ctx.stroke();
    ctx.setLineDash([]);
  }

  for (let i = 0; i < pts.length; i++) {
    const sp = toScreen(pts[i]);
    ctx.beginPath();
    ctx.arc(sp.x, sp.y, i === 0 ? 5 : 4, 0, Math.PI * 2);
    ctx.fillStyle = i === 0 ? '#D49B42' : '#FBF8F1';
    ctx.fill();
    ctx.strokeStyle = '#1B1E23';
    ctx.lineWidth = 1.5;
    ctx.stroke();
  }

  if (pts.length >= 2) {
    const last = toScreen(pts[pts.length - 1]);
    const lbl = `${totalMm.toFixed(1)} mm (${pts.length} pts)`;
    ctx.font = '600 10px "IBM Plex Mono", ui-monospace, monospace';
    const tw = ctx.measureText(lbl).width;
    ctx.fillStyle = 'rgba(27, 30, 35, 0.90)';
    ctx.beginPath();
    ctx.roundRect(last.x + 10, last.y - 22, tw + 12, 18, 4);
    ctx.fill();
    ctx.strokeStyle = '#D49B42';
    ctx.lineWidth = 1;
    ctx.stroke();
    ctx.fillStyle = '#F5F0E6';
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.fillText(lbl, last.x + 16, last.y - 12.5);
  }

  ctx.restore();
}

function drawDraftSatinRails(
  ctx: CanvasRenderingContext2D,
  left: Point[],
  right: Point[],
  toScreen: (p: Point) => Point,
): void {
  ctx.save();

  const drawRail = (pts: Point[], color: string): void => {
    if (pts.length >= 2) {
      ctx.beginPath();
      const s0 = toScreen(pts[0]);
      ctx.moveTo(s0.x, s0.y);
      for (let i = 1; i < pts.length; i++) {
        const sp = toScreen(pts[i]);
        ctx.lineTo(sp.x, sp.y);
      }
      ctx.strokeStyle = 'rgba(20, 22, 27, 0.72)';
      ctx.lineWidth = 3.5;
      ctx.stroke();

      ctx.strokeStyle = color;
      ctx.lineWidth = 1.9;
      ctx.stroke();
    }
    for (const pt of pts) {
      const sp = toScreen(pt);
      ctx.beginPath();
      ctx.arc(sp.x, sp.y, 4.2, 0, Math.PI * 2);
      ctx.fillStyle = color;
      ctx.fill();
      ctx.strokeStyle = '#1B1E23';
      ctx.lineWidth = 1.4;
      ctx.stroke();
    }
  };

  // Live preview cross-rungs pairing left and right rail vertices
  const pairs = Math.min(left.length, right.length);
  if (pairs > 0) {
    ctx.strokeStyle = 'rgba(245, 240, 230, 0.72)';
    ctx.lineWidth = 1.25;
    ctx.setLineDash([4, 3]);
    ctx.beginPath();
    for (let i = 0; i < pairs; i++) {
      const sl = toScreen(left[i]);
      const sr = toScreen(right[i]);
      ctx.moveTo(sl.x, sl.y);
      ctx.lineTo(sr.x, sr.y);
    }
    ctx.stroke();
    ctx.setLineDash([]);
  }

  drawRail(left, '#D49B42');
  drawRail(right, '#38BDF8');
  ctx.restore();
}

function drawAngleLinePreview(
  ctx: CanvasRenderingContext2D,
  from: Point,
  to: Point,
  toScreen: (p: Point) => Point,
): void {
  const sf = toScreen(from);
  const st = toScreen(to);
  const dxWorld = to.x - from.x;
  const dyWorld = to.y - from.y;
  const degRaw = (Math.atan2(dyWorld, dxWorld) * 180) / Math.PI;
  const degNorm = ((Math.round(degRaw) % 360) + 360) % 360;

  ctx.save();
  ctx.strokeStyle = 'rgba(20, 22, 27, 0.8)';
  ctx.lineWidth = 4;
  ctx.beginPath();
  ctx.moveTo(sf.x, sf.y);
  ctx.lineTo(st.x, st.y);
  ctx.stroke();

  ctx.strokeStyle = '#D49B42';
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(sf.x, sf.y);
  ctx.lineTo(st.x, st.y);
  ctx.stroke();

  // Arrowhead at destination
  const screenAngle = Math.atan2(st.y - sf.y, st.x - sf.x);
  ctx.fillStyle = '#D49B42';
  ctx.beginPath();
  ctx.moveTo(st.x, st.y);
  ctx.lineTo(st.x - 10 * Math.cos(screenAngle - 0.38), st.y - 10 * Math.sin(screenAngle - 0.38));
  ctx.lineTo(st.x - 10 * Math.cos(screenAngle + 0.38), st.y - 10 * Math.sin(screenAngle + 0.38));
  ctx.closePath();
  ctx.fill();

  // Degree readout badge at midpoint
  const mx = (sf.x + st.x) * 0.5;
  const my = (sf.y + st.y) * 0.5 - 14;
  const lbl = `${degNorm}°`;
  ctx.font = '600 11px "IBM Plex Mono", ui-monospace, monospace';
  const tw = ctx.measureText(lbl).width;
  ctx.fillStyle = 'rgba(27, 30, 35, 0.94)';
  ctx.beginPath();
  ctx.roundRect(mx - tw * 0.5 - 6, my - 9, tw + 12, 18, 4);
  ctx.fill();
  ctx.strokeStyle = '#D49B42';
  ctx.lineWidth = 1.2;
  ctx.stroke();
  ctx.fillStyle = '#F5F0E6';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(lbl, mx, my + 0.5);

  ctx.restore();
}
