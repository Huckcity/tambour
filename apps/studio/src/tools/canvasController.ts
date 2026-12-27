import type { CanvasRendererApi, Point, StitchObject, TambourDocument } from '../types';
import { buildEnvelopeFromType, type StudioStore, type ToolId } from '../state/store';
import {
  buildShapeOutlinePoints,
  buildShapePath,
  cloneDoc,
  defaultStitchParams,
  freehandToBezier,
  polylineToBezier,
  RUN_STYLE_LABELS,
  satinCenterlineRails,
  satinFromCenterline,
  satinFromPairedPoints,
  SHAPE_KIND_LABELS,
  translateObject,
  uid,
} from '../state/utils';
import type { StitchSimulator } from './simulator';

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true;
  return target.isContentEditable;
}

export class CanvasController {
  private readonly canvas: HTMLCanvasElement;
  private readonly renderer: CanvasRendererApi;
  private readonly store: StudioStore;
  private readonly simulator: StitchSimulator;

  private spaceHeld = false;
  private spaceUsedForPan = false;
  private isPanning = false;
  private panLast = { x: 0, y: 0 };

  // Select tool drag state
  private dragObjectId: string | null = null;
  private dragPreSnapshot: TambourDocument | null = null;
  private dragStartWorld: Point | null = null;
  private dragMoved = false;
  private dragRafPending = false;
  private dragPendingDelta: Point = { x: 0, y: 0 };

  // Shape / Freehand / Angle drag state
  private shapeOriginWorld: Point | null = null;
  private freehandPoints: Point[] = [];
  private angleTargetId: string | null = null;
  private anglePreSnapshot: TambourDocument | null = null;
  private angleStartWorld: Point | null = null;

  // Satin / Path multi-click drafts
  private satinCenterPoints: Point[] = [];
  private satinLeftPoints: Point[] = [];
  private satinRightPoints: Point[] = [];
  private pathPoints: Point[] = [];

  private readonly onPointerDownBound: (e: PointerEvent) => void;
  private readonly onPointerMoveBound: (e: PointerEvent) => void;
  private readonly onPointerUpBound: (e: PointerEvent) => void;
  private readonly onWheelBound: (e: WheelEvent) => void;
  private readonly onDoubleClickBound: (e: MouseEvent) => void;
  private readonly onKeyDownBound: (e: KeyboardEvent) => void;
  private readonly onKeyUpBound: (e: KeyboardEvent) => void;
  private readonly onContextMenuBound: (e: MouseEvent) => void;

  constructor(
    canvas: HTMLCanvasElement,
    renderer: CanvasRendererApi,
    store: StudioStore,
    simulator: StitchSimulator,
  ) {
    this.canvas = canvas;
    this.renderer = renderer;
    this.store = store;
    this.simulator = simulator;

    this.onPointerDownBound = (e) => this.handlePointerDown(e);
    this.onPointerMoveBound = (e) => this.handlePointerMove(e);
    this.onPointerUpBound = (e) => this.handlePointerUp(e);
    this.onWheelBound = (e) => this.handleWheel(e);
    this.onDoubleClickBound = (e) => this.handleDoubleClick(e);
    this.onKeyDownBound = (e) => this.handleKeyDown(e);
    this.onKeyUpBound = (e) => this.handleKeyUp(e);
    this.onContextMenuBound = (e) => {
      if (this.satinLeftPoints.length > 0 || this.satinCenterPoints.length > 0 || this.pathPoints.length > 0) {
        e.preventDefault();
        this.finishActiveDraft();
      }
    };

    this.canvas.addEventListener('pointerdown', this.onPointerDownBound);
    window.addEventListener('pointermove', this.onPointerMoveBound);
    window.addEventListener('pointerup', this.onPointerUpBound);
    this.canvas.addEventListener('wheel', this.onWheelBound, { passive: false });
    this.canvas.addEventListener('dblclick', this.onDoubleClickBound);
    this.canvas.addEventListener('contextmenu', this.onContextMenuBound);
    window.addEventListener('keydown', this.onKeyDownBound);
    window.addEventListener('keyup', this.onKeyUpBound);
  }

