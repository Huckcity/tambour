import type { FabricType, HoopShape, HoopSpec, HoopTile, ViewportCamera } from '../types';
import { createWorldFabricPattern, getFabricVisualSpec } from './fabricTexture';

export interface HoopRingMetrics {
  innerRingMm: number;
  gapMm: number;
  outerRingMm: number;
  totalBorderMm: number;
}

export function computeHoopRingMetrics(hoop: HoopSpec): HoopRingMetrics {
  const minSpan = Math.min(Math.max(20, hoop.width_mm), Math.max(20, hoop.height_mm));
  const innerRingMm = Math.max(2.8, Math.min(5.2, minSpan * 0.032));
  const gapMm = 0.5;
  const outerRingMm = innerRingMm * 1.18;
  return {
    innerRingMm,
    gapMm,
    outerRingMm,
    totalBorderMm: innerRingMm + gapMm + outerRingMm,
  };
}

export function traceHoopPath(
  ctx: CanvasRenderingContext2D,
  cx: number,
  cy: number,
  halfW: number,
  halfH: number,
  cornerR: number,
  shape: HoopShape,
): void {
  ctx.beginPath();
  if (shape === 'round') {
    const r = Math.max(1, Math.min(halfW, halfH));
    ctx.arc(cx, cy, r, 0, Math.PI * 2);
    ctx.closePath();
    return;
  }
  if (shape === 'oval') {
    ctx.ellipse(cx, cy, Math.max(1, halfW), Math.max(1, halfH), 0, 0, Math.PI * 2);
    ctx.closePath();
    return;
  }

  const x = cx - halfW;
  const y = cy - halfH;
  const w = halfW * 2;
  const h = halfH * 2;
  const r =
    shape === 'rectangle' ? 0 : Math.max(0, Math.min(cornerR, halfW, halfH));

  if (r <= 0.05) {
    ctx.rect(x, y, w, h);
  } else {
    ctx.moveTo(x + r, y);
    ctx.lineTo(x + w - r, y);
    ctx.quadraticCurveTo(x + w, y, x + w, y + r);
    ctx.lineTo(x + w, y + h - r);
    ctx.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
    ctx.lineTo(x + r, y + h);
    ctx.quadraticCurveTo(x, y + h, x, y + h - r);
    ctx.lineTo(x, y + r);
    ctx.quadraticCurveTo(x, y, x + r, y);
    ctx.closePath();
  }
}

/**
 * Layer 1: Grounded charcoal atelier table, hoop cast shadow, stretched procedural fabric,
 * and recessed inner hoop-wall shadow.
 */
