import type { AutoDigitizeOptions, FabricType, ThreadBrand, ThreadColor } from '../types';
import type { ModalId, StudioStore } from '../state/store';
import {
  CATALOG_BRANDS,
  escapeHtml,
  formatNumber,
  formatTimeMinutes,
  parseHexColor,
  THREAD_BRAND_LABELS,
  uid,
} from '../state/utils';
import { createBatchModal } from './batchModal';
import { ICONS } from './icons';

export interface ModalsController {
  update(): void;
}

export function mountModals(hostEl: HTMLElement, store: StudioStore): ModalsController {
  let activeRendered: ModalId | null = null;
  let showcaseFilter = 'all';

  // Auto-digitize modal state
  let adSource:
    | { kind: 'raster'; bytes: Uint8Array; name: string; previewUrl: string }
    | { kind: 'svg'; text: string; name: string; previewUrl: string }
    | null = null;
  const adOpts: AutoDigitizeOptions = {
    max_colors: 6,
    target_width_mm: 85,
    brand: 'madeira_rayon40',
    remove_background: true,
    min_region_area_mm2: 3.5,
    smoothing: 0.75,
    fabric: 'raw_linen',
    satin_max_width_mm: 5.5,
    include_outline: false,
  };

  // Thread picker modal state
  let pickerBrand: ThreadBrand | 'project' = 'madeira_rayon40';
  let pickerSearch = '';

  function revokePreviewUrl(): void {
    if (adSource?.previewUrl) {
      URL.revokeObjectURL(adSource.previewUrl);
    }
  }

  function close(): void {
    store.closeModal();
  }

  function wrapDialog(title: string, bodyHtml: string, footerHtml: string, narrow = false): void {
    hostEl.hidden = false;
    hostEl.innerHTML = `
      <div class="modal-backdrop" id="modal-backdrop">
        <div class="modal-dialog ${narrow ? 'modal-dialog--narrow' : ''}" role="dialog" aria-modal="true" aria-labelledby="modal-title-heading">
          <div class="modal-header">
            <h2 class="modal-title" id="modal-title-heading">${escapeHtml(title)}</h2>
            <button type="button" class="btn btn-icon btn-ghost" id="modal-close-btn" aria-label="Close dialog">
              ${ICONS.close}
            </button>
          </div>
          <div class="modal-body" id="modal-body-slot">${bodyHtml}</div>
          ${footerHtml ? `<div class="modal-footer" id="modal-footer-slot">${footerHtml}</div>` : ''}
        </div>
      </div>
    `;

    hostEl.querySelector('#modal-close-btn')?.addEventListener('click', close);
    hostEl.querySelector('#modal-backdrop')?.addEventListener('click', (e) => {
      if (e.target === e.currentTarget) close();
    });
  }

  const batchModal = createBatchModal(hostEl, store, wrapDialog);

  function renderShowcaseModal(): void {
    const entries = store.showcaseList;
    const categories = Array.from(new Set(entries.map((e) => e.category))).sort();

    const filtered = entries.filter((e) => {
      if (showcaseFilter === 'all') return true;
      if (showcaseFilter === 'free') return e.free_tier;
      if (showcaseFilter === 'M1' || showcaseFilter === 'M2') return e.milestone === showcaseFilter;
      return e.category === showcaseFilter;
    });

    const bodyHtml = `
      <div class="quickstart-strip">
        <button type="button" class="btn btn-sm" id="qs-blank-hoop">Blank 100×100 Hoop</button>
        <div class="monogram-inline">
          <input id="qs-mono-input" class="field-input field-input--mono" style="width:92px;" type="text" maxlength="5" value="A·G·B" aria-label="Monogram letters" />
          <button type="button" class="btn btn-sm" id="qs-mono-btn">Quick 3-Letter Monogram</button>
        </div>
        <button type="button" class="btn btn-primary btn-sm" id="qs-autodigitize">Auto-Digitize Artwork</button>
      </div>

      <div class="filter-pills" id="showcase-filters">
        <button type="button" class="btn btn-xs ${showcaseFilter === 'all' ? 'btn-primary' : ''}" data-filter="all">All (${entries.length})</button>
        <button type="button" class="btn btn-xs ${showcaseFilter === 'free' ? 'btn-primary' : ''}" data-filter="free">Free Starter</button>
        <button type="button" class="btn btn-xs ${showcaseFilter === 'M1' ? 'btn-primary' : ''}" data-filter="M1">Core Collection</button>
        <button type="button" class="btn btn-xs ${showcaseFilter === 'M2' ? 'btn-primary' : ''}" data-filter="M2">Extended Collection</button>
        ${categories
          .map(
            (cat) => `
          <button type="button" class="btn btn-xs ${showcaseFilter === cat ? 'btn-primary' : ''}" data-filter="${escapeHtml(cat)}">${escapeHtml(cat)}</button>
        `,
          )
          .join('')}
      </div>

      <div class="showcase-grid">
        ${filtered
          .map(
            (item) => `
          <article class="showcase-card">
            <div>
              <img class="showcase-card-thumb" src="/gallery/${escapeHtml(item.slug)}.png" alt="${escapeHtml(item.title)} embroidery preview" loading="lazy" onerror="this.hidden=true" />
              <div class="showcase-card-top">
                <h3 class="showcase-card-title">${escapeHtml(item.title)}</h3>
                <span class="tier-badge ${item.free_tier ? 'tier-badge--pro' : 'tier-badge--free'}">
                  ${item.free_tier ? 'Free 4×4' : 'Studio'}
                </span>
              </div>
              <div class="showcase-card-meta">${escapeHtml(item.category)}</div>
              <p class="showcase-card-summary" style="margin-top:6px;">${escapeHtml(item.summary)}</p>
            </div>
            <button type="button" class="btn btn-primary btn-sm" data-open-slug="${escapeHtml(item.slug)}">
              Open Project
            </button>
          </article>
        `,
          )
          .join('')}
      </div>
    `;

    wrapDialog(
      `Showcase & Starter Patterns (${entries.length})`,
      bodyHtml,
      `<span style="font-size:12px; color:var(--ink-muted)">Every showcase project is a live parametric .tmb file ready to edit, re-color, and stitch out.</span>
       <button type="button" class="btn btn-sm" id="modal-done-btn">Close</button>`,
    );

    hostEl.querySelector('#modal-done-btn')?.addEventListener('click', close);
    hostEl.querySelector('#qs-blank-hoop')?.addEventListener('click', () => store.newBlankDocument());
    hostEl.querySelector('#qs-mono-btn')?.addEventListener('click', () => {
      const val = hostEl.querySelector<HTMLInputElement>('#qs-mono-input')?.value ?? 'A·G·B';
      store.createQuickMonogram(val);
    });
    hostEl.querySelector('#qs-autodigitize')?.addEventListener('click', () => {
      store.openModal('autodigitize');
    });

    hostEl.querySelectorAll<HTMLButtonElement>('[data-filter]').forEach((btn) => {
      btn.addEventListener('click', () => {
        showcaseFilter = btn.dataset.filter ?? 'all';
        renderShowcaseModal();
      });
    });

    hostEl.querySelectorAll<HTMLButtonElement>('[data-open-slug]').forEach((btn) => {
      btn.addEventListener('click', () => {
        store.loadShowcase(btn.dataset.openSlug!);
      });
    });
  }

  function renderAutoDigitizeModal(): void {
    adOpts.fabric = store.doc.fabric;

    const previewHtml = adSource
      ? `
        <img class="dropzone-preview" src="${escapeHtml(adSource.previewUrl)}" alt="Artwork preview" />
        <div style="font-size:12.5px; font-weight:600;">${escapeHtml(adSource.name)}</div>
        <div style="font-size:11.5px; color:var(--ink-muted);">Drop another PNG, JPEG, or SVG to replace.</div>
      `
      : `
        <div style="font-size:13.5px; font-weight:600;">Drop PNG, JPEG, or SVG artwork here</div>
        <div style="font-size:12px; color:var(--ink-muted);">Converts flat logos, patches, and illustrations into real thread colors and Tatami / Satin objects.</div>
      `;

    const bodyHtml = `
      <div class="dropzone" id="ad-dropzone" tabindex="0" role="button" aria-label="Select or drop artwork file">
        ${previewHtml}
        <div class="btn-group">
          <button type="button" class="btn btn-sm" id="ad-browse-btn">Choose File</button>
          <button type="button" class="btn btn-sm" id="ad-sample-btn">Load Built-In Coastal Sunset Sample</button>
        </div>
        <input id="ad-file-input" type="file" accept=".png,.jpg,.jpeg,.svg" hidden />
      </div>

      <div class="form-grid">
        <div class="form-row">
          <div class="form-label-row">
            <label class="form-label" for="ad-max-colors">Max Thread Colors</label>
            <span class="form-value" id="ad-max-colors-val">${adOpts.max_colors}</span>
          </div>
          <input id="ad-max-colors" class="range-input" type="range" min="2" max="12" step="1" value="${adOpts.max_colors}" />
        </div>
        <div class="form-row">
          <div class="form-label-row">
            <label class="form-label" for="ad-width-mm">Target Width</label>
            <span class="form-value" id="ad-width-mm-val">${adOpts.target_width_mm} mm</span>
          </div>
          <input id="ad-width-mm" class="range-input" type="range" min="30" max="240" step="5" value="${adOpts.target_width_mm}" />
        </div>
        <div class="form-row">
          <label class="form-label" for="ad-brand">Thread Brand</label>
          <select id="ad-brand" class="field-select">
            ${CATALOG_BRANDS.map(
              (b) =>
                `<option value="${b}" ${adOpts.brand === b ? 'selected' : ''}>${escapeHtml(THREAD_BRAND_LABELS[b])}</option>`,
            ).join('')}
          </select>
        </div>
        <div class="form-row">
          <label class="form-label" for="ad-fabric">Target Fabric</label>
          <select id="ad-fabric" class="field-select">
            ${store.fabricPresets
              .map(
                (f) =>
                  `<option value="${escapeHtml(f.fabric)}" ${adOpts.fabric === f.fabric ? 'selected' : ''}>${escapeHtml(f.name)}</option>`,
              )
              .join('')}
          </select>
        </div>
        <div class="form-row">
          <div class="form-label-row">
            <label class="form-label" for="ad-smoothing">Contour Smoothing</label>
            <span class="form-value" id="ad-smoothing-val">${adOpts.smoothing.toFixed(2)}</span>
          </div>
          <input id="ad-smoothing" class="range-input" type="range" min="0.2" max="2.0" step="0.05" value="${adOpts.smoothing}" />
        </div>
        <div class="form-row">
          <div class="form-label-row">
            <label class="form-label" for="ad-satin-max">Satin Column Limit</label>
            <span class="form-value" id="ad-satin-max-val">${adOpts.satin_max_width_mm.toFixed(1)} mm</span>
          </div>
          <input id="ad-satin-max" class="range-input" type="range" min="3.0" max="10.0" step="0.5" value="${adOpts.satin_max_width_mm}" />
        </div>
        <label class="check-row">
          <input id="ad-remove-bg" type="checkbox" ${adOpts.remove_background ? 'checked' : ''} />
          <span>Remove outer background color</span>
        </label>
        <label class="check-row">
          <input id="ad-outline" type="checkbox" ${adOpts.include_outline ? 'checked' : ''} />
          <span>Add crisp satin outline pass</span>
        </label>
      </div>
    `;

    wrapDialog(
      'Auto-Digitize Artwork',
      bodyHtml,
      `<button type="button" class="btn btn-sm" id="ad-cancel-btn">Cancel</button>
       <button type="button" class="btn btn-primary btn-sm" id="ad-run-btn" ${adSource ? '' : 'disabled'}>Digitize Into Hoop</button>`,
      true,
    );

    const dropzone = hostEl.querySelector<HTMLElement>('#ad-dropzone')!;
    const fileInput = hostEl.querySelector<HTMLInputElement>('#ad-file-input')!;

    async function loadFile(file: File): Promise<void> {
      const ext = file.name.split('.').pop()?.toLowerCase() ?? '';
      revokePreviewUrl();
      if (ext === 'svg') {
        const text = await file.text();
        const blob = new Blob([text], { type: 'image/svg+xml' });
        adSource = { kind: 'svg', text, name: file.name, previewUrl: URL.createObjectURL(blob) };
      } else {
        const bytes = new Uint8Array(await file.arrayBuffer());
        const blob = new Blob([bytes], { type: file.type || 'image/png' });
        adSource = { kind: 'raster', bytes, name: file.name, previewUrl: URL.createObjectURL(blob) };
      }
      renderAutoDigitizeModal();
    }

    hostEl.querySelector('#ad-browse-btn')?.addEventListener('click', (e) => {
      e.stopPropagation();
      fileInput.click();
    });
    fileInput.addEventListener('change', () => {
      const f = fileInput.files?.[0];
      if (f) void loadFile(f);
    });
    dropzone.addEventListener('dragover', (e) => {
      e.preventDefault();
      dropzone.classList.add('is-dragover');
    });
    dropzone.addEventListener('dragleave', () => dropzone.classList.remove('is-dragover'));
    dropzone.addEventListener('drop', (e) => {
      e.preventDefault();
      dropzone.classList.remove('is-dragover');
      const f = e.dataTransfer?.files?.[0];
      if (f) void loadFile(f);
    });

    hostEl.querySelector('#ad-sample-btn')?.addEventListener('click', (e) => {
      e.stopPropagation();
      try {
        const bytes = store.engine.sampleSunsetPng();
        revokePreviewUrl();
        const copy = new Uint8Array(bytes.byteLength);
        copy.set(bytes);
        const blob = new Blob([copy], { type: 'image/png' });
        adSource = {
          kind: 'raster',
          bytes,
          name: 'coastal-sunset-sample.png',
          previewUrl: URL.createObjectURL(blob),
        };
        renderAutoDigitizeModal();
      } catch (err) {
        store.showToast(err instanceof Error ? err.message : 'Sample artwork unavailable.', 'error');
      }
    });

    hostEl.querySelector('#ad-max-colors')?.addEventListener('input', (e) => {
      adOpts.max_colors = Number((e.target as HTMLInputElement).value);
      const val = hostEl.querySelector('#ad-max-colors-val');
      if (val) val.textContent = String(adOpts.max_colors);
    });
    hostEl.querySelector('#ad-width-mm')?.addEventListener('input', (e) => {
      adOpts.target_width_mm = Number((e.target as HTMLInputElement).value);
      const val = hostEl.querySelector('#ad-width-mm-val');
      if (val) val.textContent = `${adOpts.target_width_mm} mm`;
    });
    hostEl.querySelector('#ad-brand')?.addEventListener('change', (e) => {
      adOpts.brand = (e.target as HTMLSelectElement).value as ThreadBrand;
    });
    hostEl.querySelector('#ad-fabric')?.addEventListener('change', (e) => {
      adOpts.fabric = (e.target as HTMLSelectElement).value as FabricType;
    });
    hostEl.querySelector('#ad-smoothing')?.addEventListener('input', (e) => {
      adOpts.smoothing = Number((e.target as HTMLInputElement).value);
      const val = hostEl.querySelector('#ad-smoothing-val');
      if (val) val.textContent = adOpts.smoothing.toFixed(2);
    });
    hostEl.querySelector('#ad-satin-max')?.addEventListener('input', (e) => {
      adOpts.satin_max_width_mm = Number((e.target as HTMLInputElement).value);
      const val = hostEl.querySelector('#ad-satin-max-val');
      if (val) val.textContent = `${adOpts.satin_max_width_mm.toFixed(1)} mm`;
    });
    hostEl.querySelector('#ad-remove-bg')?.addEventListener('change', (e) => {
      adOpts.remove_background = (e.target as HTMLInputElement).checked;
    });
    hostEl.querySelector('#ad-outline')?.addEventListener('change', (e) => {
      adOpts.include_outline = (e.target as HTMLInputElement).checked;
    });

    hostEl.querySelector('#ad-cancel-btn')?.addEventListener('click', close);
    hostEl.querySelector('#ad-run-btn')?.addEventListener('click', () => {
      if (!adSource) return;
      store.runAutoDigitize(
        adSource.kind === 'svg'
          ? { kind: 'svg', text: adSource.text, name: adSource.name }
          : { kind: 'raster', bytes: adSource.bytes, name: adSource.name },
        { ...adOpts },
      );
    });
  }

  function renderExportModal(inlineError = ''): void {
    const m = store.plan.metrics;
    const licensed = store.licenceStatus.licensed;
    const freeOk = store.isFreeExportEligible();

    const statusHtml = licensed
      ? `
        <div class="gate-notice gate-notice--pass">
          <div>
            <strong>${store.licenceStatus.tier === 'shop' ? 'Tambour Shop (5-Seat)' : 'Tambour Studio Perpetual'} active</strong>
            <span style="color:var(--ink-muted);"> — Licensed to ${escapeHtml(store.licenceStatus.licensed_to)}. All machine formats and PDF operator run sheets unlocked.</span>
          </div>
        </div>
      `
      : freeOk
        ? `
          <div class="gate-notice gate-notice--pass">
            <div>
              <strong>Free browser export ready.</strong>
              <span style="color:var(--ink-muted);"> This design has ${formatNumber(m.total_stitches)} stitches (${m.width_mm.toFixed(1)} × ${m.height_mm.toFixed(1)} mm), within the free 5,000-stitch / 100×100 mm hoop limit.</span>
            </div>
          </div>
        `
        : `
          <div class="gate-notice">
            <div>
              This design has <strong>${formatNumber(m.total_stitches)} stitches</strong> (${m.width_mm.toFixed(1)} × ${m.height_mm.toFixed(1)} mm). Free export covers up to 5,000 stitches inside 100×100 mm. Unlock unlimited stitches, all hoop sizes, multi-hoop splitting, and PDF run sheets once — no subscription, 14-day full refund.
            </div>
            <div style="display:flex; gap:8px; flex-wrap:wrap; margin-top:8px;">
              <a class="btn btn-primary btn-sm" href="/buy/studio" target="_blank" rel="noopener">Unlock Studio — £149 (~$190) · 14-day refund</a>
              <a class="btn btn-sm" href="/buy/shop" target="_blank" rel="noopener">Shop 5-Seat — £399</a>
            </div>
            <div class="inline-key-row" style="margin-top:8px;">
              <input id="export-inline-key" class="field-input field-input--mono" type="text" placeholder="Already have a key? Paste TMB1...." aria-label="Tambour licence key" />
              <button type="button" class="btn btn-sm" id="export-activate-key">Activate Key</button>
            </div>
          </div>
        `;

    const errorBanner = inlineError
      ? `<div class="gate-notice" style="border-color:var(--crimson); border-left-color:var(--crimson); color:var(--crimson-soft);">${escapeHtml(inlineError)}</div>`
      : '';

    const machineFormats = [
      { ext: 'pes', title: '.PES', desc: 'Brother / Babylock (#PES0001 + color table)' },
      { ext: 'dst', title: '.DST', desc: 'Tajima / Commercial multi-needle' },
      { ext: 'jef', title: '.JEF', desc: 'Janome / Elna native stitch file' },
      { ext: 'exp', title: '.EXP', desc: 'Melco / Bernina industrial' },
      { ext: 'vp3', title: '.VP3', desc: 'Husqvarna Viking / Pfaff' },
    ];

    const previewFormats = [
      { ext: 'tmb', title: '.TMB', desc: 'Parametric Tambour project (always free)' },
      { ext: 'svg', title: '.SVG', desc: 'Scalable stitch path vector' },
      { ext: 'png', title: '.PNG', desc: 'Photorealistic fabric & thread render' },
    ];

    const stopN = store.plan.color_stops.length;
    const bodyHtml = `
      <div style="font-family:var(--font-mono); font-size:12px; color:var(--ink-muted);">
        ${escapeHtml(store.doc.title)} · ${formatNumber(m.total_stitches)} stitches · ${m.width_mm.toFixed(1)} × ${m.height_mm.toFixed(1)} mm · ${stopN} ${stopN === 1 ? 'color stop' : 'color stops'} · ${formatTimeMinutes(m.estimated_minutes_800spm)} at 800 SPM
      </div>
      ${statusHtml}
      ${errorBanner}

      <div>
        <h3 class="export-section-title">Machine Stitch Formats</h3>
        <div class="export-grid">
          ${machineFormats
            .map(
              (f) => `
            <div class="export-card">
              <div>
                <div class="export-card-ext">${f.title}</div>
                <div class="export-card-desc">${f.desc}</div>
              </div>
              <button type="button" class="btn ${licensed || freeOk ? 'btn-primary' : ''} btn-sm" data-exp-ext="${f.ext}">${licensed || freeOk ? `Download ${f.title}` : `Unlock ${f.title} (Studio)`}</button>
            </div>
          `,
            )
            .join('')}
        </div>
      </div>

      <div>
        <h3 class="export-section-title">Project, Vector & Preview</h3>
        <div class="export-grid">
          ${previewFormats
            .map(
              (f) => `
            <div class="export-card">
              <div>
                <div class="export-card-ext">${f.title}</div>
                <div class="export-card-desc">${f.desc}</div>
              </div>
              <button type="button" class="btn btn-sm" data-exp-ext="${f.ext}">Download ${f.title}</button>
            </div>
          `,
            )
            .join('')}
        </div>
      </div>

      <div>
        <h3 class="export-section-title">Production Run Sheet</h3>
        <div class="export-grid">
          <div class="export-card" style="grid-column: 1 / -1;">
            <div style="display:flex; align-items:center; justify-content:space-between; gap:10px; flex-wrap:wrap;">
              <div>
                <div class="export-card-ext">.PDF Operator Run Sheet</div>
                <div class="export-card-desc">Printable hoop placement, color-stop order, Madeira/Brother thread codes, stitch counts, and stabilizer notes. ${licensed ? '' : '(Studio / Shop licence)'}</div>
              </div>
              <button type="button" class="btn ${licensed ? 'btn-primary' : ''} btn-sm" data-exp-ext="pdf">${licensed ? 'Download .PDF' : 'Download .PDF (Studio)'}</button>
            </div>
          </div>
        </div>
      </div>
    `;

    wrapDialog(
      'Export & Production Files',
      bodyHtml,
      `<button type="button" class="btn btn-sm" id="exp-batch-btn">Make one for every name on a list</button>
       <button type="button" class="btn btn-sm" id="exp-close-btn">Close</button>`,
    );

    hostEl.querySelector('#exp-close-btn')?.addEventListener('click', close);
    hostEl.querySelector('#exp-batch-btn')?.addEventListener('click', () => store.openModal('batch'));

    hostEl.querySelector('#export-activate-key')?.addEventListener('click', () => {
      const key = hostEl.querySelector<HTMLInputElement>('#export-inline-key')?.value ?? '';
      const status = store.activateLicence(key, true);
      if (status.licensed) {
        renderExportModal('');
      } else {
        renderExportModal(status.reason || 'Licence key could not be verified.');
      }
    });

    hostEl.querySelectorAll<HTMLButtonElement>('[data-exp-ext]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const res = store.exportFormat(btn.dataset.expExt!);
        if (!res.ok) {
          renderExportModal(res.error ?? 'Export blocked.');
        }
      });
    });
  }

  function renderLicenceModal(feedback = ''): void {
    const st = store.licenceStatus;
    const tierLabel =
      st.tier === 'shop'
        ? 'Tambour Shop (5-Seat Perpetual)'
        : st.tier === 'studio'
          ? 'Tambour Studio (Perpetual)'
          : 'Free Browser Studio';

    const bodyHtml = `
      <div class="insp-card">
        <div class="insp-card-header">
          <h3 class="insp-card-title">Current Licence</h3>
          <span class="tier-badge ${st.licensed ? 'tier-badge--pro' : 'tier-badge--free'}">${escapeHtml(st.tier)}</span>
        </div>
        <div class="stat-grid">
          <div class="stat-tile">
            <div class="stat-tile-label">Plan</div>
            <div class="stat-tile-value">${escapeHtml(tierLabel)}</div>
          </div>
          <div class="stat-tile">
            <div class="stat-tile-label">Seats</div>
            <div class="stat-tile-value">${st.seats}</div>
          </div>
          ${
            st.licensed
              ? `
            <div class="stat-tile">
              <div class="stat-tile-label">Licensed To</div>
              <div class="stat-tile-value">${escapeHtml(st.licensed_to || 'Verified Holder')}</div>
            </div>
            <div class="stat-tile">
              <div class="stat-tile-label">Issued</div>
              <div class="stat-tile-value">${escapeHtml(st.issued || '—')}</div>
            </div>
          `
              : ''
          }
        </div>
        ${
          !st.licensed
            ? `<p class="insp-empty-hint">Export designs up to 5,000 stitches in a 100×100 mm hoop free in your browser. Paste your licence key below to unlock unlimited stitches, all hoop sizes, auto-digitize export, multi-hoop splitting, and PDF run sheets.</p>`
            : ''
        }
      </div>

      ${
        feedback
          ? `<div class="gate-notice" style="border-color:var(--crimson); border-left-color:var(--crimson); color:var(--crimson-soft);">${escapeHtml(feedback)}</div>`
          : ''
      }

      <div class="form-row">
        <label class="form-label" for="lic-key-input">Paste Licence Key (starts with TMB1.)</label>
        <textarea
          id="lic-key-input"
          class="field-input field-input--mono"
          rows="3"
          placeholder="TMB1.eyJ2IjoxLCJwIjoidGFtYm91ciIsLi4ufQ..."
        >${escapeHtml(store.licenceKey)}</textarea>
      </div>

      <div style="display:flex; align-items:center; gap:8px; flex-wrap:wrap;">
        <button type="button" class="btn btn-primary btn-sm" id="lic-verify-btn">Verify & Activate</button>
        ${
          st.licensed
            ? `<button type="button" class="btn btn-danger btn-sm" id="lic-remove-btn">Remove Key</button>`
            : ''
        }
        <a class="btn btn-sm" href="/buy/studio" target="_blank" rel="noopener">Buy Studio (£149)</a>
        <a class="btn btn-sm" href="/buy/shop" target="_blank" rel="noopener">Buy Shop 5-Seat (£399)</a>
        <a class="btn btn-sm" href="/resend" target="_blank" rel="noopener">Resend Lost Key</a>
      </div>
    `;

    wrapDialog(
      'Tambour Licence',
      bodyHtml,
      `<span style="font-size:12px; color:var(--ink-muted);">Your key is checked on this computer, with no account to log in to.</span>
       <button type="button" class="btn btn-sm" id="lic-close-btn">Close</button>`,
      true,
    );

    hostEl.querySelector('#lic-close-btn')?.addEventListener('click', close);
    hostEl.querySelector('#lic-verify-btn')?.addEventListener('click', () => {
      const val = hostEl.querySelector<HTMLTextAreaElement>('#lic-key-input')?.value ?? '';
      const next = store.activateLicence(val, true);
      if (next.licensed) {
        renderLicenceModal('');
      } else {
        renderLicenceModal(next.reason || 'Licence key could not be verified.');
      }
    });
    hostEl.querySelector('#lic-remove-btn')?.addEventListener('click', () => {
      store.removeLicence();
      renderLicenceModal('');
    });
  }

  function renderThreadPickerModal(): void {
    const target = store.threadPickerTarget;
    const threads: ThreadColor[] =
      pickerBrand === 'project' ? store.doc.palette : store.getThreadCatalog(pickerBrand);

    const q = pickerSearch.trim().toLowerCase();
    const filtered = q
      ? threads.filter(
          (t) =>
            t.name.toLowerCase().includes(q) ||
            t.code.toLowerCase().includes(q) ||
            t.hex.toLowerCase().includes(q),
        )
      : threads;

    const bodyHtml = `
      <div class="filter-pills" id="tp-brand-tabs">
        <button type="button" class="btn btn-xs ${pickerBrand === 'project' ? 'btn-primary' : ''}" data-brand="project">Project Palette (${store.doc.palette.length})</button>
        ${CATALOG_BRANDS.map(
          (b) => `
          <button type="button" class="btn btn-xs ${pickerBrand === b ? 'btn-primary' : ''}" data-brand="${b}">${escapeHtml(THREAD_BRAND_LABELS[b])}</button>
        `,
        ).join('')}
      </div>

      <div style="display:flex; gap:8px; flex-wrap:wrap; align-items:center;">
        <input
          id="tp-search-input"
          class="field-input"
          style="flex:1 1 200px;"
          type="search"
          value="${escapeHtml(pickerSearch)}"
          placeholder="Search by thread code or color name (e.g. 1043, Navy, Gold)…"
          aria-label="Search threads"
        />
        <div class="monogram-inline">
          <input id="tp-custom-color" type="color" value="#A66E22" style="width:34px; height:28px; padding:0; border:1px solid var(--border-control); background:transparent; cursor:pointer;" aria-label="Custom thread color" />
          <input id="tp-custom-name" class="field-input" style="width:120px;" type="text" placeholder="Custom name" aria-label="Custom thread name" />
          <button type="button" class="btn btn-xs" id="tp-add-custom">Use Custom</button>
        </div>
      </div>

      <div class="thread-grid" id="tp-grid">
        ${
          filtered.length === 0
            ? `<p class="insp-empty-hint" style="grid-column:1/-1;">No matching thread spools in this catalog.</p>`
            : filtered
                .map(
                  (t, i) => `
              <button type="button" class="thread-swatch-card" data-thread-idx="${i}">
                <span class="spool-dot" style="background:${escapeHtml(t.hex)}"></span>
                <div style="min-width:0; flex:1;">
                  <div class="thread-swatch-name">${escapeHtml(t.name)}</div>
                  <div class="thread-swatch-code">#${escapeHtml(t.code)} · ${escapeHtml(t.hex)}</div>
                </div>
              </button>
            `,
                )
                .join('')
        }
      </div>
    `;

    wrapDialog(
      target === 'selected' ? 'Assign Thread Spool to Selected Object' : 'Choose Active Thread Spool',
      bodyHtml,
      `<span id="tp-count" style="font-size:12px; color:var(--ink-muted);">Showing ${filtered.length} of ${threads.length} spools.</span>
       <button type="button" class="btn btn-sm" id="tp-close-btn">Close</button>`,
    );

    hostEl.querySelector('#tp-close-btn')?.addEventListener('click', close);
    hostEl.querySelectorAll<HTMLButtonElement>('[data-brand]').forEach((btn) => {
      btn.addEventListener('click', () => {
        pickerBrand = btn.dataset.brand as ThreadBrand | 'project';
        renderThreadPickerModal();
      });
    });

    const searchInput = hostEl.querySelector<HTMLInputElement>('#tp-search-input');
    if (searchInput) {
      searchInput.addEventListener('input', () => {
        pickerSearch = searchInput.value;
        // Re-render only the grid to keep input focus intact
        const list = pickerBrand === 'project' ? store.doc.palette : store.getThreadCatalog(pickerBrand);
        const query = pickerSearch.trim().toLowerCase();
        const next = query
          ? list.filter(
              (t) =>
                t.name.toLowerCase().includes(query) ||
                t.code.toLowerCase().includes(query) ||
                t.hex.toLowerCase().includes(query),
            )
          : list;
        const countEl = hostEl.querySelector<HTMLElement>('#tp-count');
        if (countEl) {
          countEl.textContent = `Showing ${next.length} of ${list.length} spools.`;
        }
        const grid = hostEl.querySelector<HTMLElement>('#tp-grid');
        if (grid) {
          grid.innerHTML =
            next.length === 0
              ? `<p class="insp-empty-hint" style="grid-column:1/-1;">No matching thread spools in this catalog.</p>`
              : next
                  .map(
                    (t, i) => `
                  <button type="button" class="thread-swatch-card" data-thread-idx="${i}">
                    <span class="spool-dot" style="background:${escapeHtml(t.hex)}"></span>
                    <div style="min-width:0; flex:1;">
                      <div class="thread-swatch-name">${escapeHtml(t.name)}</div>
                      <div class="thread-swatch-code">#${escapeHtml(t.code)} · ${escapeHtml(t.hex)}</div>
                    </div>
                  </button>
                `,
                  )
                  .join('');
          bindGridClicks(grid, next);
        }
      });
    }

    function bindGridClicks(grid: HTMLElement, list: ThreadColor[]): void {
      grid.querySelectorAll<HTMLButtonElement>('[data-thread-idx]').forEach((btn) => {
        btn.addEventListener('click', () => {
          const picked = list[Number(btn.dataset.threadIdx)];
          if (picked) {
            store.assignThread(picked, target);
            close();
          }
        });
      });
    }

    const gridEl = hostEl.querySelector<HTMLElement>('#tp-grid');
    if (gridEl) bindGridClicks(gridEl, filtered);

    hostEl.querySelector('#tp-add-custom')?.addEventListener('click', () => {
      const hex = hostEl.querySelector<HTMLInputElement>('#tp-custom-color')?.value ?? '#A66E22';
      const rgb = parseHexColor(hex) ?? { r: 166, g: 110, b: 34 };
      const customName =
        hostEl.querySelector<HTMLInputElement>('#tp-custom-name')?.value.trim() || `Custom ${hex.toUpperCase()}`;
      const thread: ThreadColor = {
        id: uid('t_custom'),
        brand: 'custom',
        code: hex.replace('#', '').toUpperCase(),
        name: customName,
        hex: hex.toUpperCase(),
        r: rgb.r,
        g: rgb.g,
        b: rgb.b,
        weight: 40,
        sheen: 0.82,
      };
      store.assignThread(thread, target);
      close();
    });
  }

  function update(): void {
    const nextModal = store.activeModal;
    if (nextModal === activeRendered) return;
    activeRendered = nextModal;
    if (!nextModal) {
      hostEl.hidden = true;
      hostEl.innerHTML = '';
      return;
    }
    if (nextModal === 'showcase') renderShowcaseModal();
    else if (nextModal === 'autodigitize') renderAutoDigitizeModal();
    else if (nextModal === 'export') renderExportModal();
    else if (nextModal === 'licence') renderLicenceModal();
    else if (nextModal === 'batch') batchModal.open();
    else if (nextModal === 'thread-picker') renderThreadPickerModal();
  }

  return { update };
}
