import initWasm, * as wasm from '../wasm/tambour_wasm.js';
import type {
  AutoDigitizeOptions,
  CompiledPlan,
  FabricPreset,
  FabricType,
  FontInfo,
  HoopSpec,
  HoopTile,
  LicenceStatus,
  MotifInfo,
  ShowcaseEntry,
  TambourDocument,
  TambourEngineApi,
  ThreadBrand,
  ThreadColor,
} from '../types';

let cachedEnginePromise: Promise<TambourEngineApi> | null = null;

function formatWasmError(err: unknown, context: string): Error {
  if (err instanceof Error) {
    return err.message ? err : new Error(`${context} failed.`);
  }
  if (typeof err === 'string') {
    const trimmed = err.trim();
    return new Error(trimmed.length > 0 ? trimmed : `${context} failed.`);
  }
  if (err && typeof err === 'object' && 'message' in err) {
    const msg = String((err as { message: unknown }).message).trim();
    if (msg.length > 0) return new Error(msg);
  }
  return new Error(`${context} failed.`);
}

function callWasm<T>(context: string, fn: () => T): T {
  try {
    return fn();
  } catch (err) {
    throw formatWasmError(err, context);
  }
}

function parseJson<T>(raw: string, context: string): T {
  try {
    return JSON.parse(raw) as T;
  } catch (err) {
    throw formatWasmError(err, `Failed to parse ${context} JSON`);
  }
}

