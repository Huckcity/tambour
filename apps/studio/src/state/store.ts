import type {
  AutoDigitizeOptions,
  CompiledPlan,
  FabricPreset,
  FabricType,
  FillPattern,
  FontInfo,
  HoopSpec,
  HoopTile,
  LicenceStatus,
  MotifInfo,
  Point,
  RunStyle,
  ShowcaseEntry,
  StitchObject,
  TambourDocument,
  TambourEngineApi,
  TextEnvelope,
  TextStitchMode,
  ThreadBrand,
  ThreadColor,
  ToolOverlayState,
  ViewMode,
} from '../types';
import {
  cloneDoc,
  defaultStitchParams,
  downloadBlob,
  formatNumber,
  formatTimeMinutes,
  sanitizeFilename,
  type ShapeKind,
  translateObject,
  uid,
} from './utils';

export type ToolId =
  | 'select'
  | 'satin'
  | 'shape'
  | 'path'
  | 'freehand'
  | 'text'
  | 'motif'
  | 'angle';

export type InspectorTab = 'stitch' | 'sequence' | 'checks' | 'multihoop';

export type ModalId = 'showcase' | 'autodigitize' | 'export' | 'licence' | 'thread-picker' | 'batch';

export type SatinDrawMode = 'paired' | 'centerline';

export interface ToolOptionsState {
  shapeKind: ShapeKind;
  fillPattern: FillPattern;
  satinMode: SatinDrawMode;
  satinWidthMm: number;
  pathClosed: boolean;
  runStyle: RunStyle;
  runWidthMm: number;
  textContent: string;
  textFontId: string;
  textHeightMm: number;
  textSpacingMm: number;
  textStitchMode: TextStitchMode;
  textEnvelopeType: TextEnvelope['type'];
  motifId: string;
  motifScale: number;
  motifRotationDeg: number;
}

export interface AutosaveRecovery {
  savedAt: string;
  title: string;
  doc: TambourDocument;
}

export interface ToastNotice {
  id: number;
  message: string;
  tone: 'info' | 'success' | 'warn' | 'error';
}

export interface StoreChangeEvent {
  docChanged: boolean;
  overlayChanged: boolean;
  uiChanged: boolean;
  fitHoopRequested: boolean;
}

type StoreListener = (ev: StoreChangeEvent) => void;

type TauriInvoke = <T = unknown>(cmd: string, args?: Record<string, unknown>) => Promise<T>;

const AUTOSAVE_KEY = 'tambour:autosave:v1';
const LICENCE_KEY = 'tambour:licence:v1';
const MAX_UNDO_SNAPSHOTS = 80;

function getTauriInvoke(): TauriInvoke | null {
  const win = window as unknown as {
    __TAURI_INTERNALS__?: { invoke?: TauriInvoke };
    __TAURI__?: { core?: { invoke?: TauriInvoke } };
  };
  return win.__TAURI__?.core?.invoke ?? win.__TAURI_INTERNALS__?.invoke ?? null;
}

function emptyLicenceStatus(): LicenceStatus {
  return {
    licensed: false,
    tier: 'free',
    seats: 1,
    id: '',
    licensed_to: '',
    issued: '',
    reason: '',
  };
}