  getDraftPointCount(): number {
    if (this.store.activeTool === 'satin') {
      return this.store.toolOptions.satinMode === 'centerline'
        ? this.satinCenterPoints.length
        : this.satinLeftPoints.length + this.satinRightPoints.length;
    }
    if (this.store.activeTool === 'path') {
      return this.pathPoints.length;
    }
    return 0;
  }

  cancelActiveDraft(): void {
    this.satinCenterPoints = [];
    this.satinLeftPoints = [];
    this.satinRightPoints = [];
    this.pathPoints = [];
    this.shapeOriginWorld = null;
    this.freehandPoints = [];
    this.angleTargetId = null;
    this.angleStartWorld = null;
    this.anglePreSnapshot = null;
    this.store.clearDraftOverlay(true);
  }

  finishActiveDraft(): void {
    const tool = this.store.activeTool;
    if (tool === 'satin') {
      if (this.store.toolOptions.satinMode === 'centerline') {
        if (this.satinCenterPoints.length >= 2) {
          const rail = satinFromCenterline(this.satinCenterPoints, this.store.toolOptions.satinWidthMm);
          const obj: StitchObject = {
            id: uid('satin'),
            name: `Satin Ribbon ${this.store.doc.objects.length + 1}`,
            thread_id: this.store.activeThreadId,
            visible: true,
            locked: false,
            group: null,
            geometry: { kind: 'satin', rail },
            params: defaultStitchParams('satin'),
          };
          this.cancelActiveDraft();
          this.store.addObject(obj);
          this.store.showToast(`Added ${obj.name}.`, 'success');
          return;
        }
      } else {
        const pairs = Math.min(this.satinLeftPoints.length, this.satinRightPoints.length);
        if (pairs >= 2) {
          const rail = satinFromPairedPoints(this.satinLeftPoints, this.satinRightPoints);
          const obj: StitchObject = {
            id: uid('satin'),
            name: `Satin Column ${this.store.doc.objects.length + 1}`,
            thread_id: this.store.activeThreadId,
            visible: true,
            locked: false,
            group: null,
            geometry: { kind: 'satin', rail },
            params: defaultStitchParams('satin'),
          };
          this.cancelActiveDraft();
          this.store.addObject(obj);
          this.store.showToast(`Added ${obj.name} (${pairs} rail pairs).`, 'success');
          return;
        }
      }
      this.cancelActiveDraft();
      return;
    }

    if (tool === 'path') {
      const closed = this.store.toolOptions.pathClosed;
      if ((closed && this.pathPoints.length >= 3) || (!closed && this.pathPoints.length >= 2)) {
        const path = polylineToBezier(this.pathPoints, closed);
        const obj: StitchObject = closed
          ? {
              id: uid('fill'),
              name: `Polygon Fill ${this.store.doc.objects.length + 1}`,
              thread_id: this.store.activeThreadId,
              visible: true,
              locked: false,
              group: null,
              geometry: { kind: 'fill', outer: path, holes: [], pattern: this.store.toolOptions.fillPattern },
              params: defaultStitchParams('fill', 25),
            }
          : {
              id: uid('run'),
              name: `${RUN_STYLE_LABELS[this.store.toolOptions.runStyle]} ${this.store.doc.objects.length + 1}`,
              thread_id: this.store.activeThreadId,
              visible: true,
              locked: false,
              group: null,
              geometry: {
                kind: 'run',
                path,
                style: this.store.toolOptions.runStyle,
                width_mm: this.store.toolOptions.runWidthMm,
              },
              params: defaultStitchParams('run'),
            };
        this.cancelActiveDraft();
        this.store.addObject(obj);
        this.store.showToast(`Added ${obj.name}.`, 'success');
        return;
      }
      this.cancelActiveDraft();
    }
  }

  placeTextAt(worldPt: Point): void {
    const opts = this.store.toolOptions;
    const text = opts.textContent.trim() || 'ATELIER';
    const obj: StitchObject = {
      id: uid('text'),
      name: `Text "${text.slice(0, 18)}"`,
      thread_id: this.store.activeThreadId,
      visible: true,
      locked: false,
      group: null,
      geometry: {
        kind: 'text',
        text,
        font_id: opts.textFontId,
        height_mm: opts.textHeightMm,
        letter_spacing_mm: opts.textSpacingMm,
        envelope: buildEnvelopeFromType(opts.textEnvelopeType),
        origin: { x: worldPt.x, y: worldPt.y },
        rotation_deg: 0,
        stitch_mode: opts.textStitchMode,
      },
      params: defaultStitchParams(opts.textStitchMode === 'satin' ? 'text' : 'run'),
    };
    this.store.addObject(obj);
    this.store.setActiveTool('select');
    this.store.showToast(`Placed lettering "${text}".`, 'success');
  }

