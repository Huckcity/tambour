import type {
  CanvasRendererApi,
  FabricType,
  FillPattern,
  Point,
  RunStyle,
  StitchObject,
  TextEnvelope,
  TextStitchMode,
  UnderlayKind,
} from '../types';
import { buildEnvelopeFromType, type InspectorTab, type StudioStore } from '../state/store';
import {
  clamp,
  cloneDoc,
  escapeHtml,
  FILL_PATTERN_LABELS,
  formatNumber,
  formatTimeMinutes,
  RUN_STYLE_LABELS,
  THREAD_BRAND_LABELS,
} from '../state/utils';
import type { StitchSimulator } from '../tools/simulator';
import { ICONS } from './icons';

export interface InspectorController {
  update(): void;
}

const UNDERLAY_OPTIONS: Array<{ id: UnderlayKind; label: string }> = [
  { id: 'center_run', label: 'Center Run' },
  { id: 'edge_run', label: 'Edge Run' },
  { id: 'zig_zag', label: 'Zig-Zag' },
  { id: 'double_zig_zag', label: 'Double Zig-Zag' },
  { id: 'tatami', label: 'Tatami' },
  { id: 'contour', label: 'Contour' },
];

export function mountInspector(
  paneEl: HTMLElement,
  renderer: CanvasRendererApi,
  store: StudioStore,
  simulator: StitchSimulator,
): InspectorController {
  paneEl.innerHTML = `
    <div class="inspector-tabs" role="tablist" aria-label="Inspector sections">
      <button type="button" class="inspector-tab-btn" role="tab" data-tab="stitch">Stitch</button>
      <button type="button" class="inspector-tab-btn" role="tab" data-tab="sequence">Sequence</button>
      <button type="button" class="inspector-tab-btn" role="tab" data-tab="checks">
        Checks <span id="checks-badge" class="tab-badge tab-badge--ok">0</span>
      </button>
      <button type="button" class="inspector-tab-btn" role="tab" data-tab="multihoop">Multi-Hoop</button>
    </div>
    <div class="inspector-body" id="inspector-body"></div>
  `;

  const bodyEl = paneEl.querySelector<HTMLElement>('#inspector-body')!;
  const checksBadge = paneEl.querySelector<HTMLElement>('#checks-badge')!;

  paneEl.querySelectorAll<HTMLButtonElement>('[data-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      store.setRightTab(btn.dataset.tab as InspectorTab);
    });
  });

  let lastStructKey = '';
  let dragSourceIndex: number | null = null;

  function buildMotifSelectOptions(selectedId: string): string {
    const groups = new Map<string, typeof store.motifs>();
    for (const m of store.motifs) {
      const cat = m.category || 'Motifs';
      const arr = groups.get(cat) ?? [];
      arr.push(m);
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

  function mutateSelected(mutator: (obj: StitchObject) => void, recordUndo = true): void {
    const selId = store.selectedObjectId;
    if (!selId) return;
    store.mutateDoc(
      (draft) => {
        const obj = draft.objects.find((o) => o.id === selId);
        if (obj) mutator(obj);
      },
      { recordUndo },
    );
  }

  function bindLiveInput(
    selector: string,
    onValue: (el: HTMLInputElement) => void,
  ): void {
    const el = bodyEl.querySelector<HTMLInputElement>(selector);
    if (!el) return;
    let preSnapshot: ReturnType<typeof cloneDoc> | null = null;
    const capture = () => {
      preSnapshot = cloneDoc(store.doc);
    };
    el.addEventListener('pointerdown', capture);
    el.addEventListener('focus', capture);
    el.addEventListener('input', () => {
      if (preSnapshot) {
        store.pushUndoSnapshot(preSnapshot);
        preSnapshot = null;
      }
      onValue(el);
    });
  }

  function focusLocationOnCanvas(pt: Point | null): void {
    if (pt) {
      renderer.setCamera({
        centerX: pt.x,
        centerY: pt.y,
        pxPerMm: Math.max(renderer.camera.pxPerMm, 9),
      });
    }
    store.setViewMode('density');
    store.toggleMobileInspector(false);
    store.emit({ docChanged: false, overlayChanged: true, uiChanged: true, fitHoopRequested: false });
  }

  function renderStitchTab(): void {
    const sel = store.getSelectedObject();
    const currentFabricPreset =
      store.fabricPresets.find((p) => p.fabric === store.doc.fabric) ?? store.fabricPresets[0];

    let selectedHtml = '';
    if (!sel) {
      selectedHtml = `
        <section class="insp-card">
          <div class="insp-card-header">
            <h2 class="insp-card-title">Active Object</h2>
          </div>
          <p class="insp-empty-hint">
            Choose a starter pattern, drop an SVG or PNG to auto-digitize, click an object on the fabric, or select the Satin tool (S) to draw your first rail.
          </p>
        </section>
      `;
    } else {
      const thread = store.getThreadById(sel.thread_id);
      const p = sel.params;
      const g = sel.geometry;

      let geomHtml = '';
      if (g.kind === 'fill') {
        const showWave = g.pattern === 'wave' || g.pattern === 'ripple';
        geomHtml = `
          <div class="form-row form-row--full">
            <label class="form-label" for="insp-fill-pattern">Fill Pattern</label>
            <select id="insp-fill-pattern" class="field-select">
              ${(Object.keys(FILL_PATTERN_LABELS) as FillPattern[])
                .map(
                  (pat) =>
                    `<option value="${pat}" ${g.pattern === pat ? 'selected' : ''}>${escapeHtml(FILL_PATTERN_LABELS[pat])}</option>`,
                )
                .join('')}
            </select>
          </div>
          <div class="form-row form-row--full">
            <span class="form-label">Stitch Angle (Grain Direction)</span>
            <div class="angle-dial-row">
              <div class="angle-dial" id="insp-angle-dial" title="Drag around dial to rotate stitch grain">
                <svg viewBox="0 0 60 60" aria-hidden="true">
                  <circle cx="30" cy="30" r="25" fill="none" stroke="#3A404D" stroke-width="1.5" stroke-dasharray="3 2.5"/>
                  <g id="insp-angle-needle" transform="rotate(${-p.angle_deg} 30 30)">
                    <line x1="10" y1="30" x2="50" y2="30" stroke="#D49B42" stroke-width="2.2" stroke-linecap="round"/>
                    <circle cx="48" cy="30" r="3.5" fill="#D49B42"/>
                  </g>
                  <circle cx="30" cy="30" r="2.5" fill="#F5F0E6"/>
                </svg>
              </div>
              <div style="flex:1; display:flex; flex-direction:column; gap:4px;">
                <input id="insp-angle-num" class="field-input field-input--mono" type="number" min="0" max="179" step="1" value="${Math.round(p.angle_deg)}" aria-label="Stitch angle degrees" />
                <span style="font-size:11px; color:var(--ink-muted)">Degrees (0° horizontal · 90° vertical)</span>
              </div>
            </div>
          </div>
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-density">Density</label>
              <span class="form-value" data-readout="density">${p.density_mm.toFixed(2)} mm</span>
            </div>
            <input id="insp-density" class="range-input" type="range" min="0.28" max="1.20" step="0.02" value="${p.density_mm}" />
          </div>
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-stitch-len">Stitch Len</label>
              <span class="form-value" data-readout="stitch_len">${p.stitch_length_mm.toFixed(1)} mm</span>
            </div>
            <input id="insp-stitch-len" class="range-input" type="range" min="1.5" max="6.0" step="0.1" value="${p.stitch_length_mm}" />
          </div>
          <div class="form-row form-row--full">
            <label class="form-label" for="insp-stagger">Row Stagger Offset</label>
            <select id="insp-stagger" class="field-select">
              <option value="0.25" ${Math.abs(p.stagger_offset - 0.25) < 0.04 ? 'selected' : ''}>Quarter Stagger (0.25)</option>
              <option value="0.33" ${Math.abs(p.stagger_offset - 0.33) < 0.05 ? 'selected' : ''}>Classic Tatami (0.33)</option>
              <option value="0.50" ${Math.abs(p.stagger_offset - 0.5) < 0.05 ? 'selected' : ''}>Brick Offset (0.50)</option>
            </select>
          </div>
          ${
            showWave
              ? `
            <div class="form-row">
              <div class="form-label-row">
                <label class="form-label" for="insp-wave-amp">Wave Amp</label>
                <span class="form-value" data-readout="wave_amp">${p.wave_amplitude_mm.toFixed(1)} mm</span>
              </div>
              <input id="insp-wave-amp" class="range-input" type="range" min="0.5" max="8.0" step="0.1" value="${p.wave_amplitude_mm}" />
            </div>
            <div class="form-row">
              <div class="form-label-row">
                <label class="form-label" for="insp-wave-period">Wave Period</label>
                <span class="form-value" data-readout="wave_period">${p.wave_period_mm.toFixed(1)} mm</span>
              </div>
              <input id="insp-wave-period" class="range-input" type="range" min="4.0" max="32.0" step="0.5" value="${p.wave_period_mm}" />
            </div>
          `
              : ''
          }
        `;
      } else if (g.kind === 'satin') {
        geomHtml = `
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-density">Density</label>
              <span class="form-value" data-readout="density">${p.density_mm.toFixed(2)} mm</span>
            </div>
            <input id="insp-density" class="range-input" type="range" min="0.28" max="1.00" step="0.02" value="${p.density_mm}" />
          </div>
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-autosplit">Auto-Split</label>
              <span class="form-value" data-readout="auto_split">${p.auto_split_mm > 0 ? `${p.auto_split_mm.toFixed(1)} mm` : 'Off'}</span>
            </div>
            <input id="insp-autosplit" class="range-input" type="range" min="0" max="12" step="0.5" value="${p.auto_split_mm}" />
          </div>
          <label class="check-row form-row--full">
            <input id="insp-short-corners" type="checkbox" ${p.short_stitch_corners ? 'checked' : ''} />
            <span>Short-stitch inner corners (prevents thread pile-up)</span>
          </label>
        `;
      } else if (g.kind === 'run') {
        geomHtml = `
          <div class="form-row form-row--full">
            <label class="form-label" for="insp-run-style">Run Style</label>
            <select id="insp-run-style" class="field-select">
              ${(Object.keys(RUN_STYLE_LABELS) as RunStyle[])
                .map(
                  (rs) =>
                    `<option value="${rs}" ${g.style === rs ? 'selected' : ''}>${escapeHtml(RUN_STYLE_LABELS[rs])}</option>`,
                )
                .join('')}
            </select>
          </div>
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-run-width">Width</label>
              <span class="form-value" data-readout="run_width">${g.width_mm.toFixed(1)} mm</span>
            </div>
            <input id="insp-run-width" class="range-input" type="range" min="0.8" max="8.0" step="0.2" value="${g.width_mm}" />
          </div>
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-stitch-len">Stitch Len</label>
              <span class="form-value" data-readout="stitch_len">${p.stitch_length_mm.toFixed(1)} mm</span>
            </div>
            <input id="insp-stitch-len" class="range-input" type="range" min="1.0" max="6.0" step="0.1" value="${p.stitch_length_mm}" />
          </div>
          ${
            g.style === 'motif_run'
              ? `
            <div class="form-row form-row--full">
              <label class="form-label" for="insp-run-motif">Run Motif</label>
              <select id="insp-run-motif" class="field-select">
                ${buildMotifSelectOptions(p.motif_id ?? store.motifs[0]?.id ?? '')}
              </select>
            </div>
          `
              : ''
          }
        `;
      } else if (g.kind === 'text') {
        const env = g.envelope;
        let envParamHtml = '';
        if (env.type === 'arc_up' || env.type === 'arc_down' || env.type === 'circle') {
          envParamHtml = `
            <div class="form-row form-row--full">
              <div class="form-label-row">
                <label class="form-label" for="insp-env-radius">Arc / Circle Radius</label>
                <span class="form-value" data-readout="env_radius">${env.radius_mm.toFixed(0)} mm</span>
              </div>
              <input id="insp-env-radius" class="range-input" type="range" min="14" max="120" step="1" value="${env.radius_mm}" />
            </div>
          `;
        } else if (env.type === 'wave') {
          envParamHtml = `
            <div class="form-row">
              <div class="form-label-row">
                <label class="form-label" for="insp-env-amp">Wave Amp</label>
                <span class="form-value" data-readout="env_amp">${env.amplitude_mm.toFixed(1)} mm</span>
              </div>
              <input id="insp-env-amp" class="range-input" type="range" min="1" max="16" step="0.5" value="${env.amplitude_mm}" />
            </div>
            <div class="form-row">
              <div class="form-label-row">
                <label class="form-label" for="insp-env-cycles">Cycles</label>
                <span class="form-value" data-readout="env_cycles">${env.cycles.toFixed(1)}</span>
              </div>
              <input id="insp-env-cycles" class="range-input" type="range" min="0.5" max="4" step="0.25" value="${env.cycles}" />
            </div>
          `;
        } else if (env.type === 'pennant') {
          envParamHtml = `
            <div class="form-row form-row--full">
              <div class="form-label-row">
                <label class="form-label" for="insp-env-taper">Pennant Taper</label>
                <span class="form-value" data-readout="env_taper">${Math.round(env.taper * 100)}%</span>
              </div>
              <input id="insp-env-taper" class="range-input" type="range" min="0.1" max="0.85" step="0.05" value="${env.taper}" />
            </div>
          `;
        }

        const fontMeta = store.fonts.find((f) => f.id === g.font_id);

        geomHtml = `
          <div class="form-row form-row--full">
            <label class="form-label" for="insp-text-val">Lettering Text</label>
            <input id="insp-text-val" class="field-input" type="text" maxlength="64" value="${escapeHtml(g.text)}" />
          </div>
          <div class="form-row form-row--full">
            <label class="form-label" for="insp-text-font">Stitch Font</label>
            <select id="insp-text-font" class="field-select">
              ${store.fonts
                .map(
                  (f) =>
                    `<option value="${escapeHtml(f.id)}" ${f.id === g.font_id ? 'selected' : ''}>${escapeHtml(f.name)} (${f.min_height_mm}–${f.max_height_mm} mm)</option>`,
                )
                .join('')}
            </select>
            ${
              fontMeta
                ? `<span style="font-size:11px; color:var(--ink-muted)">${escapeHtml(fontMeta.description)}</span>`
                : ''
            }
          </div>
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-text-height">Height</label>
              <span class="form-value" data-readout="text_height">${g.height_mm.toFixed(1)} mm</span>
            </div>
            <input id="insp-text-height" class="range-input" type="range" min="4" max="60" step="0.5" value="${g.height_mm}" />
          </div>
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-text-spacing">Spacing</label>
              <span class="form-value" data-readout="text_spacing">${g.letter_spacing_mm.toFixed(1)} mm</span>
            </div>
            <input id="insp-text-spacing" class="range-input" type="range" min="-1" max="8" step="0.2" value="${g.letter_spacing_mm}" />
          </div>
          <div class="form-row">
            <label class="form-label" for="insp-text-mode">Stitch Mode</label>
            <select id="insp-text-mode" class="field-select">
              <option value="satin" ${g.stitch_mode === 'satin' ? 'selected' : ''}>Satin</option>
              <option value="running" ${g.stitch_mode === 'running' ? 'selected' : ''}>Running</option>
              <option value="triple_bean" ${g.stitch_mode === 'triple_bean' ? 'selected' : ''}>Triple Bean</option>
            </select>
          </div>
          <div class="form-row">
            <label class="form-label" for="insp-text-env">Envelope</label>
            <select id="insp-text-env" class="field-select">
              <option value="straight" ${env.type === 'straight' ? 'selected' : ''}>Straight</option>
              <option value="arc_up" ${env.type === 'arc_up' ? 'selected' : ''}>Arc Up</option>
              <option value="arc_down" ${env.type === 'arc_down' ? 'selected' : ''}>Arc Down</option>
              <option value="circle" ${env.type === 'circle' ? 'selected' : ''}>Circle</option>
              <option value="wave" ${env.type === 'wave' ? 'selected' : ''}>Wave</option>
              <option value="pennant" ${env.type === 'pennant' ? 'selected' : ''}>Pennant</option>
            </select>
          </div>
          ${envParamHtml}
          <div class="form-row form-row--full">
            <div class="form-label-row">
              <label class="form-label" for="insp-text-rot">Rotation</label>
              <span class="form-value" data-readout="text_rot">${Math.round(g.rotation_deg)}°</span>
            </div>
            <input id="insp-text-rot" class="range-input" type="range" min="-180" max="180" step="1" value="${g.rotation_deg}" />
          </div>
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-density">Stitch Density</label>
              <span class="form-value" data-readout="density">${sel.params.density_mm.toFixed(2)} mm</span>
            </div>
            <input id="insp-density" class="range-input" type="range" min="0.28" max="0.90" step="0.02" value="${sel.params.density_mm}" />
          </div>
          <label class="check-item" style="align-self:end;">
            <input type="checkbox" id="insp-short-corners" ${sel.params.short_stitch_corners ? 'checked' : ''} />
            <span>Short-stitch corners</span>
          </label>
        `;
      } else if (g.kind === 'motif') {
        geomHtml = `
          <div class="form-row form-row--full">
            <label class="form-label" for="insp-motif-id">Built-In Motif</label>
            <select id="insp-motif-id" class="field-select">
              ${buildMotifSelectOptions(g.motif_id)}
            </select>
          </div>
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-motif-scale">Scale</label>
              <span class="form-value" data-readout="motif_scale">${g.scale.toFixed(2)}×</span>
            </div>
            <input id="insp-motif-scale" class="range-input" type="range" min="0.2" max="4.0" step="0.05" value="${g.scale}" />
          </div>
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-motif-rot">Rotation</label>
              <span class="form-value" data-readout="motif_rot">${Math.round(g.rotation_deg)}°</span>
            </div>
            <input id="insp-motif-rot" class="range-input" type="range" min="-180" max="180" step="1" value="${g.rotation_deg}" />
          </div>
        `;
      } else {
        geomHtml = `
          <p class="insp-empty-hint form-row--full">
            Imported raw stitch block (${formatNumber(g.points.length)} needle points). You can change its thread color, move it, toggle lock/visibility, or reorder its stop sequence.
          </p>
        `;
      }

      selectedHtml = `
        <section class="insp-card">
          <div class="insp-card-header">
            <h2 class="insp-card-title">${escapeHtml(g.kind.replace('_', ' '))} Object</h2>
            <div class="btn-group">
              <button type="button" class="row-icon-btn ${sel.visible ? '' : 'is-off'}" id="insp-toggle-vis" title="${sel.visible ? 'Hide object' : 'Show object'}" aria-label="Toggle visibility">
                ${sel.visible ? ICONS.eye : ICONS.eyeOff}
              </button>
              <button type="button" class="row-icon-btn" id="insp-toggle-lock" title="${sel.locked ? 'Unlock object' : 'Lock object'}" aria-label="Toggle lock">
                ${sel.locked ? ICONS.lock : ICONS.unlock}
              </button>
              <button type="button" class="row-icon-btn" id="insp-dup-obj" title="Duplicate (Ctrl/Cmd+D)" aria-label="Duplicate object">
                ${ICONS.copy}
              </button>
              <button type="button" class="row-icon-btn" id="insp-del-obj" title="Delete (Del)" aria-label="Delete object">
                ${ICONS.trash}
              </button>
            </div>
          </div>

          <div class="form-row">
            <label class="form-label" for="insp-obj-name">Object Name</label>
            <input id="insp-obj-name" class="field-input" type="text" maxlength="64" value="${escapeHtml(sel.name)}" />
          </div>

          <div class="form-row">
            <div class="form-label-row">
              <span class="form-label">Thread Spool</span>
              <button type="button" class="btn btn-xs" id="insp-open-catalog">6-Brand Catalog</button>
            </div>
            <div style="display:flex; align-items:center; gap:9px; padding:6px 8px; background:var(--bg-shell); border:1px solid var(--border-seam); border-radius:var(--radius-sm);">
              <span class="spool-dot spool-dot--lg" id="insp-thread-dot" style="background:${escapeHtml(thread.hex)}"></span>
              <div style="min-width:0; flex:1;">
                <div style="font-weight:600; font-size:12.5px; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;" id="insp-thread-name">${escapeHtml(thread.name)}</div>
                <div style="font-family:var(--font-mono); font-size:11px; color:var(--ink-muted);" id="insp-thread-code">${escapeHtml(THREAD_BRAND_LABELS[thread.brand])} · #${escapeHtml(thread.code)}</div>
              </div>
            </div>
            <div class="palette-quick-row" aria-label="Project thread palette">
              ${store.doc.palette
                .map(
                  (t) => `
                <button
                  type="button"
                  class="swatch-dot-btn ${t.id === sel.thread_id ? 'is-active' : ''}"
                  data-quick-thread="${escapeHtml(t.id)}"
                  style="background:${escapeHtml(t.hex)}"
                  title="${escapeHtml(t.code)} ${escapeHtml(t.name)}"
                  aria-label="Assign ${escapeHtml(t.name)}"
                ></button>
              `,
                )
                .join('')}
            </div>
          </div>

          <div class="form-grid">${geomHtml}</div>
        </section>

        <section class="insp-card">
          <div class="insp-card-header">
            <h2 class="insp-card-title">Stitch Physics & Underlay</h2>
          </div>
          <div class="form-row">
            <div class="form-label-row">
              <label class="form-label" for="insp-pull-comp">Pull Compensation</label>
              <span class="form-value" data-readout="pull_comp">${p.pull_comp_mm.toFixed(2)} mm</span>
            </div>
            <input id="insp-pull-comp" class="range-input" type="range" min="0" max="0.60" step="0.02" value="${p.pull_comp_mm}" />
          </div>
          <div class="form-row">
            <span class="form-label">Underlay Passes</span>
            <div class="checkbox-grid">
              ${UNDERLAY_OPTIONS.map(
                (u) => `
                <label class="check-row">
                  <input type="checkbox" data-underlay="${u.id}" ${p.underlay.includes(u.id) ? 'checked' : ''} />
                  <span>${u.label}</span>
                </label>
              `,
              ).join('')}
            </div>
          </div>
          <div class="checkbox-grid">
            <label class="check-row">
              <input id="insp-lock-stitches" type="checkbox" ${p.lock_stitches ? 'checked' : ''} />
              <span>Tie-in / Tie-off Locks</span>
            </label>
            <label class="check-row">
              <input id="insp-trim-after" type="checkbox" ${p.trim_after ? 'checked' : ''} />
              <span>Trim Thread After</span>
            </label>
          </div>
        </section>
      `;
    }

    const hoopFabricHtml = `
      <section class="insp-card">
        <div class="insp-card-header">
          <h2 class="insp-card-title">Hoop & Fabric Setup</h2>
        </div>
        <div class="form-row">
          <label class="form-label" for="insp-hoop-select">Embroidery Hoop</label>
          <select id="insp-hoop-select" class="field-select">
            ${store.hoops
              .map(
                (h) =>
                  `<option value="${escapeHtml(h.id)}" ${h.id === store.doc.hoop.id ? 'selected' : ''}>${escapeHtml(h.name)} — ${escapeHtml(h.brand)}</option>`,
              )
              .join('')}
          </select>
        </div>
        <div class="form-row">
          <label class="form-label" for="insp-fabric-select">Fabric Preset</label>
          <select id="insp-fabric-select" class="field-select">
            ${store.fabricPresets
              .map(
                (f) =>
                  `<option value="${escapeHtml(f.fabric)}" ${f.fabric === store.doc.fabric ? 'selected' : ''}>${escapeHtml(f.name)}</option>`,
              )
              .join('')}
          </select>
        </div>
        ${
          currentFabricPreset
            ? `
          <div class="stabilizer-note">
            <div style="display:flex; align-items:center; gap:7px; margin-bottom:4px; color:var(--ink); font-weight:600;">
              <span class="spool-dot spool-dot--sm" style="background:${escapeHtml(currentFabricPreset.bg_hex)}"></span>
              <span>${escapeHtml(currentFabricPreset.name)}</span>
              <span style="margin-left:auto; font-family:var(--font-mono); font-size:11px; color:var(--brass);">
                Pull ${currentFabricPreset.recommended_pull_comp_mm.toFixed(2)} mm · ${currentFabricPreset.recommended_density_mm.toFixed(2)} mm
              </span>
            </div>
            <div>Stabilizer: ${escapeHtml(currentFabricPreset.stabilizer_note)}</div>
          </div>
        `
            : ''
        }
        <button type="button" class="btn btn-primary btn-sm" id="insp-apply-fabric">
          Apply Fabric Tuning to All Objects
        </button>
      </section>
    `;

    bodyEl.innerHTML = selectedHtml + hoopFabricHtml;

    // Bind hoop & fabric handlers
    bodyEl.querySelector('#insp-hoop-select')?.addEventListener('change', (e) => {
      store.setHoop((e.target as HTMLSelectElement).value);
    });
    bodyEl.querySelector('#insp-fabric-select')?.addEventListener('change', (e) => {
      store.setFabric((e.target as HTMLSelectElement).value as FabricType);
    });
    bodyEl.querySelector('#insp-apply-fabric')?.addEventListener('click', () => {
      store.applyFabricTuning(store.doc.fabric);
    });

    if (!sel) return;

    // Object header actions
    bodyEl.querySelector('#insp-toggle-vis')?.addEventListener('click', () => {
      mutateSelected((o) => {
        o.visible = !o.visible;
      });
    });
    bodyEl.querySelector('#insp-toggle-lock')?.addEventListener('click', () => {
      mutateSelected((o) => {
        o.locked = !o.locked;
      });
    });
    bodyEl.querySelector('#insp-dup-obj')?.addEventListener('click', () => store.duplicateObject(sel.id));
    bodyEl.querySelector('#insp-del-obj')?.addEventListener('click', () => store.deleteObject(sel.id));
    bodyEl.querySelector('#insp-open-catalog')?.addEventListener('click', () => {
      store.openModal('thread-picker', 'selected');
    });

    bodyEl.querySelectorAll<HTMLButtonElement>('[data-quick-thread]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const tid = btn.dataset.quickThread!;
        mutateSelected((o) => {
          o.thread_id = tid;
        });
        store.activeThreadId = tid;
      });
    });

    bodyEl.querySelector('#insp-obj-name')?.addEventListener('change', (e) => {
      const val = (e.target as HTMLInputElement).value.trim() || sel.name;
      mutateSelected((o) => {
        o.name = val;
      });
    });

    // Interactive Stitch Angle Dial
    const dialEl = bodyEl.querySelector<HTMLElement>('#insp-angle-dial');
    if (dialEl) {
      let draggingDial = false;
      const updateDialFromPointer = (ev: PointerEvent, recordUndo: boolean) => {
        const rect = dialEl.getBoundingClientRect();
        const cx = rect.left + rect.width * 0.5;
        const cy = rect.top + rect.height * 0.5;
        const dx = ev.clientX - cx;
        const dy = -(ev.clientY - cy); // +Y up matches world stitch angle
        let deg = Math.round((Math.atan2(dy, dx) * 180) / Math.PI);
        if (deg < 0) deg += 180;
        if (deg >= 180) deg -= 180;
        mutateSelected((o) => {
          o.params.angle_deg = deg;
        }, recordUndo);
      };
      dialEl.addEventListener('pointerdown', (ev) => {
        draggingDial = true;
        dialEl.setPointerCapture(ev.pointerId);
        updateDialFromPointer(ev, true);
      });
      dialEl.addEventListener('pointermove', (ev) => {
        if (!draggingDial) return;
        updateDialFromPointer(ev, false);
      });
      dialEl.addEventListener('pointerup', () => {
        draggingDial = false;
      });
    }

    bindLiveInput('#insp-angle-num', (el) => {
      const v = parseFloat(el.value);
      if (Number.isFinite(v)) {
        mutateSelected((o) => {
          o.params.angle_deg = ((v % 180) + 180) % 180;
        }, false);
      }
    });

    bodyEl.querySelector('#insp-fill-pattern')?.addEventListener('change', (e) => {
      const pat = (e.target as HTMLSelectElement).value as FillPattern;
      mutateSelected((o) => {
        if (o.geometry.kind === 'fill') o.geometry.pattern = pat;
      });
    });

    bindLiveInput('#insp-density', (el) => {
      const v = clamp(parseFloat(el.value), 0.28, 1.2);
      mutateSelected((o) => {
        o.params.density_mm = v;
      }, false);
    });
    bindLiveInput('#insp-stitch-len', (el) => {
      const v = clamp(parseFloat(el.value), 1.0, 6.0);
      mutateSelected((o) => {
        o.params.stitch_length_mm = v;
      }, false);
    });
    bodyEl.querySelector('#insp-stagger')?.addEventListener('change', (e) => {
      const v = parseFloat((e.target as HTMLSelectElement).value);
      mutateSelected((o) => {
        o.params.stagger_offset = v;
      });
    });
    bindLiveInput('#insp-wave-amp', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        o.params.wave_amplitude_mm = v;
      }, false);
    });
    bindLiveInput('#insp-wave-period', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        o.params.wave_period_mm = v;
      }, false);
    });

    bindLiveInput('#insp-autosplit', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        o.params.auto_split_mm = v;
      }, false);
    });
    bodyEl.querySelector('#insp-short-corners')?.addEventListener('change', (e) => {
      const checked = (e.target as HTMLInputElement).checked;
      mutateSelected((o) => {
        o.params.short_stitch_corners = checked;
      });
    });

    bodyEl.querySelector('#insp-run-style')?.addEventListener('change', (e) => {
      const style = (e.target as HTMLSelectElement).value as RunStyle;
      mutateSelected((o) => {
        if (o.geometry.kind === 'run') {
          o.geometry.style = style;
          if (style === 'motif_run' && !o.params.motif_id) {
            o.params.motif_id = store.motifs[0]?.id ?? null;
          }
        }
      });
    });
    bindLiveInput('#insp-run-width', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        if (o.geometry.kind === 'run') o.geometry.width_mm = v;
      }, false);
    });
    bodyEl.querySelector('#insp-run-motif')?.addEventListener('change', (e) => {
      const mid = (e.target as HTMLSelectElement).value;
      mutateSelected((o) => {
        o.params.motif_id = mid;
      });
    });

    // Text geometry handlers
    bindLiveInput('#insp-text-val', (el) => {
      const val = el.value;
      mutateSelected((o) => {
        if (o.geometry.kind === 'text') o.geometry.text = val;
      }, false);
    });
    bodyEl.querySelector('#insp-text-font')?.addEventListener('change', (e) => {
      const fid = (e.target as HTMLSelectElement).value;
      mutateSelected((o) => {
        if (o.geometry.kind === 'text') o.geometry.font_id = fid;
      });
    });
    bindLiveInput('#insp-text-height', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        if (o.geometry.kind === 'text') o.geometry.height_mm = v;
      }, false);
    });
    bindLiveInput('#insp-text-spacing', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        if (o.geometry.kind === 'text') o.geometry.letter_spacing_mm = v;
      }, false);
    });
    bodyEl.querySelector('#insp-text-mode')?.addEventListener('change', (e) => {
      const mode = (e.target as HTMLSelectElement).value as TextStitchMode;
      mutateSelected((o) => {
        if (o.geometry.kind === 'text') o.geometry.stitch_mode = mode;
      });
    });
    bodyEl.querySelector('#insp-text-env')?.addEventListener('change', (e) => {
      const t = (e.target as HTMLSelectElement).value as TextEnvelope['type'];
      mutateSelected((o) => {
        if (o.geometry.kind === 'text') o.geometry.envelope = buildEnvelopeFromType(t);
      });
    });
    bindLiveInput('#insp-env-radius', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        if (
          o.geometry.kind === 'text' &&
          (o.geometry.envelope.type === 'arc_up' ||
            o.geometry.envelope.type === 'arc_down' ||
            o.geometry.envelope.type === 'circle')
        ) {
          o.geometry.envelope.radius_mm = v;
        }
      }, false);
    });
    bindLiveInput('#insp-env-amp', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        if (o.geometry.kind === 'text' && o.geometry.envelope.type === 'wave') {
          o.geometry.envelope.amplitude_mm = v;
        }
      }, false);
    });
    bindLiveInput('#insp-env-cycles', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        if (o.geometry.kind === 'text' && o.geometry.envelope.type === 'wave') {
          o.geometry.envelope.cycles = v;
        }
      }, false);
    });
    bindLiveInput('#insp-env-taper', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        if (o.geometry.kind === 'text' && o.geometry.envelope.type === 'pennant') {
          o.geometry.envelope.taper = v;
        }
      }, false);
    });
    bindLiveInput('#insp-text-rot', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        if (o.geometry.kind === 'text') o.geometry.rotation_deg = v;
      }, false);
    });

    // Motif handlers
    bodyEl.querySelector('#insp-motif-id')?.addEventListener('change', (e) => {
      const mid = (e.target as HTMLSelectElement).value;
      mutateSelected((o) => {
        if (o.geometry.kind === 'motif') o.geometry.motif_id = mid;
      });
    });
    bindLiveInput('#insp-motif-scale', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        if (o.geometry.kind === 'motif') o.geometry.scale = v;
      }, false);
    });
    bindLiveInput('#insp-motif-rot', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        if (o.geometry.kind === 'motif') o.geometry.rotation_deg = v;
      }, false);
    });

    // Shared Physics
    bindLiveInput('#insp-pull-comp', (el) => {
      const v = parseFloat(el.value);
      mutateSelected((o) => {
        o.params.pull_comp_mm = v;
      }, false);
    });
    bodyEl.querySelectorAll<HTMLInputElement>('[data-underlay]').forEach((cb) => {
      cb.addEventListener('change', () => {
        const u = cb.dataset.underlay as UnderlayKind;
        mutateSelected((o) => {
          const set = new Set<UnderlayKind>(o.params.underlay);
          if (cb.checked) set.add(u);
          else set.delete(u);
          o.params.underlay = Array.from(set);
        });
      });
    });
    bodyEl.querySelector('#insp-lock-stitches')?.addEventListener('change', (e) => {
      const checked = (e.target as HTMLInputElement).checked;
      mutateSelected((o) => {
        o.params.lock_stitches = checked;
      });
    });
    bodyEl.querySelector('#insp-trim-after')?.addEventListener('change', (e) => {
      const checked = (e.target as HTMLInputElement).checked;
      mutateSelected((o) => {
        o.params.trim_after = checked;
      });
    });
  }

  function updateStitchTabInPlace(): void {
    const sel = store.getSelectedObject();
    if (!sel) return;
    const p = sel.params;
    const g = sel.geometry;
    const thread = store.getThreadById(sel.thread_id);

    const setReadout = (key: string, text: string) => {
      const el = bodyEl.querySelector<HTMLElement>(`[data-readout="${key}"]`);
      if (el) el.textContent = text;
    };

    setReadout('density', `${p.density_mm.toFixed(2)} mm`);
    setReadout('stitch_len', `${p.stitch_length_mm.toFixed(1)} mm`);
    setReadout('wave_amp', `${p.wave_amplitude_mm.toFixed(1)} mm`);
    setReadout('wave_period', `${p.wave_period_mm.toFixed(1)} mm`);
    setReadout('auto_split', p.auto_split_mm > 0 ? `${p.auto_split_mm.toFixed(1)} mm` : 'Off');
    setReadout('pull_comp', `${p.pull_comp_mm.toFixed(2)} mm`);

    const needle = bodyEl.querySelector<SVGGElement>('#insp-angle-needle');
    if (needle) {
      needle.setAttribute('transform', `rotate(${-p.angle_deg} 30 30)`);
    }
    const angleNum = bodyEl.querySelector<HTMLInputElement>('#insp-angle-num');
    if (angleNum && document.activeElement !== angleNum) {
      angleNum.value = String(Math.round(p.angle_deg));
    }

    if (g.kind === 'run') {
      setReadout('run_width', `${g.width_mm.toFixed(1)} mm`);
    } else if (g.kind === 'text') {
      setReadout('text_height', `${g.height_mm.toFixed(1)} mm`);
      setReadout('text_spacing', `${g.letter_spacing_mm.toFixed(1)} mm`);
      setReadout('text_rot', `${Math.round(g.rotation_deg)}°`);
      if (g.envelope.type === 'arc_up' || g.envelope.type === 'arc_down' || g.envelope.type === 'circle') {
        setReadout('env_radius', `${g.envelope.radius_mm.toFixed(0)} mm`);
      } else if (g.envelope.type === 'wave') {
        setReadout('env_amp', `${g.envelope.amplitude_mm.toFixed(1)} mm`);
        setReadout('env_cycles', `${g.envelope.cycles.toFixed(1)}`);
      } else if (g.envelope.type === 'pennant') {
        setReadout('env_taper', `${Math.round(g.envelope.taper * 100)}%`);
      }
    } else if (g.kind === 'motif') {
      setReadout('motif_scale', `${g.scale.toFixed(2)}×`);
      setReadout('motif_rot', `${Math.round(g.rotation_deg)}°`);
    }

    const dot = bodyEl.querySelector<HTMLElement>('#insp-thread-dot');
    const nameEl = bodyEl.querySelector<HTMLElement>('#insp-thread-name');
    const codeEl = bodyEl.querySelector<HTMLElement>('#insp-thread-code');
    if (dot) dot.style.background = thread.hex;
    if (nameEl) nameEl.textContent = thread.name;
    if (codeEl) codeEl.textContent = `${THREAD_BRAND_LABELS[thread.brand]} · #${thread.code}`;
  }

  function renderSequenceTab(): void {
    const stops = store.plan.color_stops;
    const objects = store.doc.objects;

    bodyEl.innerHTML = `
      <section class="insp-card">
        <div class="insp-card-header">
          <h2 class="insp-card-title">Color Stops (${stops.length})</h2>
          <button type="button" class="btn btn-primary btn-xs" id="seq-optimize-btn">
            Optimize Sequence & Jumps
          </button>
        </div>
        ${
          stops.length === 0
            ? `<p class="insp-empty-hint">This project has no compiled color stops yet.</p>`
            : `<div class="color-stop-list">
                ${stops
                  .map(
                    (s) => `
                  <button type="button" class="color-stop-chip" data-stop-jump="${s.stop_index}" title="Jump simulator to color stop #${s.stop_index + 1}">
                    <span class="stop-index">#${s.stop_index + 1}</span>
                    <span class="spool-dot" style="background:${escapeHtml(s.thread.hex)}"></span>
                    <div class="stop-info">
                      <div class="stop-name">${escapeHtml(s.thread.name)}</div>
                      <div class="stop-meta">#${escapeHtml(s.thread.code)} · ${formatNumber(s.stitch_count)} st · ${s.thread_length_m.toFixed(1)} m</div>
                    </div>
                  </button>
                `,
                  )
                  .join('')}
              </div>`
        }
      </section>

      <section class="insp-card">
        <div class="insp-card-header">
          <h2 class="insp-card-title">Stitch Objects (${objects.length})</h2>
          <span style="font-size:11px; color:var(--ink-muted)">Drag to reorder</span>
        </div>
        ${
          objects.length === 0
            ? `<p class="insp-empty-hint">This hoop has no stitch objects yet.</p>`
            : `<div class="object-list" id="seq-object-list">
                ${objects
                  .map((obj, idx) => {
                    const thread = store.getThreadById(obj.thread_id);
                    const selected = obj.id === store.selectedObjectId;
                    return `
                      <div
                        class="object-row ${selected ? 'is-selected' : ''}"
                        draggable="true"
                        data-obj-id="${escapeHtml(obj.id)}"
                        data-obj-index="${idx}"
                      >
                        <span class="spool-dot spool-dot--sm" style="background:${escapeHtml(thread.hex)}"></span>
                        <div class="object-row-main">
                          <div class="object-row-name">${escapeHtml(obj.name)}</div>
                          <div class="object-row-kind">${escapeHtml(obj.geometry.kind.replace('_', ' '))} · #${escapeHtml(thread.code)}</div>
                        </div>
                        <div class="object-row-actions">
                          <button type="button" class="row-icon-btn" data-act="up" data-idx="${idx}" title="Move earlier" aria-label="Move up" ${idx === 0 ? 'disabled' : ''}>${ICONS.up}</button>
                          <button type="button" class="row-icon-btn" data-act="down" data-idx="${idx}" title="Move later" aria-label="Move down" ${idx === objects.length - 1 ? 'disabled' : ''}>${ICONS.down}</button>
                          <button type="button" class="row-icon-btn ${obj.visible ? '' : 'is-off'}" data-act="vis" data-id="${escapeHtml(obj.id)}" title="Toggle visibility" aria-label="Toggle visibility">${obj.visible ? ICONS.eye : ICONS.eyeOff}</button>
                          <button type="button" class="row-icon-btn" data-act="lock" data-id="${escapeHtml(obj.id)}" title="Toggle lock" aria-label="Toggle lock">${obj.locked ? ICONS.lock : ICONS.unlock}</button>
                        </div>
                      </div>
                    `;
                  })
                  .join('')}
              </div>`
        }
      </section>
    `;

    bodyEl.querySelector('#seq-optimize-btn')?.addEventListener('click', () => store.optimizeSequence());

    bodyEl.querySelectorAll<HTMLButtonElement>('[data-stop-jump]').forEach((btn) => {
      btn.addEventListener('click', () => {
        simulator.jumpToStopIndex(Number(btn.dataset.stopJump));
      });
    });

    const listEl = bodyEl.querySelector<HTMLElement>('#seq-object-list');
    if (listEl) {
      listEl.addEventListener('click', (e) => {
        const actBtn = (e.target as HTMLElement).closest<HTMLButtonElement>('[data-act]');
        if (actBtn) {
          e.stopPropagation();
          const act = actBtn.dataset.act;
          if (act === 'up') {
            const i = Number(actBtn.dataset.idx);
            store.reorderObject(i, i - 1);
          } else if (act === 'down') {
            const i = Number(actBtn.dataset.idx);
            store.reorderObject(i, i + 1);
          } else if (act === 'vis') {
            const id = actBtn.dataset.id!;
            store.mutateDoc((draft) => {
              const o = draft.objects.find((item) => item.id === id);
              if (o) o.visible = !o.visible;
            });
          } else if (act === 'lock') {
            const id = actBtn.dataset.id!;
            store.mutateDoc((draft) => {
              const o = draft.objects.find((item) => item.id === id);
              if (o) o.locked = !o.locked;
            });
          }
          return;
        }
        const row = (e.target as HTMLElement).closest<HTMLElement>('[data-obj-id]');
        if (row) {
          store.setSelectedObject(row.dataset.objId!);
        }
      });

      listEl.querySelectorAll<HTMLElement>('.object-row').forEach((row) => {
        row.addEventListener('dragstart', () => {
          dragSourceIndex = Number(row.dataset.objIndex);
          row.classList.add('is-dragging');
        });
        row.addEventListener('dragend', () => {
          dragSourceIndex = null;
          row.classList.remove('is-dragging');
        });
        row.addEventListener('dragover', (ev) => {
          ev.preventDefault();
        });
        row.addEventListener('drop', (ev) => {
          ev.preventDefault();
          const targetIdx = Number(row.dataset.objIndex);
          if (dragSourceIndex !== null && dragSourceIndex !== targetIdx) {
            store.reorderObject(dragSourceIndex, targetIdx);
          }
        });
      });
    }
  }

  function renderChecksTab(): void {
    const m = store.plan.metrics;
    const warnings = store.plan.warnings;
    const hotspots = store.plan.hotspots;
    const freeOk = store.isFreeExportEligible();
    const densityClass =
      m.max_density_per_mm2 >= 7
        ? 'stat-tile-value--danger'
        : m.max_density_per_mm2 >= 5
          ? 'stat-tile-value--warn'
          : 'stat-tile-value--ok';

    bodyEl.innerHTML = `
      <section class="insp-card">
        <div class="insp-card-header">
          <h2 class="insp-card-title">Machine Readiness</h2>
          <button type="button" class="btn btn-xs" id="checks-heatmap-btn">Density View</button>
        </div>
        <div class="stat-grid">
          <div class="stat-tile">
            <div class="stat-tile-label">Peak Density</div>
            <div class="stat-tile-value ${densityClass}">${m.max_density_per_mm2.toFixed(1)} / mm²</div>
          </div>
          <div class="stat-tile">
            <div class="stat-tile-label">Hoop Fit</div>
            <div class="stat-tile-value ${m.exceeds_hoop ? 'stat-tile-value--danger' : 'stat-tile-value--ok'}">
              ${m.exceeds_hoop ? 'Exceeds Hoop' : 'Fits Hoop'}
            </div>
          </div>
          <div class="stat-tile">
            <div class="stat-tile-label">Export Tier</div>
            <div class="stat-tile-value ${freeOk ? 'stat-tile-value--ok' : 'stat-tile-value--warn'}">
              ${store.licenceStatus.licensed ? 'Licensed' : freeOk ? 'Free Tier' : 'Studio Key'}
            </div>
          </div>
          <div class="stat-tile">
            <div class="stat-tile-label">Jumps / Trims</div>
            <div class="stat-tile-value">${m.jump_count} / ${m.trim_count}</div>
          </div>
          <div class="stat-tile">
            <div class="stat-tile-label">Thread Used</div>
            <div class="stat-tile-value">${m.total_thread_m.toFixed(1)} m</div>
          </div>
          <div class="stat-tile">
            <div class="stat-tile-label">Run Time (800)</div>
            <div class="stat-tile-value">${formatTimeMinutes(m.estimated_minutes_800spm)}</div>
          </div>
        </div>
      </section>

      <section class="insp-card">
        <div class="insp-card-header">
          <h2 class="insp-card-title">Diagnostics (${warnings.length})</h2>
        </div>
        ${
          warnings.length === 0
            ? `<p class="insp-empty-hint" style="color:var(--sage-soft);">All stitch length, hoop clearance, and density checks passed for ${escapeHtml(store.doc.hoop.name)}.</p>`
            : warnings
                .map(
                  (w, idx) => `
              <div class="warning-card warning-card--${w.severity}">
                <div class="warning-head">
                  <span class="severity-pill severity-pill--${w.severity}">${escapeHtml(w.severity)}</span>
                  ${
                    w.location
                      ? `<button type="button" class="btn btn-xs" data-warn-loc="${idx}">Inspect (${w.location.x.toFixed(0)}, ${w.location.y.toFixed(0)} mm)</button>`
                      : ''
                  }
                </div>
                <p class="warning-msg">${escapeHtml(w.message)}</p>
              </div>
            `,
                )
                .join('')
        }
      </section>

      ${
        hotspots.length > 0
          ? `
        <section class="insp-card">
          <div class="insp-card-header">
            <h2 class="insp-card-title">Density Hotspots (${hotspots.length})</h2>
          </div>
          ${hotspots
            .slice(0, 8)
            .map(
              (h, idx) => `
            <div class="warning-card warning-card--${h.severity}">
              <div class="warning-head">
                <span class="severity-pill severity-pill--${h.severity}">${h.penetrations_per_mm2.toFixed(1)} / mm²</span>
                <button type="button" class="btn btn-xs" data-hot-loc="${idx}">Zoom to Point</button>
              </div>
              <p class="warning-msg">Needle cluster at (${h.x.toFixed(1)} mm, ${h.y.toFixed(1)} mm). Open spacing slightly or remove overlapping underlay.</p>
            </div>
          `,
            )
            .join('')}
        </section>
      `
          : ''
      }
    `;

    bodyEl.querySelector('#checks-heatmap-btn')?.addEventListener('click', () => {
      store.setViewMode('density');
    });
    bodyEl.querySelectorAll<HTMLButtonElement>('[data-warn-loc]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const w = warnings[Number(btn.dataset.warnLoc)];
        if (w) {
          if (w.object_id) store.setSelectedObject(w.object_id);
          focusLocationOnCanvas(w.location);
        }
      });
    });
    bodyEl.querySelectorAll<HTMLButtonElement>('[data-hot-loc]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const h = hotspots[Number(btn.dataset.hotLoc)];
        if (h) focusLocationOnCanvas({ x: h.x, y: h.y });
      });
    });
  }

  function renderMultiHoopTab(): void {
    const tiles = store.overlay.hoopTiles;
    const cfg = store.multiHoopConfig;

    bodyEl.innerHTML = `
      <section class="insp-card">
        <div class="insp-card-header">
          <h2 class="insp-card-title">Multi-Hoop Splitting</h2>
        </div>
        <p class="insp-empty-hint">
          Split oversized jacket backs or banners into smaller re-hooped sections with stitched "+" alignment registration crosses.
        </p>
        <div class="form-row">
          <label class="form-label" for="mh-hoop-select">Target Split Hoop</label>
          <select id="mh-hoop-select" class="field-select">
            ${store.hoops
              .map(
                (h) =>
                  `<option value="${escapeHtml(h.id)}" ${h.id === cfg.hoopId ? 'selected' : ''}>${escapeHtml(h.name)}</option>`,
              )
              .join('')}
          </select>
        </div>
        <div class="form-row">
          <div class="form-label-row">
            <label class="form-label" for="mh-overlap">Registration Overlap</label>
            <span class="form-value" id="mh-overlap-val">${cfg.overlapMm} mm</span>
          </div>
          <input id="mh-overlap" class="range-input" type="range" min="10" max="25" step="1" value="${cfg.overlapMm}" />
        </div>
        <div class="btn-group" style="width:100%;">
          <button type="button" class="btn btn-primary btn-sm" id="mh-split-btn" style="flex:1;">
            Split Design Across Hoops
          </button>
          ${
            tiles && tiles.length > 0
              ? `<button type="button" class="btn btn-sm" id="mh-clear-btn">Clear</button>`
              : ''
          }
        </div>
      </section>

      ${
        tiles && tiles.length > 0
          ? `
        <section class="insp-card">
          <div class="insp-card-header">
            <h2 class="insp-card-title">Hoop Sections (${tiles.length})</h2>
          </div>
          ${tiles
            .map(
              (tile, idx) => `
            <div class="tile-card">
              <div class="tile-card-head">
                <span class="tile-label">Tile ${escapeHtml(tile.label)}</span>
                <span class="tile-meta">${formatNumber(tile.plan.metrics.total_stitches)} st · ${tile.registration_marks.length} marks</span>
              </div>
              <div class="tile-meta">
                Offset (${tile.offset_x.toFixed(1)}, ${tile.offset_y.toFixed(1)} mm) · ${tile.plan.metrics.width_mm.toFixed(1)} × ${tile.plan.metrics.height_mm.toFixed(1)} mm
              </div>
              <div class="tile-export-row">
                <button type="button" class="btn btn-xs" data-tile-exp="${idx}" data-ext="pes">Export .PES</button>
                <button type="button" class="btn btn-xs" data-tile-exp="${idx}" data-ext="dst">Export .DST</button>
                <button type="button" class="btn btn-xs" data-tile-exp="${idx}" data-ext="jef">Export .JEF</button>
              </div>
            </div>
          `,
            )
            .join('')}
        </section>
      `
          : ''
      }
    `;

    bodyEl.querySelector('#mh-hoop-select')?.addEventListener('change', (e) => {
      store.multiHoopConfig.hoopId = (e.target as HTMLSelectElement).value;
    });
    const overlapInput = bodyEl.querySelector<HTMLInputElement>('#mh-overlap');
    const overlapVal = bodyEl.querySelector<HTMLElement>('#mh-overlap-val');
    overlapInput?.addEventListener('input', () => {
      store.multiHoopConfig.overlapMm = Number(overlapInput.value);
      if (overlapVal) overlapVal.textContent = `${store.multiHoopConfig.overlapMm} mm`;
    });
    bodyEl.querySelector('#mh-split-btn')?.addEventListener('click', () => store.computeMultiHoop());
    bodyEl.querySelector('#mh-clear-btn')?.addEventListener('click', () => store.clearMultiHoop());
    bodyEl.querySelectorAll<HTMLButtonElement>('[data-tile-exp]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const res = store.exportTileFormat(Number(btn.dataset.tileExp), btn.dataset.ext!);
        if (!res.ok && res.error && res.error.toLowerCase().includes('licence')) {
          store.openModal('licence');
        }
      });
    });
  }

  function update(): void {
    paneEl.classList.toggle('is-open', store.mobileInspectorOpen);

    paneEl.querySelectorAll<HTMLButtonElement>('[data-tab]').forEach((btn) => {
      const active = btn.dataset.tab === store.rightTab;
      btn.classList.toggle('is-active', active);
      btn.setAttribute('aria-selected', active ? 'true' : 'false');
    });

    const warnCount = store.plan.warnings.length;
    checksBadge.textContent = String(warnCount);
    checksBadge.classList.toggle('tab-badge--ok', warnCount === 0);

    const sel = store.getSelectedObject();
    const geomDetail = !sel
      ? 'none'
      : sel.geometry.kind === 'fill'
        ? `fill:${sel.geometry.pattern}`
        : sel.geometry.kind === 'run'
          ? `run:${sel.geometry.style}`
          : sel.geometry.kind === 'text'
            ? `text:${sel.geometry.envelope.type}:${sel.geometry.font_id}`
            : sel.geometry.kind;

    const structKey = [
      store.rightTab,
      store.selectedObjectId ?? '',
      geomDetail,
      sel ? `${sel.visible}:${sel.locked}:${sel.thread_id}` : '',
      store.doc.fabric,
      store.doc.hoop.id,
      store.doc.palette.length,
      store.rightTab === 'sequence'
        ? store.doc.objects.map((o) => `${o.id}:${o.visible}:${o.locked}:${o.thread_id}:${o.name}`).join(',') +
          `|stops:${store.plan.color_stops.length}`
        : store.doc.objects.length,
      store.rightTab === 'checks'
        ? `${store.plan.warnings.length}:${store.plan.hotspots.length}:${store.plan.metrics.total_stitches}:${store.licenceStatus.licensed}`
        : '',
      store.rightTab === 'multihoop'
        ? `${store.overlay.hoopTiles?.length ?? 0}:${store.multiHoopConfig.hoopId}`
        : '',
    ].join('|');

    if (structKey !== lastStructKey) {
      lastStructKey = structKey;
      if (store.rightTab === 'stitch') renderStitchTab();
      else if (store.rightTab === 'sequence') renderSequenceTab();
      else if (store.rightTab === 'checks') renderChecksTab();
      else renderMultiHoopTab();
    } else if (store.rightTab === 'stitch') {
      updateStitchTabInPlace();
    }
  }

  update();
  return { update };
}