export function drawStudioBackdropAndFabric(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  camera: ViewportCamera,
  hoop: HoopSpec,
  fabric: FabricType,
  showHoop: boolean,
): void {
  const originX = cssW * 0.5 - camera.centerX * camera.pxPerMm;
  const originY = cssH * 0.5 + camera.centerY * camera.pxPerMm;
  const s = camera.pxPerMm;
  const spec = getFabricVisualSpec(fabric);

  if (!showHoop) {
    const pattern = createWorldFabricPattern(ctx, fabric, originX, originY, s);
    ctx.fillStyle = pattern ?? spec.bgHex;
    ctx.fillRect(0, 0, cssW, cssH);

    // Gentle top-left studio lamp falloff
    const lamp = ctx.createRadialGradient(
      cssW * 0.35,
      cssH * 0.28,
      20,
      cssW * 0.5,
      cssH * 0.5,
      Math.hypot(cssW, cssH) * 0.72,
    );
    lamp.addColorStop(0, 'rgba(255, 252, 244, 0.05)');
    lamp.addColorStop(1, 'rgba(12, 14, 18, 0.14)');
    ctx.fillStyle = lamp;
    ctx.fillRect(0, 0, cssW, cssH);
    return;
  }

  // Grounded charcoal atelier worktable (#1B1E23) with gentle directional lamp vignette.
  const tableGrad = ctx.createRadialGradient(
    cssW * 0.34,
    cssH * 0.24,
    30,
    cssW * 0.52,
    cssH * 0.52,
    Math.hypot(cssW, cssH) * 0.75,
  );
  tableGrad.addColorStop(0, '#252A33');
  tableGrad.addColorStop(0.55, '#1B1E23');
  tableGrad.addColorStop(1, '#14171B');
  ctx.fillStyle = tableGrad;
  ctx.fillRect(0, 0, cssW, cssH);

  const halfW = hoop.width_mm * 0.5 * s;
  const halfH = hoop.height_mm * 0.5 * s;
  const cornerR = hoop.corner_radius_mm * s;
  const ring = computeHoopRingMetrics(hoop);
  const outerPad = ring.totalBorderMm * s;

  // Cast shadow of the whole tambour hoop onto the charcoal worktable.
  ctx.save();
  ctx.shadowColor = 'rgba(0, 0, 0, 0.58)';
  ctx.shadowBlur = Math.max(10, Math.min(44, 6.5 * s));
  ctx.shadowOffsetX = Math.max(2, Math.min(18, 2.2 * s));
  ctx.shadowOffsetY = Math.max(3, Math.min(24, 3.2 * s));
  ctx.fillStyle = '#14171B';
  traceHoopPath(
    ctx,
    originX,
    originY,
    halfW + outerPad,
    halfH + outerPad,
    cornerR + outerPad,
    hoop.shape,
  );
  ctx.fill();
  ctx.restore();

  // Stretched fabric inside the inner hoop ring.
  ctx.save();
  traceHoopPath(ctx, originX, originY, halfW + 0.5, halfH + 0.5, cornerR, hoop.shape);
  ctx.clip();

  const pattern = createWorldFabricPattern(ctx, fabric, originX, originY, s);
  ctx.fillStyle = pattern ?? spec.bgHex;
  ctx.fillRect(
    originX - halfW - 2,
    originY - halfH - 2,
    halfW * 2 + 4,
    halfH * 2 + 4,
  );

  // Studio lamp light gradient across taut stretched cloth.
  const clothLamp = ctx.createRadialGradient(
    originX - halfW * 0.35,
    originY - halfH * 0.38,
    Math.max(8, Math.min(halfW, halfH) * 0.15),
    originX + halfW * 0.1,
    originY + halfH * 0.1,
    Math.hypot(halfW, halfH) * 1.25,
  );
  if (spec.isDark) {
    clothLamp.addColorStop(0, 'rgba(255, 250, 240, 0.08)');
    clothLamp.addColorStop(0.65, 'rgba(0, 0, 0, 0)');
    clothLamp.addColorStop(1, 'rgba(0, 0, 0, 0.24)');
  } else {
    clothLamp.addColorStop(0, 'rgba(255, 253, 247, 0.16)');
    clothLamp.addColorStop(0.65, 'rgba(0, 0, 0, 0)');
    clothLamp.addColorStop(1, 'rgba(42, 34, 24, 0.13)');
  }
  ctx.fillStyle = clothLamp;
  ctx.fillRect(originX - halfW - 2, originY - halfH - 2, halfW * 2 + 4, halfH * 2 + 4);

  // Recessed inner lip shadow cast by the raised wooden inner ring onto the stretched fabric.
  ctx.save();
  ctx.strokeStyle = spec.isDark ? 'rgba(0, 0, 0, 0.45)' : 'rgba(54, 41, 24, 0.26)';
  ctx.lineWidth = Math.max(3, Math.min(18, 2.4 * s));
  ctx.shadowColor = spec.isDark ? 'rgba(0, 0, 0, 0.65)' : 'rgba(48, 36, 20, 0.34)';
  ctx.shadowBlur = Math.max(6, Math.min(28, 4.2 * s));
  ctx.shadowOffsetX = Math.max(1.5, Math.min(10, 1.3 * s));
  ctx.shadowOffsetY = Math.max(2, Math.min(14, 1.9 * s));
  traceHoopPath(
    ctx,
    originX,
    originY,
    halfW + ctx.lineWidth * 0.45,
    halfH + ctx.lineWidth * 0.45,
    cornerR + ctx.lineWidth * 0.35,
    hoop.shape,
  );
  ctx.stroke();
  ctx.restore();

  ctx.restore();
}

/**
 * Layer 2: Adaptive 10 mm stitcher's chalk grid & warm brass (0, 0) center crosshairs.
 */
