// Frozen TypeScript contracts shared between Stream F (WASM engine + 3D canvas renderer)
// and Stream G (Atelier Studio UI + tools + state). Only the orchestrator modifies this file.

export interface Point {
  x: number;
  y: number;
}

export interface BBox {
  min_x: number;
  min_y: number;
  max_x: number;
  max_y: number;
}

export type PathSegment =
  | { type: 'move_to'; to: Point }
  | { type: 'line_to'; to: Point }
  | { type: 'quad_to'; ctrl: Point; to: Point }
  | { type: 'cubic_to'; ctrl1: Point; ctrl2: Point; to: Point }
  | { type: 'close' };

export interface BezierPath {
  segments: PathSegment[];
  closed: boolean;
}

export interface SatinRung {
  left: Point;
  right: Point;
}

export interface SatinRail {
  left: BezierPath;
  right: BezierPath;
  rungs: SatinRung[];
}

export type ThreadBrand =
  | 'madeira_rayon40'
  | 'brother_embroidery'
  | 'sulky_rayon'
  | 'isacord_poly'
  | 'dmc_cotton'
  | 'gutermann'
  | 'custom';

export interface ThreadColor {
  id: string;
  brand: ThreadBrand;
  code: string;
  name: string;
  hex: string;
  r: number;
  g: number;
  b: number;
  weight: number;
  sheen: number;
}

export type FabricType =
  | 'raw_linen'
  | 'indigo_denim'
  | 'cream_felt'
  | 'black_pique'
  | 'duck_canvas'
  | 'dark_velvet'
  | 'cotton_twill'
  | 'terry_towel';

export interface FabricPreset {
  fabric: FabricType;
  name: string;
  bg_hex: string;
  weave_hex: string;
  recommended_pull_comp_mm: number;
  recommended_density_mm: number;
  recommended_underlay: UnderlayKind;
  stabilizer_note: string;
}

export type HoopShape = 'rounded_rect' | 'rectangle' | 'round' | 'oval';

export interface HoopSpec {
  id: string;
  name: string;
  brand: string;
  width_mm: number;
  height_mm: number;
  corner_radius_mm: number;
  shape: HoopShape;
}

export type UnderlayKind =
  | 'none'
  | 'center_run'
  | 'edge_run'
  | 'zig_zag'
  | 'double_zig_zag'
  | 'tatami'
  | 'contour';

export type FillPattern =
  | 'tatami_standard'
  | 'tatami_brick'
  | 'wave'
  | 'contour'
  | 'ripple'
  | 'cross_stitch'
  | 'stipple';

export type RunStyle =
  | 'single'
  | 'triple_bean'
  | 'backstitch'
  | 'stem_stitch'
  | 'satin_border'
  | 'motif_run';

export type TextStitchMode = 'satin' | 'running' | 'triple_bean';

export type TextEnvelope =
  | { type: 'straight' }
  | { type: 'arc_up'; radius_mm: number }
  | { type: 'arc_down'; radius_mm: number }
  | { type: 'circle'; radius_mm: number }
  | { type: 'wave'; amplitude_mm: number; cycles: number }
  | { type: 'pennant'; taper: number };

export interface StitchParams {
  density_mm: number;
  stitch_length_mm: number;
  min_stitch_mm: number;
  max_stitch_mm: number;
  angle_deg: number;
  pull_comp_mm: number;
  underlay: UnderlayKind[];
  auto_split_mm: number;
  short_stitch_corners: boolean;
  lock_stitches: boolean;
  trim_after: boolean;
  stagger_offset: number;
  wave_amplitude_mm: number;
  wave_period_mm: number;
  motif_id: string | null;
}

export type ObjectGeometry =
  | { kind: 'run'; path: BezierPath; style: RunStyle; width_mm: number }
  | { kind: 'satin'; rail: SatinRail }
  | { kind: 'fill'; outer: BezierPath; holes: BezierPath[]; pattern: FillPattern }
  | {
      kind: 'text';
      text: string;
      font_id: string;
      height_mm: number;
      letter_spacing_mm: number;
      envelope: TextEnvelope;
      origin: Point;
      rotation_deg: number;
      stitch_mode: TextStitchMode;
    }
  | { kind: 'motif'; motif_id: string; origin: Point; scale: number; rotation_deg: number }
  | { kind: 'raw_stitches'; points: Point[] };

export interface StitchObject {
  id: string;
  name: string;
  thread_id: string;
  visible: boolean;
  locked: boolean;
  group: string | null;
  geometry: ObjectGeometry;
  params: StitchParams;
}

export interface BackgroundRef {
  name: string;
  width_mm: number;
  height_mm: number;
  opacity: number;
}

export interface TambourDocument {
  version: number;
  id: string;
  title: string;
  author: string;
  notes: string;
  hoop: HoopSpec;
  fabric: FabricType;
  palette: ThreadColor[];
  objects: StitchObject[];
  background: BackgroundRef | null;
}

export type StitchOp =
  | { op: 'normal' }
  | { op: 'jump' }
  | { op: 'trim' }
  | { op: 'color_change'; thread_index: number }
  | { op: 'stop' }
  | { op: 'end' };

export interface CompiledStitch {
  x: number;
  y: number;
  op: StitchOp;
  object_index: number | null;
  is_underlay: boolean;
}

export interface ColorStopSummary {
  stop_index: number;
  thread: ThreadColor;
  stitch_count: number;
  trim_count: number;
  thread_length_m: number;
  start_stitch: number;
  end_stitch: number;
}