  stampMotifAt(worldPt: Point): void {
    const opts = this.store.toolOptions;
    const motif = this.store.motifs.find((m) => m.id === opts.motifId);
    const obj: StitchObject = {
      id: uid('motif'),
      name: motif ? motif.name : 'Motif Stamp',
      thread_id: this.store.activeThreadId,
      visible: true,
      locked: false,
      group: null,
      geometry: {
        kind: 'motif',
        motif_id: opts.motifId,
        origin: { x: worldPt.x, y: worldPt.y },
        scale: opts.motifScale,
        rotation_deg: opts.motifRotationDeg,
      },
      params: defaultStitchParams('motif'),
    };
    this.store.addObject(obj);
    this.store.showToast(`Stamped ${obj.name}.`, 'success');
  }

  updateCursorStyle(): void {
    if (this.isPanning) {
      this.canvas.style.cursor = 'grabbing';
      return;
    }
    if (this.spaceHeld) {
      this.canvas.style.cursor = 'grab';
      return;
    }
    switch (this.store.activeTool) {
      case 'select':
        this.canvas.style.cursor = this.dragObjectId ? 'move' : 'default';
        break;
      case 'text':
        this.canvas.style.cursor = 'text';
        break;
      default:
        this.canvas.style.cursor = 'crosshair';
        break;
    }
  }

  private canvasScreenPoint(e: PointerEvent | MouseEvent | WheelEvent): { x: number; y: number } {
    const rect = this.canvas.getBoundingClientRect();
    return { x: e.clientX - rect.left, y: e.clientY - rect.top };
  }

  private handleWheel(e: WheelEvent): void {
    e.preventDefault();
    const pt = this.canvasScreenPoint(e);
    const factor = e.deltaY < 0 ? 1.14 : 1 / 1.14;
    this.renderer.zoomAt(pt.x, pt.y, factor);
    this.store.emit({
      docChanged: false,
      overlayChanged: true,
      uiChanged: true,
      fitHoopRequested: false,
    });
  }