export function drawChalkGrid(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  camera: ViewportCamera,
  hoop: HoopSpec,
  fabric: FabricType,
  showHoop: boolean,
): void {
  const s = camera.pxPerMm;
  const originX = cssW * 0.5 - camera.centerX * s;
  const originY = cssH * 0.5 + camera.centerY * s;
  const spec = getFabricVisualSpec(fabric);

  ctx.save();
  if (showHoop) {
    traceHoopPath(
      ctx,
      originX,
      originY,
      hoop.width_mm * 0.5 * s,
      hoop.height_mm * 0.5 * s,
      hoop.corner_radius_mm * s,
      hoop.shape,
    );
    ctx.clip();
  }

  const minWorldX = camera.centerX - (cssW * 0.5) / s;
  const maxWorldX = camera.centerX + (cssW * 0.5) / s;
  const minWorldY = camera.centerY - (cssH * 0.5) / s;
  const maxWorldY = camera.centerY + (cssH * 0.5) / s;

  const minorColor = spec.isDark ? 'rgba(245, 240, 230, 0.06)' : 'rgba(92, 76, 54, 0.075)';
  const tenMmColor = spec.isDark ? 'rgba(245, 240, 230, 0.11)' : 'rgba(92, 76, 54, 0.125)';
  const majorColor = spec.isDark ? 'rgba(212, 155, 66, 0.22)' : 'rgba(166, 110, 34, 0.20)';

  const drawGridLines = (stepMm: number, color: string, lineW: number): void => {
    const startX = Math.floor(minWorldX / stepMm) * stepMm;
    const endX = Math.ceil(maxWorldX / stepMm) * stepMm;
    const startY = Math.floor(minWorldY / stepMm) * stepMm;
    const endY = Math.ceil(maxWorldY / stepMm) * stepMm;

    ctx.beginPath();
    for (let x = startX; x <= endX; x += stepMm) {
      if (Math.abs(x) < 1e-6) continue;
      const sx = Math.round(originX + x * s) + 0.5;
      ctx.moveTo(sx, 0);
      ctx.lineTo(sx, cssH);
    }
    for (let y = startY; y <= endY; y += stepMm) {
      if (Math.abs(y) < 1e-6) continue;
      const sy = Math.round(originY - y * s) + 0.5;
      ctx.moveTo(0, sy);
      ctx.lineTo(cssW, sy);
    }
    ctx.strokeStyle = color;
    ctx.lineWidth = lineW;
    ctx.stroke();
  };

  // Subtle 1 mm sub-grid only when zoomed in close for precision node/stitch editing
  if (s >= 14) {
    drawGridLines(1, minorColor, 0.75);
  }
  // 10 mm stitcher's chalk grid
  if (s >= 1.1) {
    drawGridLines(10, tenMmColor, 1);
  }
  // 50 mm major chalk lines
  drawGridLines(50, majorColor, 1);

  // Subtle dashed brass center axis lines through hoop origin (0, 0)
  ctx.save();
  ctx.strokeStyle = spec.isDark ? 'rgba(212, 155, 66, 0.34)' : 'rgba(166, 110, 34, 0.30)';
  ctx.lineWidth = 1;
  ctx.setLineDash([4, 4]);
  const cx = Math.round(originX) + 0.5;
  const cy = Math.round(originY) + 0.5;
  ctx.beginPath();
  ctx.moveTo(cx, 0);
  ctx.lineTo(cx, cssH);
  ctx.moveTo(0, cy);
  ctx.lineTo(cssW, cy);
  ctx.stroke();
  ctx.restore();

  // Crisp brass center registration crosshair (+) at (0, 0)
  const crossPx = Math.max(6, Math.min(14, 2.2 * s));
  ctx.strokeStyle = spec.isDark ? 'rgba(212, 155, 66, 0.72)' : 'rgba(166, 110, 34, 0.65)';
  ctx.lineWidth = 1.25;
  ctx.beginPath();
  ctx.moveTo(originX - crossPx, originY);
  ctx.lineTo(originX + crossPx, originY);
  ctx.moveTo(originX, originY - crossPx);
  ctx.lineTo(originX, originY + crossPx);
  ctx.stroke();

  ctx.restore();
}

/**
 * Layer 4: Laminated bent-beechwood inner & outer hoop rings, dashed seam boundary,
 * and 12 o'clock machined brass tension screw & knurled thumb-nut.
 */