function safeParseAutosave(): AutosaveRecovery | null {
  try {
    const raw = window.localStorage.getItem(AUTOSAVE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as { savedAt?: unknown; doc?: unknown };
    if (!parsed || typeof parsed !== 'object' || !parsed.doc || typeof parsed.doc !== 'object') {
      return null;
    }
    const doc = parsed.doc as TambourDocument;
    if (!Array.isArray(doc.objects) || !doc.hoop || typeof doc.title !== 'string') {
      return null;
    }
    const savedAt = typeof parsed.savedAt === 'string' ? parsed.savedAt : new Date().toISOString();
    return { savedAt, title: doc.title || 'Untitled Embroidery', doc };
  } catch {
    return null;
  }
}

export function buildEnvelopeFromType(type: TextEnvelope['type']): TextEnvelope {
  switch (type) {
    case 'straight':
      return { type: 'straight' };
    case 'arc_up':
      return { type: 'arc_up', radius_mm: 42 };
    case 'arc_down':
      return { type: 'arc_down', radius_mm: 42 };
    case 'circle':
      return { type: 'circle', radius_mm: 36 };
    case 'wave':
      return { type: 'wave', amplitude_mm: 4.5, cycles: 1.5 };
    case 'pennant':
      return { type: 'pennant', taper: 0.45 };
  }
}

export class StudioStore {
  readonly engine: TambourEngineApi;
  readonly showcaseList: ShowcaseEntry[];
  readonly fonts: FontInfo[];
  readonly motifs: MotifInfo[];
  readonly hoops: HoopSpec[];
  readonly fabricPresets: FabricPreset[];
  private readonly threadCatalogCache = new Map<ThreadBrand, ThreadColor[]>();

  doc: TambourDocument;
  plan: CompiledPlan;
  selectedObjectId: string | null = null;
  activeTool: ToolId = 'select';
  activeThreadId: string;
  viewMode: ViewMode = 'realistic';
  rightTab: InspectorTab = 'stitch';
  mobileInspectorOpen = false;
  activeModal: ModalId | null = null;
  threadPickerTarget: 'active' | 'selected' = 'active';
  cursorWorld: Point | null = null;

  overlay: ToolOverlayState = {
    selectedObjectId: null,
    draftPolyline: [],
    draftSatinLeft: [],
    draftSatinRight: [],
    angleLinePreview: null,
    hoopTiles: null,
    showGrid: true,
    showRulers: true,
    showHoop: true,
    showNodes: true,
    simStitchLimit: null,
    simPlaying: false,
  };

  simSpeedSpm: 600 | 800 | 1000 | 1200 = 800;

  toolOptions: ToolOptionsState;
  multiHoopConfig: { hoopId: string; overlapMm: number };

  licenceKey = '';
  licenceStatus: LicenceStatus = emptyLicenceStatus();
  revokedIds: string[] = [];

  undoStack: TambourDocument[] = [];
  redoStack: TambourDocument[] = [];
  autosaveRecovery: AutosaveRecovery | null = null;

  toast: ToastNotice | null = null;
  private toastSeq = 0;
  private toastTimer: number | null = null;
  private autosaveTimer: number | null = null;
  private readonly listeners = new Set<StoreListener>();

  constructor(engine: TambourEngineApi) {
    this.engine = engine;
    this.showcaseList = engine.listShowcase();
    this.fonts = engine.listFonts();
    this.motifs = engine.listMotifs();
    this.hoops = engine.listHoops();
    this.fabricPresets = engine.listFabricPresets();

    const defaultFontId = this.fonts[0]?.id ?? 'atelier_block';
    const defaultMotifId = this.motifs[0]?.id ?? 'laurel_leaf';
    const defaultSplitHoop =
      this.hoops.find((h) => h.id === '130x180')?.id ?? this.hoops[1]?.id ?? this.hoops[0]?.id ?? '130x180';

    this.toolOptions = {
      shapeKind: 'shield',
      fillPattern: 'tatami_standard',
      satinMode: 'paired',
      satinWidthMm: 4.0,
      pathClosed: true,
      runStyle: 'triple_bean',
      runWidthMm: 2.4,
      textContent: 'ATELIER',
      textFontId: defaultFontId,
      textHeightMm: 14,
      textSpacingMm: 1.2,
      textStitchMode: 'satin',
      textEnvelopeType: 'straight',
      motifId: defaultMotifId,
      motifScale: 1.0,
      motifRotationDeg: 0,
    };

    this.multiHoopConfig = {
      hoopId: defaultSplitHoop,
      overlapMm: 15,
    };

    // Inspect crash-recovery autosave before loading initial project
    this.autosaveRecovery = safeParseAutosave();

    // Load saved licence key synchronously first
    try {
      const savedKey = window.localStorage.getItem(LICENCE_KEY) ?? '';
      if (savedKey.trim()) {
        this.licenceKey = savedKey.trim();
        this.licenceStatus = this.engine.verifyLicence(this.licenceKey, this.revokedIds);
      }
    } catch {
      // Ignore storage restrictions
    }

    // Parse URL deep links (?showcase=<slug>, ?key=<TMB1...>, ?tool=autodigitize)
    const params = new URLSearchParams(window.location.search);
    const requestedShowcase = params.get('showcase')?.trim() ?? '';
    const requestedKey = params.get('key')?.trim() ?? '';
    const requestedTool = params.get('tool')?.trim() ?? '';

    if (requestedKey && !requestedShowcase && this.autosaveRecovery) {
      // Preserve a returning buyer's in-progress project after Stripe checkout
      this.doc = cloneDoc(this.autosaveRecovery.doc);
      this.autosaveRecovery = null;
    } else {
      const initialSlug = requestedShowcase || 'espresso-cup';
      this.doc = this.safeLoadShowcaseOrBlank(initialSlug);
    }
    this.activeThreadId = this.doc.palette[0]?.id ?? 't_navy';
    this.selectedObjectId = this.doc.objects[0]?.id ?? null;
    this.overlay.selectedObjectId = this.selectedObjectId;
    this.plan = this.compileSafely(this.doc);

    if (requestedKey) {
      const res = this.activateLicence(requestedKey, false);
      // Strip ?key= immediately from browser history so it is never leaked via referrer or bookmarks
      params.delete('key');
      const nextSearch = params.toString();
      const nextUrl = `${window.location.pathname}${nextSearch ? `?${nextSearch}` : ''}${window.location.hash}`;
      window.history.replaceState({}, '', nextUrl);
      if (res.licensed) {
        const tierName = res.tier === 'shop' ? 'Tambour Shop (5-Seat)' : 'Tambour Studio';
        this.showToast(`Activated ${tierName} licence for ${res.licensed_to}.`, 'success');
        this.activeModal = 'export';
      } else {
        this.showToast(res.reason || 'Licence key could not be verified.', 'error');
      }
    } else if (requestedTool === 'autodigitize') {
      this.activeModal = 'autodigitize';
    } else if (requestedTool === 'names') {
      this.activeModal = 'batch';
    }

    // Kick off non-blocking revocation list refresh and Tauri desktop licence check
    void this.hydrateAsyncLicenceState();
  }

  private safeLoadShowcaseOrBlank(slug: string): TambourDocument {
    try {
      return this.engine.getShowcaseDoc(slug);
    } catch {
      if (slug !== 'espresso-cup') {
        try {
          return this.engine.getShowcaseDoc('espresso-cup');
        } catch {
          // Fall through to first showcase or blank
        }
      }
      const first = this.showcaseList[0];
      if (first) {
        try {
          return this.engine.getShowcaseDoc(first.slug);
        } catch {
          // Fall through to blank
        }
      }
      return this.makeBlankDocument();
    }
  }

  private compileSafely(doc: TambourDocument): CompiledPlan {
    try {
      return this.engine.compileDocument(doc);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.showToast(`Stitch compile warning: ${msg}`, 'warn');
      return {
        title: doc.title,
        hoop: doc.hoop,
        fabric: doc.fabric,
        palette: doc.palette,
        stitches: [],
        color_stops: [],
        warnings: [
          {
            code: 'compile_error',
            severity: 'danger',
            message: msg,
            location: null,
            object_id: null,
          },
        ],
        hotspots: [],
        density_grid: { origin_x: 0, origin_y: 0, cell_mm: 1, cols: 0, rows: 0, values: [] },
        metrics: {
          total_stitches: 0,
          jump_count: 0,
          trim_count: 0,
          color_changes: 0,
          bounds: { min_x: 0, min_y: 0, max_x: 0, max_y: 0 },
          width_mm: 0,
          height_mm: 0,
          total_thread_m: 0,
          estimated_minutes_800spm: 0,
          max_density_per_mm2: 0,
          exceeds_hoop: false,
          exceeds_free_tier: false,
        },
      };
    }
  }

  private async hydrateAsyncLicenceState(): Promise<void> {
    // 1. Check Tauri desktop native licence store if running in desktop app and no browser key loaded
    const invoke = getTauriInvoke();
    if (invoke && !this.licenceStatus.licensed) {
      try {
        const status = await invoke<LicenceStatus>('read_installed_licence');
        if (status && status.licensed) {
          this.licenceStatus = status;
          this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
        }
      } catch {
        // Silent fallback when desktop command unavailable
      }
    }

    // 2. Gracefully check revocation list; silently fall back to [] offline
    try {
      const controller = new AbortController();
      const timeout = window.setTimeout(() => controller.abort(), 3000);
      const resp = await fetch('/api/licence/revoked', {
        signal: controller.signal,
        cache: 'no-store',
      });
      window.clearTimeout(timeout);
      if (resp.ok) {
        const data = (await resp.json()) as unknown;
        const arr = Array.isArray(data)
          ? data
          : data && typeof data === 'object' && Array.isArray((data as { revoked?: unknown }).revoked)
            ? (data as { revoked: unknown[] }).revoked
            : [];
        this.revokedIds = arr.filter((v): v is string => typeof v === 'string' && v.trim().length > 0);
        if (this.licenceKey) {
          this.licenceStatus = this.engine.verifyLicence(this.licenceKey, this.revokedIds);
          this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
        }
      }
    } catch {
      this.revokedIds = [];
    }
  }

  subscribe(listener: StoreListener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  emit(ev: StoreChangeEvent): void {
    for (const fn of this.listeners) {
      fn(ev);
    }
  }

  getThreadCatalog(brand: ThreadBrand): ThreadColor[] {
    const cached = this.threadCatalogCache.get(brand);
    if (cached) return cached;
    try {
      const list = this.engine.threadCatalog(brand);
      this.threadCatalogCache.set(brand, list);
      return list;
    } catch {
      return this.doc.palette;
    }
  }

  getSelectedObject(): StitchObject | null {
    if (!this.selectedObjectId) return null;
    return this.doc.objects.find((o) => o.id === this.selectedObjectId) ?? null;
  }

  getThreadById(id: string): ThreadColor {
    return (
      this.doc.palette.find((t) => t.id === id) ??
      this.doc.palette[0] ?? {
        id: 't_navy',
        brand: 'madeira_rayon40',
        code: '1043',
        name: 'Midnight Navy',
        hex: '#1B2A4A',
        r: 27,
        g: 42,
        b: 74,
        weight: 40,
        sheen: 0.86,
      }
    );
  }

  getActiveThread(): ThreadColor {
    return this.getThreadById(this.activeThreadId);
  }

  isFreeExportEligible(): boolean {
    if (this.licenceStatus.licensed) return true;
    const m = this.plan.metrics;
    return !m.exceeds_free_tier && m.total_stitches <= 5000 && m.width_mm <= 100.5 && m.height_mm <= 100.5;
  }

  showToast(message: string, tone: ToastNotice['tone'] = 'info', durationMs = 4400): void {
    this.toastSeq += 1;
    this.toast = { id: this.toastSeq, message, tone };
    if (this.toastTimer !== null) {
      window.clearTimeout(this.toastTimer);
    }
    this.toastTimer = window.setTimeout(() => {
      this.toast = null;
      this.toastTimer = null;
      this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
    }, durationMs);
    this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
  }

  dismissToast(): void {
    if (this.toastTimer !== null) {
      window.clearTimeout(this.toastTimer);
      this.toastTimer = null;
    }
    this.toast = null;
    this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
  }

  private scheduleAutosave(): void {
    // Once the user edits intentionally, clear any stale recovery banner
    this.autosaveRecovery = null;
    if (this.autosaveTimer !== null) {
      window.clearTimeout(this.autosaveTimer);
    }
    this.autosaveTimer = window.setTimeout(() => {
      this.autosaveTimer = null;
      try {
        const payload = JSON.stringify({
          savedAt: new Date().toISOString(),
          doc: this.doc,
        });
        window.localStorage.setItem(AUTOSAVE_KEY, payload);
      } catch {
        // Ignore quota errors cleanly
      }
    }, 450);
  }

  restoreAutosave(): void {
    if (!this.autosaveRecovery) return;
    const recovered = cloneDoc(this.autosaveRecovery.doc);
    this.autosaveRecovery = null;
    this.pushUndoSnapshot(this.doc);
    this.doc = recovered;
    this.selectedObjectId = null;
    this.overlay.selectedObjectId = null;
    this.overlay.hoopTiles = null;
    this.overlay.simPlaying = false;
    this.overlay.simStitchLimit = null;
    this.activeThreadId = this.doc.palette[0]?.id ?? this.activeThreadId;
    this.plan = this.compileSafely(this.doc);
    this.showToast(`Restored session "${this.doc.title}".`, 'success');
    this.emit({ docChanged: true, overlayChanged: true, uiChanged: true, fitHoopRequested: true });
  }

  dismissAutosave(): void {
    this.autosaveRecovery = null;
    try {
      window.localStorage.removeItem(AUTOSAVE_KEY);
    } catch {
      // Ignore storage errors
    }
    this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
  }

  pushUndoSnapshot(snapshot: TambourDocument): void {
    this.undoStack.push(cloneDoc(snapshot));
    if (this.undoStack.length > MAX_UNDO_SNAPSHOTS) {
      this.undoStack.shift();
    }
    this.redoStack = [];
  }

  mutateDoc(
    updater: (draft: TambourDocument) => void,
    options: { recordUndo?: boolean; fitHoop?: boolean; keepTiles?: boolean } = {},
  ): void {
    const recordUndo = options.recordUndo ?? true;
    if (recordUndo) {
      this.pushUndoSnapshot(this.doc);
    }
    const next = cloneDoc(this.doc);
    updater(next);
    this.doc = next;
    if (!options.keepTiles) {
      this.overlay.hoopTiles = null;
    }
    if (this.selectedObjectId && !this.doc.objects.some((o) => o.id === this.selectedObjectId)) {
      this.selectedObjectId = null;
      this.overlay.selectedObjectId = null;
    }
    this.plan = this.compileSafely(this.doc);
    if (this.overlay.simStitchLimit !== null && this.overlay.simStitchLimit > this.plan.stitches.length) {
      this.overlay.simStitchLimit = this.plan.stitches.length;
    }
    this.scheduleAutosave();
    this.emit({
      docChanged: true,
      overlayChanged: true,
      uiChanged: true,
      fitHoopRequested: Boolean(options.fitHoop),
    });
  }

  replaceDocument(
    nextDoc: TambourDocument,
    options: { recordUndo?: boolean; fitHoop?: boolean; toast?: string } = {},
  ): void {
    if (options.recordUndo ?? true) {
      this.pushUndoSnapshot(this.doc);
    }
    this.doc = cloneDoc(nextDoc);
    this.selectedObjectId = null;
    this.overlay.selectedObjectId = null;
    this.overlay.draftPolyline = [];
    this.overlay.draftSatinLeft = [];
    this.overlay.draftSatinRight = [];
    this.overlay.angleLinePreview = null;
    this.overlay.hoopTiles = null;
    this.overlay.simPlaying = false;
    this.overlay.simStitchLimit = null;
    this.activeThreadId = this.doc.palette[0]?.id ?? this.activeThreadId;
    this.plan = this.compileSafely(this.doc);
    this.scheduleAutosave();
    if (options.toast) {
      this.showToast(options.toast, 'success');
    }
    this.emit({
      docChanged: true,
      overlayChanged: true,
      uiChanged: true,
      fitHoopRequested: options.fitHoop ?? true,
    });
  }

  undo(): void {
    const prev = this.undoStack.pop();
    if (!prev) return;
    this.redoStack.push(cloneDoc(this.doc));
    this.doc = prev;
    if (this.selectedObjectId && !this.doc.objects.some((o) => o.id === this.selectedObjectId)) {
      this.selectedObjectId = null;
      this.overlay.selectedObjectId = null;
    }
    this.overlay.hoopTiles = null;
    this.plan = this.compileSafely(this.doc);
    this.scheduleAutosave();
    this.emit({ docChanged: true, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
  }

  redo(): void {
    const next = this.redoStack.pop();
    if (!next) return;
    this.undoStack.push(cloneDoc(this.doc));
    this.doc = next;
    if (this.selectedObjectId && !this.doc.objects.some((o) => o.id === this.selectedObjectId)) {
      this.selectedObjectId = null;
      this.overlay.selectedObjectId = null;
    }
    this.overlay.hoopTiles = null;
    this.plan = this.compileSafely(this.doc);
    this.scheduleAutosave();
    this.emit({ docChanged: true, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
  }

  setSelectedObject(id: string | null): void {
    if (this.selectedObjectId === id) return;
    this.selectedObjectId = id;
    this.overlay.selectedObjectId = id;
    const obj = this.getSelectedObject();
    if (obj) {
      this.activeThreadId = obj.thread_id;
    }
    this.emit({ docChanged: false, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
  }

  setActiveTool(tool: ToolId): void {
    if (this.activeTool === tool) return;
    this.activeTool = tool;
    this.clearDraftOverlay(false);
    this.emit({ docChanged: false, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
  }

  clearDraftOverlay(notify = true): void {
    this.overlay.draftPolyline = [];
    this.overlay.draftSatinLeft = [];
    this.overlay.draftSatinRight = [];
    this.overlay.angleLinePreview = null;
    if (notify) {
      this.emit({ docChanged: false, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
    }
  }

  setViewMode(mode: ViewMode): void {
    if (this.viewMode === mode) return;
    this.viewMode = mode;
    this.emit({ docChanged: false, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
  }

  toggleOverlayFlag(key: 'showGrid' | 'showRulers' | 'showHoop' | 'showNodes'): void {
    this.overlay[key] = !this.overlay[key];
    this.emit({ docChanged: false, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
  }

  setRightTab(tab: InspectorTab): void {
    this.rightTab = tab;
    this.mobileInspectorOpen = true;
    this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
  }

  toggleMobileInspector(force?: boolean): void {
    this.mobileInspectorOpen = force ?? !this.mobileInspectorOpen;
    this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
  }

  openModal(modal: ModalId, threadTarget?: 'active' | 'selected'): void {
    if (threadTarget) {
      this.threadPickerTarget = threadTarget;
    }
    this.activeModal = modal;
    this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
  }

  closeModal(): void {
    if (!this.activeModal) return;
    this.activeModal = null;
    this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
  }

  updateToolOptions(patch: Partial<ToolOptionsState>): void {
    Object.assign(this.toolOptions, patch);
    this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
  }

  addObject(obj: StitchObject): void {
    this.mutateDoc((draft) => {
      draft.objects.push(obj);
    });
    this.setSelectedObject(obj.id);
  }

  deleteObject(id: string): void {
    this.mutateDoc((draft) => {
      draft.objects = draft.objects.filter((o) => o.id !== id);
    });
  }

  duplicateObject(id: string): void {
    const src = this.doc.objects.find((o) => o.id === id);
    if (!src) return;
    const copy = translateObject(
      {
        ...JSON.parse(JSON.stringify(src)) as StitchObject,
        id: uid('obj'),
        name: `${src.name} Copy`,
        locked: false,
      },
      6,
      -6,
    );
    this.mutateDoc((draft) => {
      const idx = draft.objects.findIndex((o) => o.id === id);
      draft.objects.splice(idx >= 0 ? idx + 1 : draft.objects.length, 0, copy);
    });
    this.setSelectedObject(copy.id);
  }

  nudgeSelected(dx: number, dy: number): void {
    const sel = this.getSelectedObject();
    if (!sel || sel.locked) return;
    this.mutateDoc((draft) => {
      const idx = draft.objects.findIndex((o) => o.id === sel.id);
      if (idx >= 0) {
        draft.objects[idx] = translateObject(draft.objects[idx], dx, dy);
      }
    });
  }

  reorderObject(fromIndex: number, toIndex: number): void {
    if (
      fromIndex === toIndex ||
      fromIndex < 0 ||
      toIndex < 0 ||
      fromIndex >= this.doc.objects.length ||
      toIndex >= this.doc.objects.length
    ) {
      return;
    }
    this.mutateDoc((draft) => {
      const [moved] = draft.objects.splice(fromIndex, 1);
      draft.objects.splice(toIndex, 0, moved);
    });
  }

  ensureThreadInDoc(draft: TambourDocument, thread: ThreadColor): string {
    const existing = draft.palette.find(
      (t) => t.id === thread.id || (t.brand === thread.brand && t.code === thread.code && t.hex === thread.hex),
    );
    if (existing) return existing.id;
    const copy = { ...thread };
    if (draft.palette.some((t) => t.id === copy.id)) {
      copy.id = uid('thread');
    }
    draft.palette.push(copy);
    return copy.id;
  }

  assignThread(thread: ThreadColor, target: 'active' | 'selected'): void {
    if (target === 'selected' && this.selectedObjectId) {
      const targetId = this.selectedObjectId;
      this.mutateDoc((draft) => {
        const threadId = this.ensureThreadInDoc(draft, thread);
        const obj = draft.objects.find((o) => o.id === targetId);
        if (obj) {
          obj.thread_id = threadId;
        }
        this.activeThreadId = threadId;
      });
    } else {
      // Ensure thread is in palette for upcoming drawing
      this.mutateDoc(
        (draft) => {
          const threadId = this.ensureThreadInDoc(draft, thread);
          this.activeThreadId = threadId;
        },
        { recordUndo: false, keepTiles: true },
      );
    }
  }

  setHoop(hoopId: string): void {
    const spec = this.hoops.find((h) => h.id === hoopId);
    if (!spec) return;
    this.mutateDoc(
      (draft) => {
        draft.hoop = { ...spec };
      },
      { fitHoop: true },
    );
  }

  setFabric(fabric: FabricType): void {
    this.mutateDoc((draft) => {
      draft.fabric = fabric;
    });
  }

  applyFabricTuning(fabric: FabricType): void {
    try {
      const tuned = this.engine.applyFabricPreset(this.doc, fabric);
      const preset = this.fabricPresets.find((p) => p.fabric === fabric);
      this.replaceDocument(tuned, {
        recordUndo: true,
        fitHoop: false,
        toast: `Applied ${preset?.name ?? fabric} tuning (pull comp ${preset?.recommended_pull_comp_mm.toFixed(2) ?? '0.20'} mm, density ${preset?.recommended_density_mm.toFixed(2) ?? '0.42'} mm).`,
      });
    } catch (err) {
      this.showToast(err instanceof Error ? err.message : 'Unable to apply fabric preset.', 'error');
    }
  }

  optimizeSequence(): void {
    const beforeStops = this.plan.metrics.color_changes;
    const beforeJumps = this.plan.metrics.jump_count;
    try {
      const optimized = this.engine.optimizeSequence(this.doc);
      this.pushUndoSnapshot(this.doc);
      this.doc = optimized;
      this.overlay.hoopTiles = null;
      this.plan = this.compileSafely(this.doc);
      const savedStops = Math.max(0, beforeStops - this.plan.metrics.color_changes);
      const savedJumps = Math.max(0, beforeJumps - this.plan.metrics.jump_count);
      this.scheduleAutosave();
      this.showToast(
        savedStops > 0 || savedJumps > 0
          ? `Optimized stitch order: ${savedStops} fewer color changes, ${savedJumps} fewer jumps.`
          : 'Stitch sequence is already minimal for this palette.',
        'success',
      );
      this.emit({ docChanged: true, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
    } catch (err) {
      this.showToast(err instanceof Error ? err.message : 'Unable to optimize sequence.', 'error');
    }
  }

  computeMultiHoop(): HoopTile[] {
    const hoop = this.hoops.find((h) => h.id === this.multiHoopConfig.hoopId) ?? this.hoops[1] ?? this.hoops[0];
    if (!hoop) return [];
    try {
      const tiles = this.engine.splitMultiHoop(this.plan, hoop, this.multiHoopConfig.overlapMm);
      this.overlay.hoopTiles = tiles;
      this.showToast(
        `Split design into ${tiles.length} hoop ${tiles.length === 1 ? 'section' : 'sections'} (${hoop.name}, ${this.multiHoopConfig.overlapMm} mm overlap).`,
        'success',
      );
      this.emit({ docChanged: false, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
      return tiles;
    } catch (err) {
      this.showToast(err instanceof Error ? err.message : 'Multi-hoop split failed.', 'error');
      return [];
    }
  }

  clearMultiHoop(): void {
    this.overlay.hoopTiles = null;
    this.emit({ docChanged: false, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
  }

  loadShowcase(slug: string): void {
    try {
      const doc = this.engine.getShowcaseDoc(slug);
      this.replaceDocument(doc, {
        recordUndo: true,
        fitHoop: true,
        toast: `Opened "${doc.title}".`,
      });
      this.closeModal();
    } catch (err) {
      this.showToast(err instanceof Error ? err.message : `Unable to load ${slug}.`, 'error');
    }
  }

  makeBlankDocument(): TambourDocument {
    const hoop100 = this.hoops.find((h) => h.id === '100x100') ?? {
      id: '100x100',
      name: '100 × 100 mm (4×4")',
      brand: 'Brother / Universal',
      width_mm: 100,
      height_mm: 100,
      corner_radius_mm: 12,
      shape: 'rounded_rect',
    };
    const starterPalette =
      this.doc?.palette?.length > 0
        ? this.doc.palette.slice(0, 12)
        : this.getThreadCatalog('madeira_rayon40').slice(0, 12);
    return {
      version: 1,
      id: uid('doc'),
      title: 'Untitled Embroidery',
      author: '',
      notes: '',
      hoop: { ...hoop100 },
      fabric: 'raw_linen',
      palette: starterPalette.map((t) => ({ ...t })),
      objects: [],
      background: null,
    };
  }

  newBlankDocument(): void {
    const blank = this.makeBlankDocument();
    this.replaceDocument(blank, {
      recordUndo: true,
      fitHoop: true,
      toast: 'Created blank 100 × 100 mm hoop.',
    });
    this.closeModal();
  }

  createQuickMonogram(rawLetters: string): void {
    const letters = rawLetters.trim().toUpperCase().slice(0, 6) || 'A·G·B';
    const doc = this.makeBlankDocument();
    doc.title = `${letters} Monogram`;
    doc.fabric = 'indigo_denim';

    const monogramFont =
      this.fonts.find((f) => f.id.includes('monogram') || f.name.toLowerCase().includes('monogram')) ??
      this.fonts[0];
    const goldThread =
      doc.palette.find((t) => t.name.toLowerCase().includes('gold') || t.name.toLowerCase().includes('brass')) ??
      doc.palette[1] ??
      doc.palette[0];
    const navyThread = doc.palette[0];

    const r = 38;
    const k = r * 0.5523;
    const ringPath = {
      closed: true,
      segments: [
        { type: 'move_to' as const, to: { x: r, y: 0 } },
        {
          type: 'cubic_to' as const,
          ctrl1: { x: r, y: k },
          ctrl2: { x: k, y: r },
          to: { x: 0, y: r },
        },
        {
          type: 'cubic_to' as const,
          ctrl1: { x: -k, y: r },
          ctrl2: { x: -r, y: k },
          to: { x: -r, y: 0 },
        },
        {
          type: 'cubic_to' as const,
          ctrl1: { x: -r, y: -k },
          ctrl2: { x: -k, y: -r },
          to: { x: 0, y: -r },
        },
        {
          type: 'cubic_to' as const,
          ctrl1: { x: k, y: -r },
          ctrl2: { x: r, y: -k },
          to: { x: r, y: 0 },
        },
        { type: 'close' as const },
      ],
    };

    const ringParams = defaultStitchParams('satin');
    ringParams.density_mm = 0.46;
    ringParams.underlay = ['center_run'];

    const borderObj: StitchObject = {
      id: uid('obj'),
      name: 'Crest Satin Ring',
      thread_id: goldThread.id,
      visible: true,
      locked: false,
      group: null,
      geometry: { kind: 'run', path: ringPath, style: 'satin_border', width_mm: 2.6 },
      params: ringParams,
    };

    const textParams = defaultStitchParams('text');
    textParams.density_mm = 0.48;
    textParams.underlay = ['center_run'];
    textParams.short_stitch_corners = true;

    const charCount = Math.max(1, letters.length);
    const fitHeight = charCount >= 5 ? 14 : charCount >= 4 ? 15.5 : 17.5;

    const textObj: StitchObject = {
      id: uid('obj'),
      name: `Monogram "${letters}"`,
      thread_id: goldThread?.id ?? navyThread.id,
      visible: true,
      locked: false,
      group: null,
      geometry: {
        kind: 'text',
        text: letters,
        font_id: monogramFont?.id ?? 'crest_monogram',
        height_mm: fitHeight,
        letter_spacing_mm: 1.4,
        envelope: { type: 'straight' },
        origin: { x: 0, y: 0 },
        rotation_deg: 0,
        stitch_mode: 'satin',
      },
      params: textParams,
    };

    doc.objects.push(borderObj, textObj);
    this.replaceDocument(doc, {
      recordUndo: true,
      fitHoop: true,
      toast: `Created ${letters} monogram in 100 × 100 mm hoop.`,
    });
    this.setSelectedObject(textObj.id);
    this.closeModal();
  }

  async importFile(file: File): Promise<void> {
    const ext = file.name.split('.').pop()?.toLowerCase() ?? '';
    try {
      if (ext === 'tmb') {
        const text = await file.text();
        const parsed = JSON.parse(text) as TambourDocument;
        if (!parsed || !Array.isArray(parsed.objects) || !parsed.hoop) {
          throw new Error('Selected .tmb file does not contain a valid Tambour project.');
        }
        this.replaceDocument(parsed, {
          recordUndo: true,
          fitHoop: true,
          toast: `Opened project ${file.name} (${parsed.objects.length} objects).`,
        });
        return;
      }

      if (ext === 'svg') {
        const svgText = await file.text();
        const opts: AutoDigitizeOptions = {
          max_colors: 6,
          target_width_mm: 85,
          brand: 'madeira_rayon40',
          remove_background: true,
          min_region_area_mm2: 3.0,
          smoothing: 0.7,
          fabric: this.doc.fabric,
          satin_max_width_mm: 5.5,
          include_outline: false,
        };
        let imported: TambourDocument;
        try {
          imported = this.engine.autoDigitizeSvg(svgText, opts);
        } catch {
          const bytes = new Uint8Array(await file.arrayBuffer());
          imported = this.engine.importMachineFile('svg', bytes);
        }
        if (!imported.title || imported.title === 'Untitled Embroidery') {
          imported.title = file.name.replace(/\.[^.]+$/, '');
        }
        this.replaceDocument(imported, {
          recordUndo: true,
          fitHoop: true,
          toast: `Imported ${file.name} (${formatNumber(this.plan.metrics.total_stitches)} stitches).`,
        });
        return;
      }

      if (['dst', 'pes', 'jef', 'exp', 'vp3'].includes(ext)) {
        const bytes = new Uint8Array(await file.arrayBuffer());
        const imported = this.engine.importMachineFile(ext, bytes);
        if (!imported.title || imported.title === 'Untitled Embroidery') {
          imported.title = file.name.replace(/\.[^.]+$/, '');
        }
        this.replaceDocument(imported, {
          recordUndo: true,
          fitHoop: true,
          toast: `Imported ${file.name} (${formatNumber(this.plan.metrics.total_stitches)} stitches).`,
        });
        return;
      }

      throw new Error(`Unsupported file extension ".${ext}". Use .DST, .PES, .JEF, .EXP, .VP3, .SVG, or .TMB.`);
    } catch (err) {
      this.showToast(err instanceof Error ? err.message : `Could not import ${file.name}.`, 'error', 6000);
    }
  }

  runAutoDigitize(
    source: { kind: 'raster'; bytes: Uint8Array; name: string } | { kind: 'svg'; text: string; name: string },
    options: AutoDigitizeOptions,
  ): boolean {
    try {
      const doc =
        source.kind === 'svg'
          ? this.engine.autoDigitizeSvg(source.text, options)
          : this.engine.autoDigitizeImage(source.bytes, options);
      if (!doc.title || doc.title === 'Untitled Embroidery' || doc.title === 'Auto-Digitized') {
        doc.title = source.name.replace(/\.[^.]+$/, '') || 'Auto-Digitized Patch';
      }
      this.replaceDocument(doc, {
        recordUndo: true,
        fitHoop: true,
      });
      this.showToast(
        `Digitized ${source.name}: ${formatNumber(this.plan.metrics.total_stitches)} stitches across ${this.plan.color_stops.length} thread colors.`,
        'success',
      );
      this.closeModal();
      return true;
    } catch (err) {
      this.showToast(err instanceof Error ? err.message : 'Auto-digitizing failed.', 'error', 6000);
      return false;
    }
  }

  activateLicence(rawKey: string, showFeedback = true): LicenceStatus {
    const cleaned = rawKey.trim();
    if (!cleaned) {
      const empty = emptyLicenceStatus();
      empty.reason = 'Enter a licence key starting with TMB1.';
      return empty;
    }
    const status = this.engine.verifyLicence(cleaned, this.revokedIds);
    if (status.licensed) {
      this.licenceKey = cleaned;
      this.licenceStatus = status;
      try {
        window.localStorage.setItem(LICENCE_KEY, cleaned);
      } catch {
        // Ignore storage restrictions
      }
      const invoke = getTauriInvoke();
      if (invoke) {
        void invoke('save_licence_key', { key: cleaned }).catch(() => {});
      }
      if (showFeedback) {
        const tierName = status.tier === 'shop' ? 'Tambour Shop (5-Seat)' : 'Tambour Studio';
        this.showToast(`Activated ${tierName} licence for ${status.licensed_to}.`, 'success');
      }
      this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
    } else if (showFeedback) {
      this.showToast(status.reason || 'Licence key did not verify.', 'error');
    }
    return status;
  }

  removeLicence(): void {
    this.licenceKey = '';
    this.licenceStatus = emptyLicenceStatus();
    try {
      window.localStorage.removeItem(LICENCE_KEY);
    } catch {
      // Ignore storage errors
    }
    const invoke = getTauriInvoke();
    if (invoke) {
      void invoke('remove_licence_key').catch(() => {});
    }
    this.showToast('Licence key removed from this device.', 'info');
    this.emit({ docChanged: false, overlayChanged: false, uiChanged: true, fitHoopRequested: false });
  }

  exportFormat(ext: string): { ok: boolean; error?: string } {
    const cleanExt = ext.toLowerCase().replace(/^\./, '');
    const baseName = sanitizeFilename(this.doc.title);
    const filename = `${baseName}.${cleanExt}`;

    const mimeMap: Record<string, string> = {
      tmb: 'application/json',
      svg: 'image/svg+xml',
      png: 'image/png',
      pdf: 'application/pdf',
      pes: 'application/octet-stream',
      dst: 'application/octet-stream',
      jef: 'application/octet-stream',
      exp: 'application/octet-stream',
      vp3: 'application/octet-stream',
    };

    try {
      let bytes: Uint8Array;
      if (cleanExt === 'tmb') {
        bytes = new TextEncoder().encode(`${JSON.stringify(this.doc, null, 2)}\n`);
      } else {
        bytes = this.engine.exportFormat(this.doc, cleanExt, this.licenceKey);
      }
      downloadBlob(bytes, filename, mimeMap[cleanExt] ?? 'application/octet-stream');
      const m = this.plan.metrics;
      this.showToast(
        `Saved ${filename} (${formatNumber(m.total_stitches)} stitches, ${this.plan.color_stops.length} color stops, ${formatTimeMinutes(m.estimated_minutes_800spm)} at 800 SPM).`,
        'success',
        5500,
      );
      return { ok: true };
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      return { ok: false, error: msg };
    }
  }

  exportTileFormat(tileIndex: number, ext: string): { ok: boolean; error?: string } {
    const tiles = this.overlay.hoopTiles;
    if (!tiles || !tiles[tileIndex]) {
      return { ok: false, error: 'Split design across hoops before exporting sections.' };
    }
    const tile = tiles[tileIndex];
    const cleanExt = ext.toLowerCase().replace(/^\./, '');
    const filename = `${sanitizeFilename(this.doc.title)}-${tile.label.toLowerCase()}.${cleanExt}`;
    try {
      const bytes = this.engine.exportMultiHoopTile(tile.plan, cleanExt, this.licenceKey);
      downloadBlob(bytes, filename, 'application/octet-stream');
      this.showToast(
        `Saved ${filename} (${formatNumber(tile.plan.metrics.total_stitches)} stitches, tile ${tile.label}).`,
        'success',
      );
      return { ok: true };
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.showToast(msg, 'warn', 6000);
      return { ok: false, error: msg };
    }
  }
}
