import type { FillPattern, RunStyle, TextEnvelope, TextStitchMode } from '../types';
import type { SatinDrawMode, StudioStore, ToolId } from '../state/store';
import {
  escapeHtml,
  FILL_PATTERN_LABELS,
  RUN_STYLE_LABELS,
  SHAPE_KIND_LABELS,
  type ShapeKind,
} from '../state/utils';
import type { CanvasController } from '../tools/canvasController';
import { ICONS } from './icons';

export interface ToolRailController {
  update(): void;
}

const TOOL_DEFS: Array<{ id: ToolId; key: string; short: string; label: string; icon: string }> = [
  { id: 'select', key: 'V', short: 'Select', label: 'Select & Transform', icon: ICONS.select },
  { id: 'satin', key: 'S', short: 'Satin', label: 'Satin Column', icon: ICONS.satin },
  { id: 'shape', key: 'F', short: 'Fill', label: 'Shape & Tatami Fill', icon: ICONS.shape },
  { id: 'path', key: 'P', short: 'Path', label: 'Bézier & Polygon Path', icon: ICONS.path },
  { id: 'freehand', key: 'R', short: 'Run', label: 'Freehand Running Stitch', icon: ICONS.freehand },
  { id: 'text', key: 'T', short: 'Text', label: 'Stitch Lettering', icon: ICONS.text },
  { id: 'motif', key: 'M', short: 'Motif', label: 'Motif Stamp', icon: ICONS.motif },
  { id: 'angle', key: 'A', short: 'Angle', label: 'Stitch Angle-Line', icon: ICONS.angle },
];