export function drawBeechwoodHoopAndClasp(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  camera: ViewportCamera,
  hoop: HoopSpec,
): void {
  const s = camera.pxPerMm;
  const originX = cssW * 0.5 - camera.centerX * s;
  const originY = cssH * 0.5 + camera.centerY * s;

  const halfW = hoop.width_mm * 0.5 * s;
  const halfH = hoop.height_mm * 0.5 * s;
  const cornerR = hoop.corner_radius_mm * s;
  const ring = computeHoopRingMetrics(hoop);

  const innerW = ring.innerRingMm * s;
  const gapW = ring.gapMm * s;
  const outerW = ring.outerRingMm * s;
  const totalPad = ring.totalBorderMm * s;

  ctx.save();

  // 1. Dark walnut clamping groove between inner & outer rings (fills full ring band base)
  const midTotal = totalPad * 0.5;
  traceHoopPath(
    ctx,
    originX,
    originY,
    halfW + midTotal,
    halfH + midTotal,
    cornerR + midTotal,
    hoop.shape,
  );
  ctx.strokeStyle = '#332314';
  ctx.lineWidth = totalPad + 0.6;
  ctx.stroke();

  // 2. Inner bent-beechwood ring with warm directional bevel gradient
  const innerMid = innerW * 0.5;
  const innerGrad = ctx.createLinearGradient(
    originX - halfW - totalPad,
    originY - halfH - totalPad,
    originX + halfW + totalPad,
    originY + halfH + totalPad,
  );
  innerGrad.addColorStop(0, '#E3C38F');
  innerGrad.addColorStop(0.35, '#CEAA74');
  innerGrad.addColorStop(0.72, '#B0854E');
  innerGrad.addColorStop(1, '#8A6335');

  traceHoopPath(
    ctx,
    originX,
    originY,
    halfW + innerMid,
    halfH + innerMid,
    cornerR + innerMid,
    hoop.shape,
  );
  ctx.strokeStyle = innerGrad;
  ctx.lineWidth = innerW;
  ctx.stroke();

  // Inner wood specular highlight & chamfer edge
  traceHoopPath(
    ctx,
    originX,
    originY,
    halfW + innerW * 0.28,
    halfH + innerW * 0.28,
    cornerR + innerW * 0.28,
    hoop.shape,
  );
  ctx.strokeStyle = 'rgba(255, 240, 210, 0.34)';
  ctx.lineWidth = Math.max(0.8, innerW * 0.18);
  ctx.stroke();

  // 3. Outer bent-beechwood ring with laminated veneer contours
  const outerOffset = innerW + gapW + outerW * 0.5;
  const outerGrad = ctx.createLinearGradient(
    originX - halfW - totalPad,
    originY - halfH - totalPad,
    originX + halfW + totalPad,
    originY + halfH + totalPad,
  );
  outerGrad.addColorStop(0, '#E9CB9A');
  outerGrad.addColorStop(0.32, '#D3AE78');
  outerGrad.addColorStop(0.68, '#B88D56');
  outerGrad.addColorStop(1, '#8F6738');

  traceHoopPath(
    ctx,
    originX,
    originY,
    halfW + outerOffset,
    halfH + outerOffset,
    cornerR + outerOffset,
    hoop.shape,
  );
  ctx.strokeStyle = outerGrad;
  ctx.lineWidth = outerW;
  ctx.stroke();

  // Subtle concentric laminated woodgrain arcs on outer ring
  if (outerW >= 4) {
    traceHoopPath(
      ctx,
      originX,
      originY,
      halfW + innerW + gapW + outerW * 0.34,
      halfH + innerW + gapW + outerW * 0.34,
      cornerR + innerW + gapW + outerW * 0.34,
      hoop.shape,
    );
    ctx.strokeStyle = 'rgba(98, 66, 32, 0.26)';
    ctx.lineWidth = Math.max(0.7, outerW * 0.12);
    ctx.stroke();

    traceHoopPath(
      ctx,
      originX,
      originY,
      halfW + innerW + gapW + outerW * 0.68,
      halfH + innerW + gapW + outerW * 0.68,
      cornerR + innerW + gapW + outerW * 0.68,
      hoop.shape,
    );
    ctx.strokeStyle = 'rgba(255, 241, 214, 0.28)';
    ctx.lineWidth = Math.max(0.7, outerW * 0.14);
    ctx.stroke();
  }

  // Crisp outer perimeter dark bevel rim
  traceHoopPath(
    ctx,
    originX,
    originY,
    halfW + totalPad,
    halfH + totalPad,
    cornerR + totalPad,
    hoop.shape,
  );
  ctx.strokeStyle = 'rgba(40, 26, 12, 0.55)';
  ctx.lineWidth = 1;
  ctx.stroke();

  // Signature Tambour running-stitch dashed seam just inside inner hoop edge
  traceHoopPath(ctx, originX, originY, halfW, halfH, cornerR, hoop.shape);
  ctx.strokeStyle = 'rgba(130, 88, 36, 0.55)';
  ctx.lineWidth = 1;
  ctx.setLineDash([4, 3]);
  ctx.stroke();
  ctx.setLineDash([]);

  // 4. Split notch at 12 o'clock on the outer wooden hoop ring for the tension screw
  const topOuterY = originY - halfH - innerW - gapW;
  const splitW = Math.max(2.2, 2.6 * s);
  ctx.fillStyle = '#191B20';
  ctx.fillRect(originX - splitW * 0.5, topOuterY - outerW - 0.5, splitW, outerW + 1);

  // 5. Machined Brass Tension Clasp & Knurled Thumb-Nut at 12 o'clock
  drawBrassClasp(ctx, originX, originY - halfH - totalPad, s);

  // 6. Subtle engraved hoop spec badge on bottom outer bevel
  if (s >= 1.5) {
    const labelY = originY + halfH + totalPad + 14;
    ctx.font = '500 10px "IBM Plex Mono", ui-monospace, monospace';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillStyle = 'rgba(180, 174, 162, 0.72)';
    ctx.fillText(
      `${Math.round(hoop.width_mm)} × ${Math.round(hoop.height_mm)} mm · ${hoop.brand}`,
      originX,
      labelY,
    );
  }

  ctx.restore();
}

