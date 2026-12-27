import type { StudioStore } from '../state/store';
import {
  breathe,
  buildNameRow,
  fileStem,
  FREE_BATCH_LIMIT,
  MACHINE_EXTS,
  MAX_NAMES,
  parseNames,
  textObjects,
  toCsv,
  uniqueStem,
  type NameRow,
} from '../state/batch';
import { cloneDoc, defaultStitchParams, downloadBlob, escapeHtml, formatNumber, parseHexColor, uid } from '../state/utils';
import { makeZip, type ZipEntry } from '../state/zip';
import type { TambourDocument, ThreadColor } from '../types';

type WrapDialog = (title: string, body: string, footer: string, narrow?: boolean) => void;

const FORMAT_LABELS: Record<(typeof MACHINE_EXTS)[number], string> = {
  pes: '.PES (Brother, Baby Lock)',
  dst: '.DST (Tajima, Ricoma, Barudan)',
  jef: '.JEF (Janome, Elna)',
  exp: '.EXP (Bernina, Melco)',
  vp3: '.VP3 (Husqvarna Viking, Pfaff)',
};

const PLAIN_NAME = 'plain';

export function createBatchModal(hostEl: HTMLElement, store: StudioStore, wrapDialog: WrapDialog) {
  let tab: 'names' | 'files' = 'names';
  let namesText = '';
  let target = '';
  let fontId = 'tambour_script';
  let letterMm = 18;
  let maxWidth = 0;
  let ext: string = 'pes';
  let rows: NameRow[] = [];
  let files: File[] = [];
  let message = '';
  // Closing, switching tab or starting again abandons whatever run is in progress.
  let runId = 0;

  const el = <T extends HTMLElement>(sel: string): T | null => hostEl.querySelector<T>(sel);

  function template(): { doc: TambourDocument; textId: string; minLetter: number } {
    const fontMin = (id: string) => store.fonts.find((f) => f.id === id)?.min_height_mm ?? 6;
    if (target !== PLAIN_NAME) {
      const obj = textObjects(store.doc).find((o) => o.id === target);
      if (obj && obj.geometry.kind === 'text') {
        // A design that already uses smaller letters than the font advises is the maker's own choice.
        const min = Math.min(fontMin(obj.geometry.font_id), obj.geometry.height_mm);
        return { doc: cloneDoc(store.doc), textId: obj.id, minLetter: min };
      }
    }
    const doc = store.makeBlankDocument();
    doc.hoop = { ...store.doc.hoop };
    doc.fabric = store.doc.fabric;
    const thread = readableThread();
    doc.palette = [{ ...thread }];
    const id = uid('obj');
    doc.objects = [
      {
        id,
        name: 'Name',
        thread_id: thread.id,
        visible: true,
        locked: false,
        group: null,
        geometry: {
          kind: 'text',
          text: 'Name',
          font_id: fontId,
          height_mm: letterMm,
          letter_spacing_mm: 0.6,
          envelope: { type: 'straight' },
          origin: { x: 0, y: 0 },
          rotation_deg: 0,
          stitch_mode: 'satin',
        },
        // Standard satin spacing covers the fabric; one underlay pass is enough for lettering this size.
        params: { ...defaultStitchParams('text'), density_mm: 0.4, underlay: ['center_run'] },
      },
    ];
    return { doc, textId: id, minLetter: fontMin(fontId) };
  }

  /** The active thread, unless it would vanish into the fabric (navy on navy denim). */
  function readableThread(): ThreadColor {
    const lum = (r: number, g: number, b: number) => 0.299 * r + 0.587 * g + 0.114 * b;
    const fabric = parseHexColor(store.fabricPresets.find((f) => f.fabric === store.doc.fabric)?.bg_hex ?? '#F5F0E6');
    const bg = fabric ? lum(fabric.r, fabric.g, fabric.b) : 240;
    const gap = (t: ThreadColor) => Math.abs(lum(t.r, t.g, t.b) - bg);
    const active = store.getActiveThread();
    if (gap(active) >= 60) return active;
    return store.doc.palette.reduce((best, t) => (gap(t) > gap(best) ? t : best), active);
  }

  function suggestedWidth(): number {
    const obj = textObjects(store.doc).find((o) => o.id === target);
    if (obj) {
      try {
        return Math.ceil(store.engine.compileDocument({ ...store.doc, objects: [obj] }).metrics.width_mm);
      } catch {
        // Fall through to the hoop width.
      }
    }
    return Math.max(20, Math.floor(store.doc.hoop.width_mm - 10));
  }

  function open(): void {
    runId += 1;
    rows = [];
    message = '';
    const texts = textObjects(store.doc);
    const selected = texts.find((o) => o.id === store.selectedObjectId);
    target = (selected ?? texts[0])?.id ?? PLAIN_NAME;
    maxWidth = suggestedWidth();
    render();
  }

  function formatSelect(): string {
    return `
      <div class="form-row">
        <label class="form-label" for="batch-ext">Machine file</label>
        <select id="batch-ext" class="field-select">
          ${MACHINE_EXTS.map((e) => `<option value="${e}" ${e === ext ? 'selected' : ''}>${FORMAT_LABELS[e]}</option>`).join('')}
        </select>
      </div>`;
  }

  function limitNotice(): string {
    if (store.licenceStatus.licensed) return '';
    return `
      <div class="gate-notice">
        <div>Free covers <strong>${FREE_BATCH_LIMIT} files at a time</strong>, each up to 5,000 stitches in a 4×4" hoop. Studio makes the whole list at any hoop size for £149 once.</div>
        <div><a class="btn btn-primary btn-sm" href="/buy/studio" target="_blank" rel="noopener">Unlock Studio — £149 · 14-day refund</a></div>
      </div>`;
  }

  function namesBody(): string {
    const texts = textObjects(store.doc);
    const ready = rows.filter((r) => r.doc).length;
    return `
      <p class="batch-intro">Paste your order list and get one stitch file per name, all in one download. Long names shrink to fit.</p>
      <div class="batch-grid">
        <div class="form-row">
          <label class="form-label" for="batch-names">Names, one per line</label>
          <textarea id="batch-names" class="field-input batch-names" rows="10" placeholder="Emma&#10;Siobhán&#10;O'Brien">${escapeHtml(namesText)}</textarea>
        </div>
        <div class="batch-options">
          <div class="form-row">
            <label class="form-label" for="batch-target">Put each name in</label>
            <select id="batch-target" class="field-select">
              ${texts
                .map((o) => {
                  const t = o.geometry.kind === 'text' ? o.geometry.text.replace(/\s+/g, ' ') : '';
                  return `<option value="${escapeHtml(o.id)}" ${o.id === target ? 'selected' : ''}>This design, replacing “${escapeHtml(t)}”</option>`;
                })
                .join('')}
              <option value="${PLAIN_NAME}" ${target === PLAIN_NAME ? 'selected' : ''}>Just the name on its own</option>
            </select>
          </div>
          ${
            target === PLAIN_NAME
              ? `
          <div class="form-row">
            <label class="form-label" for="batch-font">Font</label>
            <select id="batch-font" class="field-select">
              ${store.fonts.map((f) => `<option value="${escapeHtml(f.id)}" ${f.id === fontId ? 'selected' : ''}>${escapeHtml(f.name)}</option>`).join('')}
            </select>
          </div>
          <div class="form-row">
            <label class="form-label" for="batch-height">Letter height (mm)</label>
            <input id="batch-height" class="field-input" type="number" min="4" max="120" step="1" value="${letterMm}" />
          </div>`
              : ''
          }
          <div class="form-row">
            <label class="form-label" for="batch-width">Widest a name can be (mm)</label>
            <input id="batch-width" class="field-input" type="number" min="10" max="400" step="1" value="${maxWidth}" />
          </div>
          ${formatSelect()}
        </div>
      </div>
      ${
        rows.length > 0
          ? `
      <div class="batch-table-wrap">
        <table class="batch-table">
          <thead><tr><th>Name</th><th>Size</th><th>Letters</th><th>Stitches</th><th>Result</th></tr></thead>
          <tbody>
            ${rows
              .map(
                (r, i) => `
              <tr>
                <td>${escapeHtml(r.name)}</td>
                <td>${r.stitches ? `${r.widthMm.toFixed(0)} × ${r.heightMm.toFixed(0)} mm` : '–'}</td>
                <td>${r.letterMm ? `${r.letterMm.toFixed(1)} mm` : '–'}</td>
                <td>${r.stitches ? formatNumber(r.stitches) : '–'}</td>
                <td class="${r.doc ? '' : 'batch-problem'}">${r.doc ? `<button type="button" class="btn btn-xs" data-batch-open="${i}" aria-label="Open ${escapeHtml(r.name)} in the hoop">See it</button>` : escapeHtml(r.problem)}</td>
              </tr>`,
              )
              .join('')}
          </tbody>
        </table>
      </div>
      <p class="batch-intro">${ready} of ${rows.length} ${rows.length === 1 ? 'name' : 'names'} ready.</p>`
          : ''
      }`;
  }

  function filesBody(): string {
    return `
      <p class="batch-intro">Bought designs in the wrong format? Pick as many as you like and get them all back in the one your machine reads.</p>
      <div class="batch-options batch-options--row">
        <div class="form-row">
          <label class="form-label" for="batch-files">Stitch files</label>
          <input id="batch-files" class="field-input" type="file" multiple accept=".pes,.dst,.jef,.exp,.vp3,.tmb" />
        </div>
        ${formatSelect()}
      </div>
      <p class="batch-intro">${files.length === 0 ? 'Opens .PES, .DST, .JEF, .EXP, .VP3 and .TMB.' : `${files.length} ${files.length === 1 ? 'file' : 'files'} chosen.`}</p>`;
  }

  function render(): void {
    const ready = rows.filter((r) => r.doc).length;
    wrapDialog(
      'Names & Bulk Files',
      `
      <div class="filter-pills" role="group" aria-label="Bulk job">
        <button type="button" class="btn btn-sm ${tab === 'names' ? 'btn-primary' : ''}" aria-pressed="${tab === 'names'}" data-batch-tab="names">Names list</button>
        <button type="button" class="btn btn-sm ${tab === 'files' ? 'btn-primary' : ''}" aria-pressed="${tab === 'files'}" data-batch-tab="files">Convert files</button>
      </div>
      ${tab === 'names' ? namesBody() : filesBody()}
      ${limitNotice()}
      `,
      `<span id="batch-status" role="status" class="batch-status">${escapeHtml(message)}</span>
       ${
         tab === 'names'
           ? `<button type="button" class="btn btn-sm ${ready ? '' : 'btn-primary'}" id="batch-check">Check names</button>
              ${ready ? `<button type="button" class="btn btn-primary btn-sm" id="batch-download">Download ${ready} ${ready === 1 ? 'file' : 'files'}</button>` : ''}`
           : `<button type="button" class="btn btn-primary btn-sm" id="batch-convert" ${files.length ? '' : 'disabled'}>Convert and download</button>`
       }`,
    );
    bind();
  }

  function status(text: string): void {
    message = text;
    const s = el('#batch-status');
    if (s) s.textContent = text;
  }

  function lockButtons(): void {
    hostEl.querySelectorAll<HTMLButtonElement>('.modal-footer button').forEach((b) => (b.disabled = true));
  }

  const alive = (id: number): boolean => id === runId && store.activeModal === 'batch';

  /** Settings changed: earlier results no longer describe what would be exported. */
  function stale(rerender = true): void {
    runId += 1;
    message = '';
    const had = rows.length > 0;
    rows = [];
    if (rerender || had) render();
  }

  async function checkNames(): Promise<void> {
    let names = parseNames(namesText);
    if (names.length === 0) return status('Add at least one name.');
    let note = '';
    if (!store.licenceStatus.licensed && names.length > FREE_BATCH_LIMIT) {
      note = `Showing the first ${FREE_BATCH_LIMIT} of ${names.length} names.`;
      names = names.slice(0, FREE_BATCH_LIMIT);
    } else if (names.length > MAX_NAMES) {
      note = `Showing the first ${MAX_NAMES} of ${names.length} names.`;
      names = names.slice(0, MAX_NAMES);
    }
    const id = ++runId;
    lockButtons();
    const t = template();
    const used = new Set<string>();
    const next: NameRow[] = [];
    for (const name of names) {
      status(`Fitting ${next.length + 1} of ${names.length}…`);
      await breathe();
      if (!alive(id)) return;
      next.push(buildNameRow(store.engine, t.doc, t.textId, name, maxWidth, t.minLetter, used));
    }
    rows = next;
    message = note;
    render();
  }

  async function downloadNames(): Promise<void> {
    const id = ++runId;
    const ready = rows.filter((r) => r.doc);
    lockButtons();
    const entries: ZipEntry[] = [];
    const failed: string[] = [];
    const list: Array<Array<string | number>> = [['Name', 'File', 'Stitches', 'Width mm', 'Height mm']];
    for (const r of ready) {
      status(`Making ${entries.length + failed.length + 1} of ${ready.length}…`);
      await breathe();
      if (!alive(id)) return;
      try {
        entries.push({ name: `${r.file}.${ext}`, bytes: store.engine.exportFormat(r.doc!, ext, store.licenceKey) });
        list.push([r.name, `${r.file}.${ext}`, r.stitches, r.widthMm.toFixed(1), r.heightMm.toFixed(1)]);
      } catch (err) {
        r.doc = null;
        r.problem = err instanceof Error ? err.message : String(err);
        failed.push(r.name);
      }
    }
    finish(entries, failed, list, 'names');
  }

  async function convertFiles(): Promise<void> {
    const chosen = store.licenceStatus.licensed ? files : files.slice(0, FREE_BATCH_LIMIT);
    const skipped = files.length - chosen.length;
    const id = ++runId;
    lockButtons();
    const used = new Set<string>();
    const entries: ZipEntry[] = [];
    const failed: string[] = [];
    let firstError = '';
    const list: Array<Array<string | number>> = [['Original', 'File', 'Stitches', 'Width mm', 'Height mm']];
    for (const file of chosen) {
      status(`Converting ${entries.length + failed.length + 1} of ${chosen.length}…`);
      await breathe();
      if (!alive(id)) return;
      try {
        const from = file.name.split('.').pop()?.toLowerCase() ?? '';
        const doc = store.engine.importMachineFile(from, new Uint8Array(await file.arrayBuffer()));
        const bytes = store.engine.exportFormat(doc, ext, store.licenceKey);
        const m = store.engine.compileDocument(doc).metrics;
        const name = `${uniqueStem(fileStem(file.name.replace(/\.[^.]+$/, '')), used)}.${ext}`;
        entries.push({ name, bytes });
        list.push([file.name, name, m.total_stitches, m.width_mm.toFixed(1), m.height_mm.toFixed(1)]);
      } catch (err) {
        failed.push(file.name);
        firstError ||= err instanceof Error ? err.message : String(err);
      }
    }
    if (!alive(id)) return;
    finish(entries, failed, list, 'converted', firstError);
    if (skipped > 0) status(`${message} ${skipped} more need Studio.`);
  }

  function finish(
    entries: ZipEntry[],
    failed: string[],
    list: Array<Array<string | number>>,
    label: string,
    firstError = '',
  ): void {
    if (entries.length > 0) {
      const count = entries.length;
      downloadBlob(makeZip([...entries, { name: 'list.csv', bytes: toCsv(list) }]), `tambour-${label}-${ext}.zip`, 'application/zip');
      message = `Saved ${count} .${ext.toUpperCase()} ${count === 1 ? 'file' : 'files'} and a list.`;
    } else {
      message = 'Nothing could be saved.';
    }
    if (failed.length > 0) {
      message += ` Could not make ${failed.slice(0, 3).join(', ')}${failed.length > 3 ? ` and ${failed.length - 3} more` : ''}.`;
      if (firstError) message += ` ${firstError}`;
    }
    render();
  }

  function bind(): void {
    hostEl.querySelectorAll<HTMLButtonElement>('[data-batch-tab]').forEach((b) =>
      b.addEventListener('click', () => {
        tab = b.dataset.batchTab as typeof tab;
        stale();
      }),
    );
    el<HTMLTextAreaElement>('#batch-names')?.addEventListener('input', (e) => {
      namesText = (e.target as HTMLTextAreaElement).value;
    });
    el<HTMLTextAreaElement>('#batch-names')?.addEventListener('change', () => {
      if (rows.length > 0) stale();
    });
    el<HTMLSelectElement>('#batch-target')?.addEventListener('change', (e) => {
      target = (e.target as HTMLSelectElement).value;
      maxWidth = suggestedWidth();
      stale();
    });
    el<HTMLSelectElement>('#batch-font')?.addEventListener('change', (e) => {
      fontId = (e.target as HTMLSelectElement).value;
      stale(false);
    });
    const numberField = (sel: string, min: number, max: number, set: (v: number) => void) =>
      el<HTMLInputElement>(sel)?.addEventListener('change', (e) => {
        const input = e.target as HTMLInputElement;
        const v = Math.min(max, Math.max(min, Number(input.value) || min));
        input.value = String(v);
        set(v);
        stale(false);
      });
    numberField('#batch-height', 4, 120, (v) => (letterMm = v));
    numberField('#batch-width', 10, 400, (v) => (maxWidth = v));
    el<HTMLSelectElement>('#batch-ext')?.addEventListener('change', (e) => {
      ext = (e.target as HTMLSelectElement).value;
    });
    el<HTMLInputElement>('#batch-files')?.addEventListener('change', (e) => {
      files = [...((e.target as HTMLInputElement).files ?? [])];
      message = '';
      render();
    });
    el('#batch-check')?.addEventListener('click', () => void checkNames());
    el('#batch-download')?.addEventListener('click', () => void downloadNames());
    el('#batch-convert')?.addEventListener('click', () => void convertFiles());
    hostEl.querySelectorAll<HTMLButtonElement>('[data-batch-open]').forEach((b) =>
      b.addEventListener('click', () => {
        const row = rows[Number(b.dataset.batchOpen)];
        if (!row?.doc) return;
        store.replaceDocument(cloneDoc(row.doc), {
          recordUndo: true,
          fitHoop: true,
          toast: `Opened ${row.name}. Undo brings your design back.`,
        });
        store.closeModal();
      }),
    );
  }

  return { open };
}