function createEngineApi(): TambourEngineApi {
  const version = callWasm('Read Tambour WASM version', () => wasm.tambour_version());

  return {
    version,

    listShowcase(): ShowcaseEntry[] {
      const raw = callWasm('List showcase designs', () => wasm.list_showcase_json());
      return parseJson<ShowcaseEntry[]>(raw, 'showcase catalog');
    },

    getShowcaseDoc(slug: string): TambourDocument {
      const raw = callWasm(`Load showcase '${slug}'`, () => wasm.get_showcase_doc_json(slug));
      return parseJson<TambourDocument>(raw, `showcase '${slug}'`);
    },

    listFonts(): FontInfo[] {
      const raw = callWasm('List stitch fonts', () => wasm.list_fonts_json());
      return parseJson<FontInfo[]>(raw, 'font catalog');
    },

    listMotifs(): MotifInfo[] {
      const raw = callWasm('List parametric motifs', () => wasm.list_motifs_json());
      return parseJson<MotifInfo[]>(raw, 'motif catalog');
    },

    listHoops(): HoopSpec[] {
      const raw = callWasm('List standard hoops', () => wasm.list_hoops_json());
      return parseJson<HoopSpec[]>(raw, 'hoop list');
    },

    listFabricPresets(): FabricPreset[] {
      const raw = callWasm('List fabric presets', () => wasm.list_fabric_presets_json());
      return parseJson<FabricPreset[]>(raw, 'fabric presets');
    },

    threadCatalog(brand: ThreadBrand): ThreadColor[] {
      const raw = callWasm(`Load thread catalog '${brand}'`, () => wasm.thread_catalog_json(brand));
      return parseJson<ThreadColor[]>(raw, `thread catalog '${brand}'`);
    },

    compileDocument(doc: TambourDocument): CompiledPlan {
      const docJson = JSON.stringify(doc);
      const raw = callWasm('Compile embroidery document', () => wasm.compile_document_json(docJson));
      return parseJson<CompiledPlan>(raw, 'compiled stitch plan');
    },

    optimizeSequence(doc: TambourDocument): TambourDocument {
      const docJson = JSON.stringify(doc);
      const raw = callWasm('Optimize stitch sequence', () => wasm.optimize_sequence_json(docJson));
      return parseJson<TambourDocument>(raw, 'optimized document');
    },

    applyFabricPreset(doc: TambourDocument, fabric: FabricType): TambourDocument {
      const docJson = JSON.stringify(doc);
      const raw = callWasm(`Apply fabric preset '${fabric}'`, () =>
        wasm.apply_fabric_preset_json(docJson, fabric),
      );
      return parseJson<TambourDocument>(raw, 'updated document');
    },

    splitMultiHoop(plan: CompiledPlan, hoop: HoopSpec, overlapMm: number): HoopTile[] {
      const planJson = JSON.stringify(plan);
      const hoopJson = JSON.stringify(hoop);
      const raw = callWasm('Split multi-hoop tiles', () =>
        wasm.split_multi_hoop_json(planJson, hoopJson, overlapMm),
      );
      return parseJson<HoopTile[]>(raw, 'multi-hoop tiles');
    },

    importMachineFile(ext: string, bytes: Uint8Array): TambourDocument {
      const raw = callWasm(`Import .${ext.replace(/^\./, '')} file`, () =>
        wasm.import_machine_file_json(ext, bytes),
      );
      return parseJson<TambourDocument>(raw, 'imported embroidery document');
    },

    exportFormat(doc: TambourDocument, ext: string, licenceKey: string): Uint8Array {
      const docJson = JSON.stringify(doc);
      const out = callWasm(`Export .${ext.replace(/^\./, '')}`, () =>
        wasm.export_format_bytes(docJson, ext, licenceKey),
      );
      return new Uint8Array(out);
    },

    exportMultiHoopTile(tilePlan: CompiledPlan, ext: string, licenceKey: string): Uint8Array {
      const planJson = JSON.stringify(tilePlan);
      const out = callWasm(`Export multi-hoop tile (.${ext.replace(/^\./, '')})`, () =>
        wasm.export_plan_bytes(planJson, ext, licenceKey),
      );
      return new Uint8Array(out);
    },

    autoDigitizeImage(bytes: Uint8Array, options: AutoDigitizeOptions): TambourDocument {
      const optionsJson = JSON.stringify(options);
      const raw = callWasm('Auto-digitize raster artwork', () =>
        wasm.auto_digitize_image_json(bytes, optionsJson),
      );
      return parseJson<TambourDocument>(raw, 'auto-digitized document');
    },

    autoDigitizeSvg(svg: string, options: AutoDigitizeOptions): TambourDocument {
      const optionsJson = JSON.stringify(options);
      const raw = callWasm('Auto-digitize SVG artwork', () =>
        wasm.auto_digitize_svg_json(svg, optionsJson),
      );
      return parseJson<TambourDocument>(raw, 'auto-digitized SVG document');
    },

    sampleSunsetPng(): Uint8Array {
      const out = callWasm('Generate sample sunset PNG', () => wasm.sample_sunset_png());
      return new Uint8Array(out);
    },

    verifyLicence(key: string, revokedIds: string[] = []): LicenceStatus {
      const revokedJson = revokedIds.length > 0 ? JSON.stringify(revokedIds) : '[]';
      const raw = callWasm('Verify Tambour licence key', () =>
        wasm.verify_licence_json(key, revokedJson),
      );
      return parseJson<LicenceStatus>(raw, 'licence status');
    },
  };
}

/**
 * Lazily initialize and cache the Rust→WebAssembly Tambour stitch engine.
 * Resolves `tambour_wasm_bg.wasm` relative to `import.meta.url` so the bundle
 * loads identically when hosted at `/` or under `/studio/`.
 */
export function loadTambourEngine(): Promise<TambourEngineApi> {
  if (!cachedEnginePromise) {
    const wasmUrl = new URL('../wasm/tambour_wasm_bg.wasm', import.meta.url);
    cachedEnginePromise = initWasm({ module_or_path: wasmUrl })
      .then(() => createEngineApi())
      .catch((err: unknown) => {
        cachedEnginePromise = null;
        throw formatWasmError(err, 'Initialize Tambour WASM engine');
      });
  }
  return cachedEnginePromise;
}