function drawBrassClasp(
  ctx: CanvasRenderingContext2D,
  cx: number,
  ringTopY: number,
  s: number,
): void {
  const rodHalfLen = 9.5 * s;
  const rodHalfH = 1.35 * s;
  const lugW = 2.6 * s;
  const lugGap = 1.35 * s;
  const lugH = 5.4 * s;
  const claspY = ringTopY - 2.9 * s;
  const nutX0 = 4.9 * s;
  const nutW = 4.8 * s;
  const nutHalfH = 2.85 * s;

  const makeVertBrass = (top: number, bot: number): CanvasGradient => {
    const g = ctx.createLinearGradient(0, top, 0, bot);
    g.addColorStop(0, '#78541D');
    g.addColorStop(0.24, '#E8C574');
    g.addColorStop(0.42, '#FBE9B2');
    g.addColorStop(0.68, '#C6933A');
    g.addColorStop(1, '#5F3F12');
    return g;
  };

  const makeHorizBrass = (left: number, right: number): CanvasGradient => {
    const g = ctx.createLinearGradient(left, 0, right, 0);
    g.addColorStop(0, '#6B4817');
    g.addColorStop(0.32, '#F5DC93');
    g.addColorStop(0.65, '#C49037');
    g.addColorStop(1, '#583A10');
    return g;
  };

  ctx.save();
  // Soft drop shadow beneath hardware
  ctx.shadowColor = 'rgba(0, 0, 0, 0.5)';
  ctx.shadowBlur = Math.max(3, 1.4 * s);
  ctx.shadowOffsetX = Math.max(1, 0.6 * s);
  ctx.shadowOffsetY = Math.max(1.5, 0.9 * s);

  // Horizontal threaded brass bolt
  ctx.fillStyle = makeVertBrass(claspY - rodHalfH, claspY + rodHalfH);
  ctx.fillRect(cx - rodHalfLen, claspY - rodHalfH, rodHalfLen + nutX0 + 1, rodHalfH * 2);

  // Left bolt head cap
  const headW = 1.8 * s;
  const headHalfH = rodHalfH * 1.48;
  ctx.fillStyle = makeVertBrass(claspY - headHalfH, claspY + headHalfH);
  roundRectPath(
    ctx,
    cx - rodHalfLen - headW,
    claspY - headHalfH,
    headW + 0.5,
    headHalfH * 2,
    Math.max(1, 0.45 * s),
  );
  ctx.fill();

  // Left & right brass mounting lugs clamped onto the wooden hoop
  const lugTop = ringTopY - lugH + 1.0 * s;
  const leftLugX = cx - lugGap - lugW;
  const rightLugX = cx + lugGap;
  ctx.fillStyle = makeHorizBrass(leftLugX, leftLugX + lugW);
  roundRectPath(ctx, leftLugX, lugTop, lugW, lugH, Math.max(1, 0.4 * s));
  ctx.fill();
  ctx.fillStyle = makeHorizBrass(rightLugX, rightLugX + lugW);
  roundRectPath(ctx, rightLugX, lugTop, lugW, lugH, Math.max(1, 0.4 * s));
  ctx.fill();

  // Knurled brass thumb-nut on right
  ctx.fillStyle = makeVertBrass(claspY - nutHalfH, claspY + nutHalfH);
  roundRectPath(ctx, cx + nutX0, claspY - nutHalfH, nutW, nutHalfH * 2, Math.max(1.2, 0.55 * s));
  ctx.fill();

  ctx.restore();

  // Crisp screw threads & thumb-nut knurling micro-detail (no shadow)
  if (s >= 1.6) {
    ctx.save();
    ctx.strokeStyle = 'rgba(62, 40, 10, 0.46)';
    ctx.lineWidth = Math.max(0.7, 0.22 * s);
    const threadStep = Math.max(1.8, 0.72 * s);
    ctx.beginPath();
    for (let x = cx - rodHalfLen + threadStep; x < cx + nutX0 - 0.5; x += threadStep) {
      ctx.moveTo(x, claspY - rodHalfH + 0.5);
      ctx.lineTo(x + 0.35 * s, claspY + rodHalfH - 0.5);
    }
    ctx.stroke();

    // Knurling ribs on thumb nut
    const knurlStep = Math.max(2, 0.85 * s);
    ctx.strokeStyle = 'rgba(58, 36, 8, 0.42)';
    ctx.beginPath();
    for (let x = cx + nutX0 + knurlStep * 0.5; x < cx + nutX0 + nutW - 0.5; x += knurlStep) {
      ctx.moveTo(x, claspY - nutHalfH + 1);
      ctx.lineTo(x, claspY + nutHalfH - 1);
    }
    ctx.stroke();
    ctx.restore();
  }
}