export function mountToolRail(
  railEl: HTMLElement,
  optionsEl: HTMLElement,
  store: StudioStore,
  controller: CanvasController,
): ToolRailController {
  railEl.innerHTML = TOOL_DEFS.map(
    (t) => `
      <button
        type="button"
        class="tool-btn"
        data-tool="${t.id}"
        title="${escapeHtml(t.label)} (${t.key})"
        aria-label="${escapeHtml(t.label)} (${t.key})"
        aria-pressed="false"
      >
        ${t.icon}
        <span class="tool-short" aria-hidden="true">${t.short}</span>
        <span class="tool-key" aria-hidden="true">${t.key}</span>
      </button>
    `,
  ).join('');

  railEl.addEventListener('click', (e) => {
    const btn = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-tool]');
    if (!btn) return;
    const tool = btn.dataset.tool as ToolId;
    controller.cancelActiveDraft();
    store.setActiveTool(tool);
    controller.updateCursorStyle();
  });

  let lastOptionsKey = '';

  function buildMotifOptionsHtml(selectedId: string): string {
    const groups = new Map<string, typeof store.motifs>();
    for (const motif of store.motifs) {
      const cat = motif.category || 'Motifs';
      const arr = groups.get(cat) ?? [];
      arr.push(motif);
      groups.set(cat, arr);
    }
    return Array.from(groups.entries())
      .map(
        ([cat, list]) => `
          <optgroup label="${escapeHtml(cat)}">
            ${list
              .map(
                (m) =>
                  `<option value="${escapeHtml(m.id)}" ${m.id === selectedId ? 'selected' : ''}>${escapeHtml(m.name)}</option>`,
              )
              .join('')}
          </optgroup>
        `,
      )
      .join('');
  }

  function renderOptionsStrip(): void {
    const tool = store.activeTool;
    const opts = store.toolOptions;
    const activeThread = store.getActiveThread();

    const threadChipHtml = `
      <button type="button" class="thread-chip-btn" id="opt-thread-chip" title="Choose active thread spool from 6 brand catalogs">
        <span class="spool-dot spool-dot--sm" id="opt-thread-dot" style="background:${escapeHtml(activeThread.hex)}"></span>
        <span id="opt-thread-name">${escapeHtml(activeThread.code)} ${escapeHtml(activeThread.name)}</span>
      </button>
      <span class="opt-divider" aria-hidden="true"></span>
    `;

    let toolHtml = '';

    if (tool === 'select') {
      const sel = store.getSelectedObject();
      toolHtml = `
        <div class="opt-group">
          <span class="opt-label">Select</span>
          <span class="opt-hint" id="opt-select-status">${
            sel
              ? `Selected: ${escapeHtml(sel.name)} · Drag to move, arrows to nudge (0.5 mm)`
              : 'Click any stitched object to select, drag to move, or press S/F/T to digitize.'
          }</span>
        </div>
        ${
          sel
            ? `
          <span class="opt-divider" aria-hidden="true"></span>
          <div class="opt-group">
            <button type="button" class="btn btn-xs" id="opt-dup">Duplicate</button>
            <button type="button" class="btn btn-xs btn-danger" id="opt-del">Delete</button>
          </div>
        `
            : ''
        }
      `;
    } else if (tool === 'satin') {
      toolHtml = `
        <div class="opt-group">
          <label class="opt-label" for="opt-satin-mode">Satin Mode</label>
          <select id="opt-satin-mode" class="field-select">
            <option value="paired" ${opts.satinMode === 'paired' ? 'selected' : ''}>Paired Rails (Left / Right)</option>
            <option value="centerline" ${opts.satinMode === 'centerline' ? 'selected' : ''}>Centerline Ribbon</option>
          </select>
        </div>
        ${
          opts.satinMode === 'centerline'
            ? `
          <div class="opt-group">
            <label class="opt-label" for="opt-satin-width">Width (mm)</label>
            <input id="opt-satin-width" class="field-input field-input--mono field-input--narrow" type="number" min="1.2" max="12" step="0.2" value="${opts.satinWidthMm}" />
          </div>
        `
            : ''
        }
        <span class="opt-hint" id="opt-draft-count"></span>
        <div class="opt-group">
          <button type="button" class="btn btn-primary btn-xs" id="opt-finish-draft">Finish (Enter)</button>
          <button type="button" class="btn btn-xs" id="opt-cancel-draft">Cancel</button>
        </div>
      `;
    } else if (tool === 'shape') {
      toolHtml = `
        <div class="opt-group">
          <label class="opt-label" for="opt-shape-kind">Shape</label>
          <select id="opt-shape-kind" class="field-select">
            ${(Object.keys(SHAPE_KIND_LABELS) as ShapeKind[])
              .map(
                (k) =>
                  `<option value="${k}" ${opts.shapeKind === k ? 'selected' : ''}>${escapeHtml(SHAPE_KIND_LABELS[k])}</option>`,
              )
              .join('')}
          </select>
        </div>
        <div class="opt-group">
          <label class="opt-label" for="opt-fill-pattern">Pattern</label>
          <select id="opt-fill-pattern" class="field-select">
            ${(Object.keys(FILL_PATTERN_LABELS) as FillPattern[])
              .map(
                (p) =>
                  `<option value="${p}" ${opts.fillPattern === p ? 'selected' : ''}>${escapeHtml(FILL_PATTERN_LABELS[p])}</option>`,
              )
              .join('')}
          </select>
        </div>
        <span class="opt-hint">Drag across the fabric to draw shape fill.</span>
      `;
    } else if (tool === 'path') {
      toolHtml = `
        <div class="opt-group">
          <label class="opt-label" for="opt-path-closed">Output</label>
          <select id="opt-path-closed" class="field-select">
            <option value="closed" ${opts.pathClosed ? 'selected' : ''}>Closed Tatami Fill</option>
            <option value="open" ${!opts.pathClosed ? 'selected' : ''}>Open Running Path</option>
          </select>
        </div>
        ${
          opts.pathClosed
            ? `
          <div class="opt-group">
            <label class="opt-label" for="opt-path-pattern">Pattern</label>
            <select id="opt-path-pattern" class="field-select">
              ${(Object.keys(FILL_PATTERN_LABELS) as FillPattern[])
                .map(
                  (p) =>
                    `<option value="${p}" ${opts.fillPattern === p ? 'selected' : ''}>${escapeHtml(FILL_PATTERN_LABELS[p])}</option>`,
                )
                .join('')}
            </select>
          </div>
        `
            : `
          <div class="opt-group">
            <label class="opt-label" for="opt-path-runstyle">Run Style</label>
            <select id="opt-path-runstyle" class="field-select">
              ${(Object.keys(RUN_STYLE_LABELS) as RunStyle[])
                .map(
                  (r) =>
                    `<option value="${r}" ${opts.runStyle === r ? 'selected' : ''}>${escapeHtml(RUN_STYLE_LABELS[r])}</option>`,
                )
                .join('')}
            </select>
          </div>
        `
        }
        <span class="opt-hint" id="opt-draft-count"></span>
        <div class="opt-group">
          <button type="button" class="btn btn-primary btn-xs" id="opt-finish-draft">Finish (Enter)</button>
          <button type="button" class="btn btn-xs" id="opt-cancel-draft">Cancel</button>
        </div>
      `;
    } else if (tool === 'freehand') {
      toolHtml = `
        <div class="opt-group">
          <label class="opt-label" for="opt-free-style">Stitch Style</label>
          <select id="opt-free-style" class="field-select">
            ${(Object.keys(RUN_STYLE_LABELS) as RunStyle[])
              .map(
                (r) =>
                  `<option value="${r}" ${opts.runStyle === r ? 'selected' : ''}>${escapeHtml(RUN_STYLE_LABELS[r])}</option>`,
              )
              .join('')}
          </select>
        </div>
        <div class="opt-group">
          <label class="opt-label" for="opt-free-width">Width (mm)</label>
          <input id="opt-free-width" class="field-input field-input--mono field-input--narrow" type="number" min="0.8" max="8" step="0.2" value="${opts.runWidthMm}" />
        </div>
        <span class="opt-hint">Sketch smoothly across the hoop to place a stitched stroke.</span>
      `;
    } else if (tool === 'text') {
      toolHtml = `
        <div class="opt-group">
          <label class="opt-label" for="opt-text-str">Text</label>
          <input id="opt-text-str" class="field-input field-input--text" type="text" maxlength="48" value="${escapeHtml(opts.textContent)}" placeholder="ATELIER" />
        </div>
        <div class="opt-group">
          <label class="opt-label" for="opt-text-font">Font</label>
          <select id="opt-text-font" class="field-select">
            ${store.fonts
              .map(
                (f) =>
                  `<option value="${escapeHtml(f.id)}" ${f.id === opts.textFontId ? 'selected' : ''}>${escapeHtml(f.name)}</option>`,
              )
              .join('')}
          </select>
        </div>
        <div class="opt-group">
          <label class="opt-label" for="opt-text-height">Height (mm)</label>
          <input id="opt-text-height" class="field-input field-input--mono field-input--narrow" type="number" min="4" max="60" step="1" value="${opts.textHeightMm}" />
        </div>
        <div class="opt-group">
          <label class="opt-label" for="opt-text-mode">Stitch</label>
          <select id="opt-text-mode" class="field-select">
            <option value="satin" ${opts.textStitchMode === 'satin' ? 'selected' : ''}>Satin</option>
            <option value="running" ${opts.textStitchMode === 'running' ? 'selected' : ''}>Running</option>
            <option value="triple_bean" ${opts.textStitchMode === 'triple_bean' ? 'selected' : ''}>Triple Bean</option>
          </select>
        </div>
        <div class="opt-group">
          <label class="opt-label" for="opt-text-env">Envelope</label>
          <select id="opt-text-env" class="field-select">
            <option value="straight" ${opts.textEnvelopeType === 'straight' ? 'selected' : ''}>Straight</option>
            <option value="arc_up" ${opts.textEnvelopeType === 'arc_up' ? 'selected' : ''}>Arc Up</option>
            <option value="arc_down" ${opts.textEnvelopeType === 'arc_down' ? 'selected' : ''}>Arc Down</option>
            <option value="circle" ${opts.textEnvelopeType === 'circle' ? 'selected' : ''}>Circle</option>
            <option value="wave" ${opts.textEnvelopeType === 'wave' ? 'selected' : ''}>Wave</option>
            <option value="pennant" ${opts.textEnvelopeType === 'pennant' ? 'selected' : ''}>Pennant</option>
          </select>
        </div>
        <button type="button" class="btn btn-primary btn-xs" id="opt-place-text">Add Lettering</button>
      `;
    } else if (tool === 'motif') {
      toolHtml = `
        <div class="opt-group">
          <label class="opt-label" for="opt-motif-id">Motif (${store.motifs.length})</label>
          <select id="opt-motif-id" class="field-select">
            ${buildMotifOptionsHtml(opts.motifId)}
          </select>
        </div>
        <div class="opt-group">
          <label class="opt-label" for="opt-motif-scale">Scale</label>
          <input id="opt-motif-scale" class="field-input field-input--mono field-input--narrow" type="number" min="0.2" max="4" step="0.1" value="${opts.motifScale}" />
        </div>
        <div class="opt-group">
          <label class="opt-label" for="opt-motif-rot">Rot (°)</label>
          <input id="opt-motif-rot" class="field-input field-input--mono field-input--narrow" type="number" min="-180" max="180" step="5" value="${opts.motifRotationDeg}" />
        </div>
        <button type="button" class="btn btn-primary btn-xs" id="opt-stamp-center">Stamp Center</button>
      `;
    } else if (tool === 'angle') {
      const sel = store.getSelectedObject();
      toolHtml = `
        <div class="opt-group">
          <span class="opt-label">Stitch Angle</span>
          <span class="opt-hint" id="opt-angle-status">${
            sel && sel.geometry.kind === 'fill'
              ? `${escapeHtml(sel.name)} · Current angle ${Math.round(sel.params.angle_deg)}° — drag across fill to rotate sheen.`
              : 'Click and drag a direction line across any Tatami fill to set its stitch grain angle.'
          }</span>
        </div>
      `;
    }

    optionsEl.innerHTML = threadChipHtml + toolHtml;

    // Bind handlers cleanly
    optionsEl.querySelector('#opt-thread-chip')?.addEventListener('click', () => {
      store.openModal('thread-picker', 'active');
    });
    optionsEl.querySelector('#opt-dup')?.addEventListener('click', () => {
      if (store.selectedObjectId) store.duplicateObject(store.selectedObjectId);
    });
    optionsEl.querySelector('#opt-del')?.addEventListener('click', () => {
      if (store.selectedObjectId) store.deleteObject(store.selectedObjectId);
    });
    optionsEl.querySelector('#opt-satin-mode')?.addEventListener('change', (e) => {
      controller.cancelActiveDraft();
      store.updateToolOptions({ satinMode: (e.target as HTMLSelectElement).value as SatinDrawMode });
    });
    optionsEl.querySelector('#opt-satin-width')?.addEventListener('input', (e) => {
      const val = parseFloat((e.target as HTMLInputElement).value);
      if (Number.isFinite(val)) store.updateToolOptions({ satinWidthMm: Math.max(1.2, Math.min(12, val)) });
    });
    optionsEl.querySelector('#opt-finish-draft')?.addEventListener('click', () => controller.finishActiveDraft());
    optionsEl.querySelector('#opt-cancel-draft')?.addEventListener('click', () => controller.cancelActiveDraft());
    optionsEl.querySelector('#opt-shape-kind')?.addEventListener('change', (e) => {
      store.updateToolOptions({ shapeKind: (e.target as HTMLSelectElement).value as ShapeKind });
    });
    optionsEl.querySelector('#opt-fill-pattern')?.addEventListener('change', (e) => {
      store.updateToolOptions({ fillPattern: (e.target as HTMLSelectElement).value as FillPattern });
    });
    optionsEl.querySelector('#opt-path-closed')?.addEventListener('change', (e) => {
      store.updateToolOptions({ pathClosed: (e.target as HTMLSelectElement).value === 'closed' });
    });
    optionsEl.querySelector('#opt-path-pattern')?.addEventListener('change', (e) => {
      store.updateToolOptions({ fillPattern: (e.target as HTMLSelectElement).value as FillPattern });
    });
    optionsEl.querySelector('#opt-path-runstyle')?.addEventListener('change', (e) => {
      store.updateToolOptions({ runStyle: (e.target as HTMLSelectElement).value as RunStyle });
    });
    optionsEl.querySelector('#opt-free-style')?.addEventListener('change', (e) => {
      store.updateToolOptions({ runStyle: (e.target as HTMLSelectElement).value as RunStyle });
    });
    optionsEl.querySelector('#opt-free-width')?.addEventListener('input', (e) => {
      const val = parseFloat((e.target as HTMLInputElement).value);
      if (Number.isFinite(val)) store.updateToolOptions({ runWidthMm: Math.max(0.8, Math.min(8, val)) });
    });
    optionsEl.querySelector('#opt-text-str')?.addEventListener('input', (e) => {
      store.toolOptions.textContent = (e.target as HTMLInputElement).value;
    });
    optionsEl.querySelector('#opt-text-font')?.addEventListener('change', (e) => {
      store.updateToolOptions({ textFontId: (e.target as HTMLSelectElement).value });
    });
    optionsEl.querySelector('#opt-text-height')?.addEventListener('input', (e) => {
      const val = parseFloat((e.target as HTMLInputElement).value);
      if (Number.isFinite(val)) store.toolOptions.textHeightMm = Math.max(4, Math.min(60, val));
    });
    optionsEl.querySelector('#opt-text-mode')?.addEventListener('change', (e) => {
      store.updateToolOptions({ textStitchMode: (e.target as HTMLSelectElement).value as TextStitchMode });
    });
    optionsEl.querySelector('#opt-text-env')?.addEventListener('change', (e) => {
      store.updateToolOptions({ textEnvelopeType: (e.target as HTMLSelectElement).value as TextEnvelope['type'] });
    });
    optionsEl.querySelector('#opt-place-text')?.addEventListener('click', () => {
      controller.placeTextAt({ x: 0, y: 0 });
    });
    optionsEl.querySelector('#opt-motif-id')?.addEventListener('change', (e) => {
      store.updateToolOptions({ motifId: (e.target as HTMLSelectElement).value });
    });
    optionsEl.querySelector('#opt-motif-scale')?.addEventListener('input', (e) => {
      const val = parseFloat((e.target as HTMLInputElement).value);
      if (Number.isFinite(val)) store.toolOptions.motifScale = Math.max(0.2, Math.min(4, val));
    });
    optionsEl.querySelector('#opt-motif-rot')?.addEventListener('input', (e) => {
      const val = parseFloat((e.target as HTMLInputElement).value);
      if (Number.isFinite(val)) store.toolOptions.motifRotationDeg = Math.max(-180, Math.min(180, val));
    });
    optionsEl.querySelector('#opt-stamp-center')?.addEventListener('click', () => {
      controller.stampMotifAt({ x: 0, y: 0 });
    });
  }

  function updateDynamicOptionsBindings(): void {
    const activeThread = store.getActiveThread();
    const dot = optionsEl.querySelector<HTMLElement>('#opt-thread-dot');
    const name = optionsEl.querySelector<HTMLElement>('#opt-thread-name');
    if (dot) dot.style.background = activeThread.hex;
    if (name) name.textContent = `${activeThread.code} ${activeThread.name}`;

    const draftEl = optionsEl.querySelector<HTMLElement>('#opt-draft-count');
    if (draftEl) {
      const count = controller.getDraftPointCount();
      if (store.activeTool === 'satin') {
        if (store.toolOptions.satinMode === 'paired') {
          const nextSide = count % 2 === 0 ? 'Left rail' : 'Right rail';
          draftEl.textContent =
            count === 0
              ? 'Click alternating Left / Right rail points. Double-click or Enter finishes.'
              : `${count} points placed · Next click: ${nextSide}`;
        } else {
          draftEl.textContent =
            count === 0
              ? 'Click points along the centerline ribbon. Double-click or Enter finishes.'
              : `${count} centerline points placed`;
        }
      } else if (store.activeTool === 'path') {
        draftEl.textContent =
          count === 0
            ? 'Click vertices to trace a polygon. Double-click or Enter finishes.'
            : `${count} vertices placed`;
      }
    }

    const angleStatus = optionsEl.querySelector<HTMLElement>('#opt-angle-status');
    if (angleStatus) {
      const sel = store.getSelectedObject();
      angleStatus.textContent =
        sel && sel.geometry.kind === 'fill'
          ? `${sel.name} · Current angle ${Math.round(sel.params.angle_deg)}° — drag across fill to rotate sheen.`
          : 'Click and drag a direction line across any Tatami fill to set its stitch grain angle.';
    }
  }

  function update(): void {
    railEl.querySelectorAll<HTMLButtonElement>('[data-tool]').forEach((btn) => {
      const active = btn.dataset.tool === store.activeTool;
      btn.classList.toggle('is-active', active);
      btn.setAttribute('aria-pressed', active ? 'true' : 'false');
    });

    const optsKey = [
      store.activeTool,
      store.toolOptions.satinMode,
      store.toolOptions.pathClosed ? '1' : '0',
      store.activeTool === 'select' ? store.selectedObjectId ?? '' : '',
    ].join(':');

    if (optsKey !== lastOptionsKey) {
      lastOptionsKey = optsKey;
      renderOptionsStrip();
    }
    updateDynamicOptionsBindings();
  }

  update();
  return { update };
}
