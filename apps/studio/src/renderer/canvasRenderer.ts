import type {
  CanvasRendererApi,
  CompiledPlan,
  HoopSpec,
  Point,
  TambourDocument,
  ToolOverlayState,
  ViewMode,
  ViewportCamera,
} from '../types';
import {
  computeHoopRingMetrics,
  drawBeechwoodHoopAndClasp,
  drawChalkGrid,
  drawMillimeterRulers,
  drawMultiHoopTiles,
  drawStudioBackdropAndFabric,
} from './hoopFrame';
import { drawEditorOverlays, hitTestDocumentObject } from './overlays';
import { drawDensityLegend, drawNeedleSimulator, drawStitchesForMode } from './threadShader';

const MIN_PX_PER_MM = 0.4;
const MAX_PX_PER_MM = 80;

function clampZoom(pxPerMm: number): number {
  if (!Number.isFinite(pxPerMm)) return 4;
  return Math.max(MIN_PX_PER_MM, Math.min(MAX_PX_PER_MM, pxPerMm));
}

/**
 * Create the 60fps DPI-aware interactive photorealistic 3D physical thread atelier canvas renderer.
 */
export function createCanvasRenderer(canvas: HTMLCanvasElement): CanvasRendererApi {
  const ctx = canvas.getContext('2d', { alpha: false });
  if (!ctx) {
    throw new Error('Could not acquire 2D canvas rendering context for Tambour Studio.');
  }

  const camera: ViewportCamera = {
    centerX: 0,
    centerY: 2.5,
    pxPerMm: 4,
  };

  let cssWidth = Math.max(1, canvas.clientWidth || canvas.width || 720);
  let cssHeight = Math.max(1, canvas.clientHeight || canvas.height || 540);
  let dpr = typeof window !== 'undefined' ? Math.max(1, Math.min(3, window.devicePixelRatio || 1)) : 1;
  let lastPlan: CompiledPlan | null = null;
  let disposed = false;

  const syncBackingStore = (): void => {
    if (disposed) return;
    const rect = canvas.getBoundingClientRect();
    const nextW = Math.max(1, Math.round(rect.width || canvas.clientWidth || canvas.width || 720));
    const nextH = Math.max(1, Math.round(rect.height || canvas.clientHeight || canvas.height || 540));
    const nextDpr =
      typeof window !== 'undefined' ? Math.max(1, Math.min(3, window.devicePixelRatio || 1)) : 1;

    const targetPixelW = Math.max(1, Math.round(nextW * nextDpr));
    const targetPixelH = Math.max(1, Math.round(nextH * nextDpr));

    cssWidth = nextW;
    cssHeight = nextH;
    dpr = nextDpr;

    if (canvas.width !== targetPixelW || canvas.height !== targetPixelH) {
      canvas.width = targetPixelW;
      canvas.height = targetPixelH;
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  };

  let resizeObserver: ResizeObserver | null = null;
  if (typeof ResizeObserver !== 'undefined') {
    resizeObserver = new ResizeObserver(() => {
      syncBackingStore();
    });
    resizeObserver.observe(canvas);
  }
  syncBackingStore();

  const screenToWorld = (screenX: number, screenY: number): Point => ({
    x: camera.centerX + (screenX - cssWidth * 0.5) / camera.pxPerMm,
    y: camera.centerY - (screenY - cssHeight * 0.5) / camera.pxPerMm,
  });

  const worldToScreen = (pt: Point): Point => ({
    x: cssWidth * 0.5 + (pt.x - camera.centerX) * camera.pxPerMm,
    y: cssHeight * 0.5 - (pt.y - camera.centerY) * camera.pxPerMm,
  });

  const fitToHoop = (hoop: HoopSpec, paddingPx = 42): void => {
    syncBackingStore();
    const ring = computeHoopRingMetrics(hoop);
    // Include outer beechwood frame + top brass tension screw headroom + ruler margins
    const totalW = Math.max(20, hoop.width_mm) + ring.totalBorderMm * 2 + 12;
    const totalH = Math.max(20, hoop.height_mm) + ring.totalBorderMm * 2 + 22;
    const availW = Math.max(64, cssWidth - paddingPx * 2 - 24);
    const availH = Math.max(64, cssHeight - paddingPx * 2 - 22);

    camera.pxPerMm = clampZoom(Math.min(availW / totalW, availH / totalH));
    camera.centerX = 0;
    // Slight upward world shift gives the 12 o'clock brass clasp generous breathing room.
    camera.centerY = 3.0;
  };

  const setCamera = (next: Partial<ViewportCamera>): void => {
    if (typeof next.centerX === 'number' && Number.isFinite(next.centerX)) {
      camera.centerX = next.centerX;
    }
    if (typeof next.centerY === 'number' && Number.isFinite(next.centerY)) {
      camera.centerY = next.centerY;
    }
    if (typeof next.pxPerMm === 'number') {
      camera.pxPerMm = clampZoom(next.pxPerMm);
    }
  };

  const zoomAt = (screenX: number, screenY: number, factor: number): void => {
    if (!Number.isFinite(factor) || factor <= 0) return;
    const worldBefore = screenToWorld(screenX, screenY);
    camera.pxPerMm = clampZoom(camera.pxPerMm * factor);
    camera.centerX = worldBefore.x - (screenX - cssWidth * 0.5) / camera.pxPerMm;
    camera.centerY = worldBefore.y + (screenY - cssHeight * 0.5) / camera.pxPerMm;
  };

  const panBy = (dxPx: number, dyPx: number): void => {
    if (!Number.isFinite(dxPx) || !Number.isFinite(dyPx)) return;
    camera.centerX -= dxPx / camera.pxPerMm;
    camera.centerY += dyPx / camera.pxPerMm;
  };

  const render = (
    doc: TambourDocument,
    plan: CompiledPlan,
    mode: ViewMode,
    overlay: ToolOverlayState,
  ): void => {
    if (disposed) return;
    syncBackingStore();
    lastPlan = plan;

    const hoop = plan.hoop ?? doc.hoop;
    const fabric = plan.fabric ?? doc.fabric;

    // Layer 1: Atelier worktable + hoop outer drop shadow + stretched procedural woven fabric
    drawStudioBackdropAndFabric(ctx, cssWidth, cssHeight, camera, hoop, fabric, overlay.showHoop);

    // Layer 2: Adaptive 10 mm stitcher's chalk grid & warm brass center crosshair
    if (overlay.showGrid) {
      drawChalkGrid(ctx, cssWidth, cssHeight, camera, hoop, fabric, overlay.showHoop);
    }

    // Layer 3: Compiled physical 3D threads (or wireframe / density heatmap / jump routing)
    drawStitchesForMode(
      ctx,
      cssWidth,
      cssHeight,
      camera,
      plan,
      mode,
      overlay.simStitchLimit,
    );

    // Layer 4: Laminated bent-beechwood hoop rings + 12 o'clock brass tension screw clasp
    if (overlay.showHoop) {
      drawBeechwoodHoopAndClasp(ctx, cssWidth, cssHeight, camera, hoop);
    }

    // Layer 5: Multi-hoop split overlay tiles + stitched (+) registration alignment marks
    if (overlay.hoopTiles && overlay.hoopTiles.length > 0) {
      drawMultiHoopTiles(ctx, cssWidth, cssHeight, camera, overlay.hoopTiles);
    }

    // Layer 6: Interactive editor overlays (selection box, Bezier/satin nodes, draft previews)
    drawEditorOverlays(ctx, cssWidth, cssHeight, camera, doc, plan, overlay);

    // Layer 7: Live animated presser-foot, needle point, and trailing colored thread filament
    if (overlay.simStitchLimit !== null) {
      drawNeedleSimulator(
        ctx,
        cssWidth,
        cssHeight,
        camera,
        plan,
        overlay.simStitchLimit,
        overlay.simPlaying,
      );
    }

    // Layer 8: Millimeter rulers along top & left canvas edges
    if (overlay.showRulers) {
      drawMillimeterRulers(ctx, cssWidth, cssHeight, camera);
    }

    // Layer 9: Top-most Density Heatmap legend (always clear of the wooden hoop & rulers)
    if (mode === 'density') {
      ctx.save();
      drawDensityLegend(ctx, cssWidth, cssHeight, plan.metrics.max_density_per_mm2);
      ctx.restore();
    }
  };

  const hitTestObject = (
    doc: TambourDocument,
    worldPt: Point,
    toleranceMm = 3.0,
  ): string | null => {
    // Scale tolerance slightly when zoomed far out so thin runs remain easy to select.
    const adaptiveTol = Math.max(toleranceMm, 7 / Math.max(0.5, camera.pxPerMm));
    return hitTestDocumentObject(doc, worldPt, adaptiveTol, lastPlan);
  };

  const dispose = (): void => {
    disposed = true;
    if (resizeObserver) {
      resizeObserver.disconnect();
      resizeObserver = null;
    }
    lastPlan = null;
  };

  return {
    get camera() {
      return { ...camera };
    },
    resize: syncBackingStore,
    fitToHoop,
    setCamera,
    zoomAt,
    panBy,
    screenToWorld,
    worldToScreen,
    render,
    hitTestObject,
    dispose,
  };
}