function roundRectPath(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
): void {
  const rad = Math.min(r, w * 0.5, h * 0.5);
  ctx.beginPath();
  ctx.moveTo(x + rad, y);
  ctx.lineTo(x + w - rad, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + rad);
  ctx.lineTo(x + w, y + h - rad);
  ctx.quadraticCurveTo(x + w, y + h, x + w - rad, y + h);
  ctx.lineTo(x + rad, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - rad);
  ctx.lineTo(x, y + rad);
  ctx.quadraticCurveTo(x, y, x + rad, y);
  ctx.closePath();
}

const TILE_ACCENTS = [
  '#D49B42',
  '#38A3A5',
  '#D96B43',
  '#63A375',
  '#5C8CE0',
  '#C97AB4',
];

/**
 * Render Multi-Hoop Split tile boundaries, usable overlap boxes, badges, and
 * stitched (+) registration alignment crosshairs in world coordinates.
 */
export function drawMultiHoopTiles(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  camera: ViewportCamera,
  tiles: HoopTile[],
): void {
  if (tiles.length === 0) return;

  const s = camera.pxPerMm;
  const originX = cssW * 0.5 - camera.centerX * s;
  const originY = cssH * 0.5 + camera.centerY * s;

  // Compute horizontal stride between neighboring tiles so overlapping tiles never collide badges.
  let minColStrideMm = Infinity;
  for (let i = 0; i < tiles.length; i++) {
    for (let j = i + 1; j < tiles.length; j++) {
      if (tiles[i].row === tiles[j].row) {
        const dx = Math.abs(tiles[i].offset_x - tiles[j].offset_x);
        if (dx > 1 && dx < minColStrideMm) minColStrideMm = dx;
      }
    }
  }

  ctx.save();
  for (let i = 0; i < tiles.length; i++) {
    const tile = tiles[i];
    const color = TILE_ACCENTS[i % TILE_ACCENTS.length];
    const cx = originX + tile.offset_x * s;
    const cy = originY - tile.offset_y * s;
    const hw = tile.hoop.width_mm * 0.5 * s;
    const hh = tile.hoop.height_mm * 0.5 * s;
    const cr = tile.hoop.corner_radius_mm * s;

    // Translucent fill & dashed outer hoop footprint
    traceHoopPath(ctx, cx, cy, hw, hh, cr, tile.hoop.shape);
    ctx.fillStyle = `${color}14`;
    ctx.fill();
    ctx.strokeStyle = color;
    ctx.lineWidth = 2;
    ctx.setLineDash([7, 5]);
    ctx.stroke();

    // Inner usable sewing area (-4 mm margin each side)
    const marginPx = 4 * s;
    if (hw > marginPx + 4 && hh > marginPx + 4) {
      traceHoopPath(
        ctx,
        cx,
        cy,
        hw - marginPx,
        hh - marginPx,
        Math.max(0, cr - marginPx),
        tile.hoop.shape,
      );
      ctx.strokeStyle = `${color}88`;
      ctx.lineWidth = 1;
      ctx.setLineDash([3, 4]);
      ctx.stroke();
    }
    ctx.setLineDash([]);

    // Tile label pill badge centered near top of tile (sized to column stride so overlapping tiles never collide)
    const slotWidthPx = Number.isFinite(minColStrideMm)
      ? Math.min(hw * 2, minColStrideMm * s) - 10
      : hw * 2 - 12;
    const stCount = tile.plan.metrics.total_stitches;
    const compactSt =
      stCount >= 1000 ? `${(stCount / 1000).toFixed(1)}k` : String(stCount);
    const badgeText =
      slotWidthPx >= 195
        ? `${tile.label} · ${stCount.toLocaleString()} st`
        : slotWidthPx >= 115
          ? `H${tile.index + 1} (R${tile.row + 1}C${tile.col + 1}) · ${compactSt}`
          : `H${tile.index + 1} · ${compactSt}`;
    ctx.font = '600 10.5px "IBM Plex Mono", ui-monospace, monospace';
    const textW = ctx.measureText(badgeText).width;
    const bw = Math.min(Math.max(40, slotWidthPx), textW + 12);
    const bh = 19;
    const bx = cx - bw * 0.5;
    const by = cy - hh + 6;

    if (slotWidthPx >= 38) {
      ctx.fillStyle = 'rgba(27, 30, 35, 0.90)';
      roundRectPath(ctx, bx, by, bw, bh, 4);
      ctx.fill();
      ctx.strokeStyle = color;
      ctx.lineWidth = 1.2;
      ctx.stroke();

      ctx.save();
      ctx.beginPath();
      ctx.rect(bx + 2, by, bw - 4, bh);
      ctx.clip();
      ctx.fillStyle = '#F5F0E6';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(badgeText, bx + bw * 0.5, by + bh * 0.5 + 0.5);
      ctx.restore();
    }

    // Registration alignment crosses (+) at exact world positions
    const armPx = Math.max(6, 3.0 * s);
    for (const mark of tile.registration_marks) {
      const mx = originX + (tile.offset_x + mark.x) * s;
      const my = originY - (tile.offset_y + mark.y) * s;

      // Dark contrast halo for legibility over any fabric or thread
      ctx.strokeStyle = 'rgba(20, 22, 26, 0.85)';
      ctx.lineWidth = 3.5;
      ctx.beginPath();
      ctx.moveTo(mx - armPx, my);
      ctx.lineTo(mx + armPx, my);
      ctx.moveTo(mx, my - armPx);
      ctx.lineTo(mx, my + armPx);
      ctx.stroke();

      ctx.strokeStyle = '#F5F0E6';
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.moveTo(mx - armPx, my);
      ctx.lineTo(mx + armPx, my);
      ctx.moveTo(mx, my - armPx);
      ctx.lineTo(mx, my + armPx);
      ctx.stroke();

      ctx.beginPath();
      ctx.arc(mx, my, Math.max(3.5, armPx * 0.48), 0, Math.PI * 2);
      ctx.strokeStyle = color;
      ctx.lineWidth = 1.4;
      ctx.stroke();
    }
  }
  ctx.restore();
}

