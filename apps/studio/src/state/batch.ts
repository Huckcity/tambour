// Bulk work for personalised orders: one machine file per name, or many files into one format.
import type {
  StitchObject,
  TambourDocument,
  TambourEngineApi,
} from '../types';
import { cloneDoc, sanitizeFilename } from './utils';

export const FREE_BATCH_LIMIT = 3;
export const MAX_NAMES = 500;
export const MACHINE_EXTS = ['pes', 'dst', 'jef', 'exp', 'vp3'] as const;

export interface NameRow {
  name: string;
  doc: TambourDocument | null;
  file: string;
  stitches: number;
  widthMm: number;
  heightMm: number;
  letterMm: number;
  problem: string;
}

// Mirrors the letters composed in crates/tambour-lettering/src/fonts/accents.rs.
const EXTRA_LETTERS =
  'ÁÉÍÓÚÝĆŃŚŹĹŔáéíóúýćńśźĺŕÀÈÌÒÙàèìòùÂÊÎÔÛŴŶâêîôûŵŷČĎĚŇŘŠŤŽčďěňřšťžÃÑÕãñõÄËÏÖÜŸäëïöüÿŐŰőűÅŮåů' +
  'ĀĒĪŌŪāēīōūĂĞăğĖİŻĊĠėżċġÇŞȘŢȚçşșţțĄĘĮŲąęįųØŁøłĐÐđßÆæŒœÞþðı’‘ʼ`´‐‑–—';
const PLAIN = /^[A-Za-z0-9 &.·,\-!?/':+()]$/;

/** Characters in `name` that the stitch fonts cannot draw. */
export function unstitchable(name: string): string[] {
  return [...new Set([...name].filter((ch) => !PLAIN.test(ch) && !EXTRA_LETTERS.includes(ch)))];
}

/** One name per line; a pasted spreadsheet column keeps its first cell. */
export function parseNames(raw: string): string[] {
  return raw
    .split(/\r?\n/)
    .map((line) => (line.split('\t')[0] ?? '').trim().replace(/\s+/g, ' ').normalize('NFC'))
    .filter(Boolean);
}

/** `Siobhán` -> `siobhan`, so the file name survives the USB menus on older machines. */
export function fileStem(name: string): string {
  const folded = name
    .replace(/[ßÆæŒœÞþðıØøŁłĐÐđ]/g, (c) =>
      ({ ß: 'ss', Æ: 'AE', æ: 'ae', Œ: 'OE', œ: 'oe', Þ: 'Th', þ: 'th', ð: 'd', ı: 'i', Ø: 'O', ø: 'o', Ł: 'L', ł: 'l', Đ: 'D', Ð: 'D', đ: 'd' })[c] ?? c)
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '');
  return sanitizeFilename(folded);
}

/** Two orders for "Emma" become `emma` and `emma-2`. */
export function uniqueStem(stem: string, used: Set<string>): string {
  let next = stem;
  for (let n = 2; used.has(next); n += 1) next = `${stem}-${n}`;
  used.add(next);
  return next;
}

export function textObjects(doc: TambourDocument): StitchObject[] {
  return doc.objects.filter((o) => o.geometry.kind === 'text' && o.visible);
}

/** Put `name` into the chosen lettering, shrinking it until it is no wider than `maxWidthMm`. */
export function buildNameDoc(
  engine: TambourEngineApi,
  template: TambourDocument,
  textId: string,
  name: string,
  maxWidthMm: number,
): { doc: TambourDocument; letterMm: number } {
  const doc = cloneDoc(template);
  doc.title = name;
  const obj = doc.objects.find((o) => o.id === textId);
  if (!obj || obj.geometry.kind !== 'text') throw new Error('Choose the lettering that should change.');
  obj.geometry.text = name;
  obj.name = `Name "${name}"`;
  for (let pass = 0; pass < 4; pass += 1) {
    const width = engine.compileDocument({ ...doc, objects: [obj] }).metrics.width_mm;
    if (width <= maxWidthMm + 0.05) break;
    const ratio = (maxWidthMm / width) * 0.99;
    obj.geometry.height_mm *= ratio;
    obj.geometry.letter_spacing_mm *= ratio;
  }
  return { doc, letterMm: obj.geometry.height_mm };
}

export function buildNameRow(
  engine: TambourEngineApi,
  template: TambourDocument,
  textId: string,
  name: string,
  maxWidthMm: number,
  minLetterMm: number,
  used: Set<string>,
): NameRow {
  const row: NameRow = {
    name, doc: null, file: '', stitches: 0, widthMm: 0, heightMm: 0, letterMm: 0, problem: '',
  };
  const missing = unstitchable(name);
  if (missing.length > 0) {
    row.problem = `The fonts have no ${missing.join(' ')}`;
    return row;
  }
  try {
    const { doc, letterMm } = buildNameDoc(engine, template, textId, name, maxWidthMm);
    const m = engine.compileDocument(doc).metrics;
    row.stitches = m.total_stitches;
    row.widthMm = m.width_mm;
    row.heightMm = m.height_mm;
    row.letterMm = letterMm;
    if (m.exceeds_hoop) row.problem = 'Too big for the hoop';
    else if (letterMm < minLetterMm) {
      row.problem = `Letters shrink to ${letterMm.toFixed(1)} mm; this font needs ${minLetterMm} mm`;
    } else {
      row.doc = doc;
      row.file = uniqueStem(fileStem(name), used);
    }
  } catch (err) {
    row.problem = err instanceof Error ? err.message : String(err);
  }
  return row;
}

const csvCell = (v: string | number): string => {
  // A leading = + - @ would run as a formula when the list is opened in a spreadsheet.
  const s = String(v).replace(/^[=+\-@]/, "'$&");
  return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
};

export function toCsv(rows: Array<Array<string | number>>): Uint8Array {
  // The BOM makes Excel read accented names correctly.
  return new TextEncoder().encode(`\ufeff${rows.map((r) => r.map(csvCell).join(',')).join('\r\n')}\r\n`);
}

/** Give the browser a chance to paint between compiles. */
export const breathe = (): Promise<void> => new Promise((r) => window.setTimeout(r, 0));