  private handlePointerDown(e: PointerEvent): void {
    if (this.store.activeModal) return;
    const screenPt = this.canvasScreenPoint(e);

    // Middle mouse button OR Space + Left button -> Pan
    if (e.button === 1 || (this.spaceHeld && e.button === 0)) {
      e.preventDefault();
      this.isPanning = true;
      if (this.spaceHeld) this.spaceUsedForPan = true;
      this.panLast = { x: e.clientX, y: e.clientY };
      this.canvas.setPointerCapture(e.pointerId);
      this.updateCursorStyle();
      return;
    }

    if (e.button !== 0) return;

    const worldPt = this.renderer.screenToWorld(screenPt.x, screenPt.y);
    const tool = this.store.activeTool;

    if (tool === 'select') {
      const tolMm = Math.max(2.5, 10 / Math.max(0.5, this.renderer.camera.pxPerMm));
      const hitId = this.renderer.hitTestObject(this.store.doc, worldPt, tolMm);
      this.store.setSelectedObject(hitId);
      if (hitId) {
        const obj = this.store.doc.objects.find((o) => o.id === hitId);
        if (obj && !obj.locked) {
          this.dragObjectId = hitId;
          this.dragPreSnapshot = cloneDoc(this.store.doc);
          this.dragStartWorld = worldPt;
          this.dragMoved = false;
          this.canvas.setPointerCapture(e.pointerId);
          this.updateCursorStyle();
        }
      }
      return;
    }

    if (tool === 'satin') {
      if (this.store.toolOptions.satinMode === 'centerline') {
        this.satinCenterPoints.push(worldPt);
        const { left, right } = satinCenterlineRails(
          this.satinCenterPoints,
          this.store.toolOptions.satinWidthMm,
        );
        this.store.overlay.draftSatinLeft = left;
        this.store.overlay.draftSatinRight = right;
      } else {
        // Alternate Left / Right clicks for true variable-width satin rails
        if (this.satinLeftPoints.length <= this.satinRightPoints.length) {
          this.satinLeftPoints.push(worldPt);
        } else {
          this.satinRightPoints.push(worldPt);
        }
        this.store.overlay.draftSatinLeft = this.satinLeftPoints.slice();
        this.store.overlay.draftSatinRight = this.satinRightPoints.slice();
      }
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: true,
        fitHoopRequested: false,
      });
      return;
    }

    if (tool === 'shape') {
      this.shapeOriginWorld = worldPt;
      this.store.overlay.draftPolyline = [worldPt];
      this.canvas.setPointerCapture(e.pointerId);
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: false,
        fitHoopRequested: false,
      });
      return;
    }

    if (tool === 'path') {
      if (
        this.store.toolOptions.pathClosed &&
        this.pathPoints.length >= 3 &&
        Math.hypot(worldPt.x - this.pathPoints[0].x, worldPt.y - this.pathPoints[0].y) <
          Math.max(2.5, 10 / Math.max(0.5, this.renderer.camera.pxPerMm))
      ) {
        this.finishActiveDraft();
        return;
      }
      this.pathPoints.push(worldPt);
      this.store.overlay.draftPolyline = this.pathPoints.slice();
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: true,
        fitHoopRequested: false,
      });
      return;
    }

    if (tool === 'freehand') {
      this.freehandPoints = [worldPt];
      this.store.overlay.draftPolyline = [worldPt];
      this.canvas.setPointerCapture(e.pointerId);
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: false,
        fitHoopRequested: false,
      });
      return;
    }

    if (tool === 'text') {
      this.placeTextAt(worldPt);
      return;
    }

    if (tool === 'motif') {
      this.stampMotifAt(worldPt);
      return;
    }

    if (tool === 'angle') {
      let target = this.store.getSelectedObject();
      if (!target || target.geometry.kind !== 'fill') {
        const tolMm = Math.max(3.0, 12 / Math.max(0.5, this.renderer.camera.pxPerMm));
        const hitId = this.renderer.hitTestObject(this.store.doc, worldPt, tolMm);
        const hitObj = hitId ? this.store.doc.objects.find((o) => o.id === hitId) ?? null : null;
        if (hitObj && hitObj.geometry.kind === 'fill') {
          this.store.setSelectedObject(hitObj.id);
          target = hitObj;
        }
      }
      if (!target || target.geometry.kind !== 'fill') {
        this.store.showToast('Select a Fill object or click inside one to drag its stitch angle.', 'info');
        return;
      }
      if (target.locked) {
        this.store.showToast('Selected fill is locked. Unlock it in the inspector first.', 'warn');
        return;
      }
      this.angleTargetId = target.id;
      this.anglePreSnapshot = cloneDoc(this.store.doc);
      this.angleStartWorld = worldPt;
      this.store.overlay.angleLinePreview = { from: worldPt, to: worldPt };
      this.canvas.setPointerCapture(e.pointerId);
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: false,
        fitHoopRequested: false,
      });
    }
  }

  private handlePointerMove(e: PointerEvent): void {
    const screenPt = this.canvasScreenPoint(e);
    const rect = this.canvas.getBoundingClientRect();
    if (
      e.clientX >= rect.left &&
      e.clientX <= rect.right &&
      e.clientY >= rect.top &&
      e.clientY <= rect.bottom
    ) {
      this.store.cursorWorld = this.renderer.screenToWorld(screenPt.x, screenPt.y);
      const coordEl = document.getElementById('stage-coord-readout');
      if (coordEl && this.store.cursorWorld) {
        coordEl.textContent = `X ${this.store.cursorWorld.x.toFixed(1)} · Y ${this.store.cursorWorld.y.toFixed(1)} mm`;
      }
    }

    if (this.isPanning) {
      const dx = e.clientX - this.panLast.x;
      const dy = e.clientY - this.panLast.y;
      this.panLast = { x: e.clientX, y: e.clientY };
      this.renderer.panBy(dx, dy);
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: false,
        fitHoopRequested: false,
      });
      return;
    }

    const worldPt = this.renderer.screenToWorld(screenPt.x, screenPt.y);

    // Dragging selected object
    if (this.dragObjectId && this.dragPreSnapshot && this.dragStartWorld) {
      const dx = worldPt.x - this.dragStartWorld.x;
      const dy = worldPt.y - this.dragStartWorld.y;
      if (Math.hypot(dx, dy) > 0.35) {
        this.dragMoved = true;
      }
      this.dragPendingDelta = { x: dx, y: dy };
      if (!this.dragRafPending) {
        this.dragRafPending = true;
        window.requestAnimationFrame(() => {
          this.dragRafPending = false;
          if (!this.dragObjectId || !this.dragPreSnapshot) return;
          const id = this.dragObjectId;
          const snap = this.dragPreSnapshot;
          const d = this.dragPendingDelta;
          const next = cloneDoc(snap);
          const idx = next.objects.findIndex((o) => o.id === id);
          if (idx >= 0) {
            next.objects[idx] = translateObject(next.objects[idx], d.x, d.y);
            try {
              const plan = this.store.engine.compileDocument(next);
              this.store.doc = next;
              this.store.plan = plan;
              this.store.emit({
                docChanged: true,
                overlayChanged: true,
                uiChanged: false,
                fitHoopRequested: false,
              });
            } catch {
              // Ignore transient compile failures while dragging
            }
          }
        });
      }
      return;
    }

    // Dragging shape preview
    if (this.shapeOriginWorld) {
      const outline = buildShapeOutlinePoints(
        this.store.toolOptions.shapeKind,
        this.shapeOriginWorld,
        worldPt,
      );
      if (outline.length > 0) {
        outline.push(outline[0]);
      }
      this.store.overlay.draftPolyline = outline;
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: false,
        fitHoopRequested: false,
      });
      return;
    }

    // Dragging freehand running stitch
    if (this.freehandPoints.length > 0) {
      // A pen reports more points than the browser sends move events, so take the ones in between too.
      const between = e.getCoalescedEvents?.() ?? [];
      const box = this.canvas.getBoundingClientRect();
      const before = this.freehandPoints.length;
      for (const ev of between.length > 0 ? between : [e]) {
        const pt = this.renderer.screenToWorld(ev.clientX - box.left, ev.clientY - box.top);
        const last = this.freehandPoints[this.freehandPoints.length - 1];
        if (Math.hypot(pt.x - last.x, pt.y - last.y) >= 0.25) this.freehandPoints.push(pt);
      }
      if (this.freehandPoints.length > before) {
        this.store.overlay.draftPolyline = this.freehandPoints.slice();
        this.store.emit({
          docChanged: false,
          overlayChanged: true,
          uiChanged: false,
          fitHoopRequested: false,
        });
      }
      return;
    }

    // Dragging stitch angle line
    if (this.angleTargetId && this.angleStartWorld) {
      this.store.overlay.angleLinePreview = { from: this.angleStartWorld, to: worldPt };
      const dx = worldPt.x - this.angleStartWorld.x;
      const dy = worldPt.y - this.angleStartWorld.y;
      if (Math.hypot(dx, dy) >= 2.0) {
        let deg = Math.round((Math.atan2(dy, dx) * 180) / Math.PI);
        if (deg < 0) deg += 180;
        if (deg >= 180) deg -= 180;
        const targetId = this.angleTargetId;
        this.store.mutateDoc(
          (draft) => {
            const obj = draft.objects.find((o) => o.id === targetId);
            if (obj) obj.params.angle_deg = deg;
          },
          { recordUndo: false },
        );
      } else {
        this.store.emit({
          docChanged: false,
          overlayChanged: true,
          uiChanged: false,
          fitHoopRequested: false,
        });
      }
    }
  }

  private handlePointerUp(e: PointerEvent): void {
    if (this.isPanning) {
      this.isPanning = false;
      this.updateCursorStyle();
      return;
    }

    // Commit object move
    if (this.dragObjectId && this.dragPreSnapshot) {
      if (this.dragMoved) {
        this.store.pushUndoSnapshot(this.dragPreSnapshot);
        // Re-apply final position cleanly and save
        const id = this.dragObjectId;
        const snap = this.dragPreSnapshot;
        const d = this.dragPendingDelta;
        this.store.mutateDoc(
          (draft) => {
            const orig = snap.objects.find((o) => o.id === id);
            const idx = draft.objects.findIndex((o) => o.id === id);
            if (orig && idx >= 0) {
              draft.objects[idx] = translateObject(orig, d.x, d.y);
            }
          },
          { recordUndo: false },
        );
      }
      this.dragObjectId = null;
      this.dragPreSnapshot = null;
      this.dragStartWorld = null;
      this.dragMoved = false;
      this.updateCursorStyle();
      return;
    }

    const screenPt = this.canvasScreenPoint(e);
    const worldPt = this.renderer.screenToWorld(screenPt.x, screenPt.y);

    // Commit Shape Fill
    if (this.shapeOriginWorld) {
      const origin = this.shapeOriginWorld;
      this.shapeOriginWorld = null;
      this.store.overlay.draftPolyline = [];
      const w = Math.abs(worldPt.x - origin.x);
      const h = Math.abs(worldPt.y - origin.y);
      if (w >= 3 || h >= 3) {
        const p1 = {
          x: w < 3 ? origin.x + 28 : worldPt.x,
          y: h < 3 ? origin.y - 28 : worldPt.y,
        };
        const shapeKind = this.store.toolOptions.shapeKind;
        const outer = buildShapePath(shapeKind, origin, p1);
        const obj: StitchObject = {
          id: uid('fill'),
          name: `${SHAPE_KIND_LABELS[shapeKind]} ${this.store.doc.objects.length + 1}`,
          thread_id: this.store.activeThreadId,
          visible: true,
          locked: false,
          group: null,
          geometry: {
            kind: 'fill',
            outer,
            holes: [],
            pattern: this.store.toolOptions.fillPattern,
          },
          params: defaultStitchParams('fill', 25),
        };
        this.store.addObject(obj);
      } else {
        this.store.emit({
          docChanged: false,
          overlayChanged: true,
          uiChanged: false,
          fitHoopRequested: false,
        });
      }
      return;
    }

    // Commit Freehand Running Stitch
    if (this.freehandPoints.length > 0) {
      const raw = this.freehandPoints;
      this.freehandPoints = [];
      this.store.overlay.draftPolyline = [];
      if (raw.length >= 2) {
        const path = freehandToBezier(raw);
        if (path.segments.length >= 2) {
          const style = this.store.toolOptions.runStyle;
          const obj: StitchObject = {
            id: uid('run'),
            name: `${RUN_STYLE_LABELS[style]} ${this.store.doc.objects.length + 1}`,
            thread_id: this.store.activeThreadId,
            visible: true,
            locked: false,
            group: null,
            geometry: {
              kind: 'run',
              path,
              style,
              width_mm: this.store.toolOptions.runWidthMm,
            },
            params: defaultStitchParams('run'),
          };
          this.store.addObject(obj);
          return;
        }
      }
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: false,
        fitHoopRequested: false,
      });
      return;
    }

    // Commit Stitch Angle-Line
    if (this.angleTargetId && this.anglePreSnapshot) {
      this.store.pushUndoSnapshot(this.anglePreSnapshot);
      const target = this.store.doc.objects.find((o) => o.id === this.angleTargetId);
      this.angleTargetId = null;
      this.anglePreSnapshot = null;
      this.angleStartWorld = null;
      this.store.overlay.angleLinePreview = null;
      if (target) {
        this.store.showToast(`Set "${target.name}" stitch angle to ${Math.round(target.params.angle_deg)}°.`, 'info', 2500);
      }
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: true,
        fitHoopRequested: false,
      });
    }
  }

  private handleDoubleClick(_e: MouseEvent): void {
    if (this.store.activeTool === 'satin' || this.store.activeTool === 'path') {
      this.finishActiveDraft();
    }
  }

  private handleKeyDown(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      if (this.store.activeModal) {
        this.store.closeModal();
        return;
      }
      if (this.getDraftPointCount() > 0) {
        this.cancelActiveDraft();
        return;
      }
      if (this.store.selectedObjectId) {
        this.store.setSelectedObject(null);
      }
      return;
    }

    if (this.store.activeModal || isEditableTarget(e.target)) {
      return;
    }

    const mod = e.ctrlKey || e.metaKey;
    const lower = e.key.toLowerCase();

    if (mod && lower === 'z') {
      e.preventDefault();
      if (e.shiftKey) {
        this.store.redo();
      } else {
        this.store.undo();
      }
      return;
    }

    if (mod && lower === 'y') {
      e.preventDefault();
      this.store.redo();
      return;
    }

    if (mod && lower === 'd') {
      e.preventDefault();
      if (this.store.selectedObjectId) {
        this.store.duplicateObject(this.store.selectedObjectId);
      }
      return;
    }

    if (e.key === ' ') {
      e.preventDefault();
      if (!this.spaceHeld) {
        this.spaceHeld = true;
        this.spaceUsedForPan = false;
        this.updateCursorStyle();
      }
      return;
    }

    if (e.key === 'Enter') {
      if (this.store.activeTool === 'satin' || this.store.activeTool === 'path') {
        e.preventDefault();
        this.finishActiveDraft();
      }
      return;
    }

    if (e.key === 'Delete' || e.key === 'Backspace') {
      if (this.store.selectedObjectId) {
        e.preventDefault();
        this.store.deleteObject(this.store.selectedObjectId);
      }
      return;
    }

    // Arrow nudge (+Y is up in Tambour world mm!)
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown' || e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
      if (this.store.selectedObjectId) {
        e.preventDefault();
        const step = e.shiftKey ? 2.0 : 0.5;
        const dx = e.key === 'ArrowLeft' ? -step : e.key === 'ArrowRight' ? step : 0;
        const dy = e.key === 'ArrowUp' ? step : e.key === 'ArrowDown' ? -step : 0;
        this.store.nudgeSelected(dx, dy);
      }
      return;
    }

    if (e.key === '0') {
      e.preventDefault();
      this.renderer.fitToHoop(this.store.doc.hoop, 44);
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: true,
        fitHoopRequested: false,
      });
      return;
    }

    if (e.key === '+' || e.key === '=') {
      e.preventDefault();
      const rect = this.canvas.getBoundingClientRect();
      this.renderer.zoomAt(rect.width * 0.5, rect.height * 0.5, 1.2);
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: true,
        fitHoopRequested: false,
      });
      return;
    }

    if (e.key === '-') {
      e.preventDefault();
      const rect = this.canvas.getBoundingClientRect();
      this.renderer.zoomAt(rect.width * 0.5, rect.height * 0.5, 1 / 1.2);
      this.store.emit({
        docChanged: false,
        overlayChanged: true,
        uiChanged: true,
        fitHoopRequested: false,
      });
      return;
    }

    if (!mod && !e.altKey) {
      const toolMap: Record<string, ToolId> = {
        v: 'select',
        s: 'satin',
        f: 'shape',
        p: 'path',
        r: 'freehand',
        t: 'text',
        m: 'motif',
        a: 'angle',
      };
      const nextTool = toolMap[lower];
      if (nextTool) {
        e.preventDefault();
        this.cancelActiveDraft();
        this.store.setActiveTool(nextTool);
        this.updateCursorStyle();
      }
    }
  }

  private handleKeyUp(e: KeyboardEvent): void {
    if (e.key === ' ' && this.spaceHeld) {
      this.spaceHeld = false;
      if (!this.spaceUsedForPan && !this.isPanning) {
        this.simulator.toggle();
      }
      this.spaceUsedForPan = false;
      this.updateCursorStyle();
    }
  }

  dispose(): void {
    this.canvas.removeEventListener('pointerdown', this.onPointerDownBound);
    window.removeEventListener('pointermove', this.onPointerMoveBound);
    window.removeEventListener('pointerup', this.onPointerUpBound);
    this.canvas.removeEventListener('wheel', this.onWheelBound);
    this.canvas.removeEventListener('dblclick', this.onDoubleClickBound);
    this.canvas.removeEventListener('contextmenu', this.onContextMenuBound);
    window.removeEventListener('keydown', this.onKeyDownBound);
    window.removeEventListener('keyup', this.onKeyUpBound);
  }
}