/**
 * Layer 7: Crisp top & left atelier millimeter rulers anchored to hoop origin (0, 0).
 */
export function drawMillimeterRulers(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  camera: ViewportCamera,
): void {
  const topH = 22;
  const leftW = 24;
  const s = camera.pxPerMm;
  const originX = cssW * 0.5 - camera.centerX * s;
  const originY = cssH * 0.5 + camera.centerY * s;

  // Choose clean major/minor tick steps in millimeters so labels stay readable.
  const targetPxPerMajor = 64;
  const rawStep = targetPxPerMajor / Math.max(0.2, s);
  const niceSteps = [1, 2, 5, 10, 20, 50, 100, 200];
  let majorMm = 50;
  for (const cand of niceSteps) {
    if (cand >= rawStep) {
      majorMm = cand;
      break;
    }
  }
  const minorDiv = majorMm >= 10 ? 5 : 2;
  const minorMm = majorMm / minorDiv;

  ctx.save();

  // Ruler backgrounds
  ctx.fillStyle = 'rgba(27, 30, 35, 0.94)';
  ctx.fillRect(0, 0, cssW, topH);
  ctx.fillRect(0, 0, leftW, cssH);

  // Hairline borders
  ctx.strokeStyle = '#3A404D';
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(leftW, topH + 0.5);
  ctx.lineTo(cssW, topH + 0.5);
  ctx.moveTo(leftW + 0.5, topH);
  ctx.lineTo(leftW + 0.5, cssH);
  ctx.stroke();

  ctx.font = '500 9.5px "IBM Plex Mono", ui-monospace, monospace';

  // Top horizontal ruler (World X)
  const minX = camera.centerX + (leftW - cssW * 0.5) / s;
  const maxX = camera.centerX + (cssW - cssW * 0.5) / s;
  const startMinorX = Math.floor(minX / minorMm) * minorMm;
  const endMinorX = Math.ceil(maxX / minorMm) * minorMm;

  ctx.save();
  ctx.beginPath();
  ctx.rect(leftW, 0, cssW - leftW, topH);
  ctx.clip();

  for (let wx = startMinorX; wx <= endMinorX + 1e-6; wx += minorMm) {
    const sx = Math.round(originX + wx * s) + 0.5;
    if (sx < leftW || sx > cssW) continue;
    const isMajor = Math.abs(wx / majorMm - Math.round(wx / majorMm)) < 1e-4;
    const isZero = Math.abs(wx) < 1e-4;
    const tickLen = isMajor ? 9 : 4.5;

    ctx.strokeStyle = isZero ? '#D49B42' : isMajor ? '#8E8A80' : '#4E5460';
    ctx.beginPath();
    ctx.moveTo(sx, topH);
    ctx.lineTo(sx, topH - tickLen);
    ctx.stroke();

    if (isMajor) {
      ctx.fillStyle = isZero ? '#D49B42' : '#B4AEA2';
      ctx.textAlign = 'left';
      ctx.textBaseline = 'top';
      ctx.fillText(String(Math.round(wx)), sx + 3, 2.5);
    }
  }
  ctx.restore();

  // Left vertical ruler (World Y, +Y up)
  const maxY = camera.centerY - (topH - cssH * 0.5) / s;
  const minY = camera.centerY - (cssH - cssH * 0.5) / s;
  const startMinorY = Math.floor(minY / minorMm) * minorMm;
  const endMinorY = Math.ceil(maxY / minorMm) * minorMm;

  ctx.save();
  ctx.beginPath();
  ctx.rect(0, topH, leftW, cssH - topH);
  ctx.clip();

  for (let wy = startMinorY; wy <= endMinorY + 1e-6; wy += minorMm) {
    const sy = Math.round(originY - wy * s) + 0.5;
    if (sy < topH || sy > cssH) continue;
    const isMajor = Math.abs(wy / majorMm - Math.round(wy / majorMm)) < 1e-4;
    const isZero = Math.abs(wy) < 1e-4;
    const tickLen = isMajor ? 9 : 4.5;

    ctx.strokeStyle = isZero ? '#D49B42' : isMajor ? '#8E8A80' : '#4E5460';
    ctx.beginPath();
    ctx.moveTo(leftW, sy);
    ctx.lineTo(leftW - tickLen, sy);
    ctx.stroke();

    if (isMajor) {
      ctx.save();
      ctx.translate(10, sy - 3);
      ctx.rotate(-Math.PI * 0.5);
      ctx.fillStyle = isZero ? '#D49B42' : '#B4AEA2';
      ctx.textAlign = 'left';
      ctx.textBaseline = 'middle';
      ctx.fillText(String(Math.round(wy)), 0, 0);
      ctx.restore();
    }
  }
  ctx.restore();

  // Top-left corner "mm" cap
  ctx.fillStyle = '#23272F';
  ctx.fillRect(0, 0, leftW, topH);
  ctx.strokeStyle = '#3A404D';
  ctx.strokeRect(0.5, 0.5, leftW, topH);
  ctx.fillStyle = '#D49B42';
  ctx.font = '600 9px "IBM Plex Mono", ui-monospace, monospace';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText('mm', leftW * 0.5, topH * 0.5 + 0.5);

  ctx.restore();
}