export type WarningSeverity = 'info' | 'caution' | 'danger';

export interface DensityHotspot {
  x: number;
  y: number;
  penetrations_per_mm2: number;
  severity: WarningSeverity;
}

export interface DensityGrid {
  origin_x: number;
  origin_y: number;
  cell_mm: number;
  cols: number;
  rows: number;
  values: number[];
}

export interface DiagnosticWarning {
  code: string;
  severity: WarningSeverity;
  message: string;
  location: Point | null;
  object_id: string | null;
}

export interface StitchMetrics {
  total_stitches: number;
  jump_count: number;
  trim_count: number;
  color_changes: number;
  bounds: BBox;
  width_mm: number;
  height_mm: number;
  total_thread_m: number;
  estimated_minutes_800spm: number;
  max_density_per_mm2: number;
  exceeds_hoop: boolean;
  exceeds_free_tier: boolean;
}

export interface CompiledPlan {
  title: string;
  hoop: HoopSpec;
  fabric: FabricType;
  palette: ThreadColor[];
  stitches: CompiledStitch[];
  color_stops: ColorStopSummary[];
  warnings: DiagnosticWarning[];
  hotspots: DensityHotspot[];
  density_grid: DensityGrid;
  metrics: StitchMetrics;
}

export interface HoopTile {
  index: number;
  label: string;
  row: number;
  col: number;
  offset_x: number;
  offset_y: number;
  registration_marks: Point[];
  hoop: HoopSpec;
  plan: CompiledPlan;
}

export interface AutoDigitizeOptions {
  max_colors: number;
  target_width_mm: number;
  brand: ThreadBrand;
  remove_background: boolean;
  min_region_area_mm2: number;
  smoothing: number;
  fabric: FabricType;
  satin_max_width_mm: number;
  include_outline: boolean;
}

export interface FontInfo {
  id: string;
  name: string;
  category: string;
  min_height_mm: number;
  max_height_mm: number;
  recommended_stitch: string;
  description: string;
}

export interface MotifInfo {
  id: string;
  name: string;
  category: string;
  default_size_mm: number;
}

export interface ShowcaseEntry {
  slug: string;
  title: string;
  category: string;
  milestone: string;
  summary: string;
  free_tier: boolean;
}

export type LicenceTier = 'free' | 'studio' | 'shop';

export interface LicenceStatus {
  licensed: boolean;
  tier: LicenceTier;
  seats: number;
  id: string;
  licensed_to: string;
  issued: string;
  reason: string;
}

export type ViewMode = 'realistic' | 'wireframe' | 'density' | 'jumps';

export interface ViewportCamera {
  /** World X (mm) at canvas center. */
  centerX: number;
  /** World Y (mm) at canvas center. */
  centerY: number;
  /** CSS pixels per millimeter. */
  pxPerMm: number;
}

export interface ToolOverlayState {
  selectedObjectId: string | null;
  draftPolyline: Point[];
  draftSatinLeft: Point[];
  draftSatinRight: Point[];
  angleLinePreview: { from: Point; to: Point } | null;
  hoopTiles: HoopTile[] | null;
  showGrid: boolean;
  showRulers: boolean;
  showHoop: boolean;
  showNodes: boolean;
  /** Maximum stitch index to draw for animated stitch-out simulator (null = draw all). */
  simStitchLimit: number | null;
  /** Whether the needle & presser-foot animation marker is shown at simStitchLimit. */
  simPlaying: boolean;
}

export interface TambourEngineApi {
  readonly version: string;
  listShowcase(): ShowcaseEntry[];
  getShowcaseDoc(slug: string): TambourDocument;
  listFonts(): FontInfo[];
  listMotifs(): MotifInfo[];
  listHoops(): HoopSpec[];
  listFabricPresets(): FabricPreset[];
  threadCatalog(brand: ThreadBrand): ThreadColor[];
  compileDocument(doc: TambourDocument): CompiledPlan;
  optimizeSequence(doc: TambourDocument): TambourDocument;
  applyFabricPreset(doc: TambourDocument, fabric: FabricType): TambourDocument;
  splitMultiHoop(plan: CompiledPlan, hoop: HoopSpec, overlapMm: number): HoopTile[];
  importMachineFile(ext: string, bytes: Uint8Array): TambourDocument;
  exportFormat(doc: TambourDocument, ext: string, licenceKey: string): Uint8Array;
  exportMultiHoopTile(tilePlan: CompiledPlan, ext: string, licenceKey: string): Uint8Array;
  autoDigitizeImage(bytes: Uint8Array, options: AutoDigitizeOptions): TambourDocument;
  autoDigitizeSvg(svg: string, options: AutoDigitizeOptions): TambourDocument;
  sampleSunsetPng(): Uint8Array;
  verifyLicence(key: string, revokedIds?: string[]): LicenceStatus;
}

export interface CanvasRendererApi {
  readonly camera: ViewportCamera;
  resize(): void;
  fitToHoop(hoop: HoopSpec, paddingPx?: number): void;
  setCamera(next: Partial<ViewportCamera>): void;
  zoomAt(screenX: number, screenY: number, factor: number): void;
  panBy(dxPx: number, dyPx: number): void;
  screenToWorld(screenX: number, screenY: number): Point;
  worldToScreen(pt: Point): Point;
  render(doc: TambourDocument, plan: CompiledPlan, mode: ViewMode, overlay: ToolOverlayState): void;
  hitTestObject(doc: TambourDocument, worldPt: Point, toleranceMm?: number): string | null;
  dispose(): void;
}
