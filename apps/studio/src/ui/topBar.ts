import type { StudioStore } from '../state/store';
import { escapeHtml, formatNumber, formatTimeMinutes } from '../state/utils';
import { ICONS } from './icons';

export interface TopBarController {
  update(): void;
}

export function mountTopBar(
  headerEl: HTMLElement,
  recoveryEl: HTMLElement,
  store: StudioStore,
): TopBarController {
  headerEl.innerHTML = `
    <div class="header-left">
      <div class="brand-lockup">
        <a class="brand-mark" href="/" title="Tambour Home">
          <span class="brand-name">Tambour</span>
          <span class="brand-seam" aria-hidden="true"></span>
        </a>
        <nav class="nav-links" aria-label="Site navigation">
          <a class="nav-link" href="/">Home</a>
          <a class="nav-link" href="/gallery">Gallery</a>
        </nav>
      </div>
      <input
        id="project-title-input"
        class="project-title-input"
        type="text"
        maxlength="80"
        aria-label="Project title"
        placeholder="Untitled Embroidery"
      />
      <div class="metrics-pill" aria-label="Production stitch metrics">
        <span class="metric-item"><strong id="metric-stitches">0</strong> st</span>
        <span class="metric-sep" aria-hidden="true">·</span>
        <span class="metric-item" id="metric-dims">0 × 0 mm</span>
        <span class="metric-sep metric-hide-md" aria-hidden="true">·</span>
        <span class="metric-item metric-hide-md" id="metric-stops">0 stops</span>
        <span class="metric-sep metric-hide-md" aria-hidden="true">·</span>
        <span class="metric-item metric-hide-md" id="metric-time">0m 00s</span>
        <button type="button" id="metric-tier-badge" class="tier-badge tier-badge--free" style="cursor:pointer;border:1px solid transparent">Free</button>
      </div>
    </div>
    <div class="header-right">
      <button type="button" class="btn btn-sm" id="btn-new-blank" title="Start a blank 100×100 mm hoop">
        <span>New</span>
      </button>
      <button type="button" class="btn btn-sm" id="btn-showcase" title="Browse all 18 showcase designs and starter templates">
        ${ICONS.showcase}
        <span>Showcase (${store.showcaseList.length || 18})</span>
      </button>
      <button type="button" class="btn btn-sm" id="btn-import" title="Import .DST, .PES, .JEF, .EXP, .VP3, .SVG, or .TMB">
        ${ICONS.upload}
        <span class="btn-label-sm-hide">Import</span>
      </button>
      <input
        id="file-import-input"
        type="file"
        accept=".dst,.pes,.jef,.exp,.vp3,.svg,.tmb"
        hidden
      />
      <button type="button" class="btn btn-sm" id="btn-autodigitize" title="Auto-digitize PNG, JPEG, or SVG artwork into embroidery">
        ${ICONS.digitize}
        <span class="btn-label-sm-hide">Auto-Digitize</span>
      </button>
      <button type="button" class="btn btn-sm" id="btn-batch" title="Make a stitch file for every name on a list, or convert many files at once">
        ${ICONS.text}
        <span class="btn-label-sm-hide">Names</span>
      </button>
      <div class="btn-group" role="group" aria-label="History">
        <button type="button" class="btn btn-icon btn-sm" id="btn-undo" title="Undo (Ctrl/Cmd+Z)" aria-label="Undo">
          ${ICONS.undo}
        </button>
        <button type="button" class="btn btn-icon btn-sm" id="btn-redo" title="Redo (Ctrl/Cmd+Shift+Z)" aria-label="Redo">
          ${ICONS.redo}
        </button>
      </div>
      <button type="button" class="btn btn-sm" id="btn-licence" title="Unlock Tambour Studio (£149) or manage licence key">
        ${ICONS.key}
        <span class="btn-label-sm-hide" id="btn-licence-label">Unlock Studio</span>
      </button>
      <button type="button" class="btn btn-primary btn-sm" id="btn-export" title="Export machine stitch files and production sheets">
        ${ICONS.export}
        <span>Export</span>
      </button>
      <button type="button" class="btn btn-sm mobile-inspector-toggle" id="btn-mobile-inspector" title="Toggle inspector panel" aria-label="Inspector">
        ${ICONS.sliders}
      </button>
    </div>
  `;

  const titleInput = headerEl.querySelector<HTMLInputElement>('#project-title-input')!;
  const stitchesEl = headerEl.querySelector<HTMLElement>('#metric-stitches')!;
  const dimsEl = headerEl.querySelector<HTMLElement>('#metric-dims')!;
  const stopsEl = headerEl.querySelector<HTMLElement>('#metric-stops')!;
  const timeEl = headerEl.querySelector<HTMLElement>('#metric-time')!;
  const tierBadgeEl = headerEl.querySelector<HTMLButtonElement>('#metric-tier-badge')!;
  const licenceLabelEl = headerEl.querySelector<HTMLElement>('#btn-licence-label')!;
  const btnUndo = headerEl.querySelector<HTMLButtonElement>('#btn-undo')!;
  const btnRedo = headerEl.querySelector<HTMLButtonElement>('#btn-redo')!;
  const fileInput = headerEl.querySelector<HTMLInputElement>('#file-import-input')!;

  titleInput.addEventListener('change', () => {
    const nextTitle = titleInput.value.trim() || 'Untitled Embroidery';
    if (nextTitle !== store.doc.title) {
      store.mutateDoc((draft) => {
        draft.title = nextTitle;
      });
    }
  });

  headerEl.querySelector('#btn-new-blank')!.addEventListener('click', () => store.newBlankDocument());
  headerEl.querySelector('#btn-showcase')!.addEventListener('click', () => store.openModal('showcase'));
  headerEl.querySelector('#btn-import')!.addEventListener('click', () => fileInput.click());
  fileInput.addEventListener('change', () => {
    const file = fileInput.files?.[0];
    if (file) {
      void store.importFile(file);
      fileInput.value = '';
    }
  });
  headerEl.querySelector('#btn-autodigitize')!.addEventListener('click', () => store.openModal('autodigitize'));
  headerEl.querySelector('#btn-batch')!.addEventListener('click', () => store.openModal('batch'));
  btnUndo.addEventListener('click', () => store.undo());
  btnRedo.addEventListener('click', () => store.redo());
  tierBadgeEl.addEventListener('click', () => {
    store.openModal(store.licenceStatus.licensed ? 'licence' : 'export');
  });
  headerEl.querySelector('#btn-licence')!.addEventListener('click', () => store.openModal('licence'));
  headerEl.querySelector('#btn-export')!.addEventListener('click', () => store.openModal('export'));
  headerEl.querySelector('#btn-mobile-inspector')!.addEventListener('click', () => store.toggleMobileInspector());

  let lastRecoveryKey = '';

  function update(): void {
    if (document.activeElement !== titleInput) {
      titleInput.value = store.doc.title;
    }

    const m = store.plan.metrics;
    stitchesEl.textContent = formatNumber(m.total_stitches);
    dimsEl.textContent = `${m.width_mm.toFixed(1)} × ${m.height_mm.toFixed(1)} mm`;
    const stopCount = store.plan.color_stops.length;
    stopsEl.textContent = `${stopCount} ${stopCount === 1 ? 'stop' : 'stops'}`;
    timeEl.textContent = formatTimeMinutes(m.estimated_minutes_800spm);

    if (store.licenceStatus.licensed) {
      tierBadgeEl.textContent = store.licenceStatus.tier === 'shop' ? 'Shop' : 'Studio';
      tierBadgeEl.className = 'tier-badge tier-badge--pro';
      tierBadgeEl.title = `Licensed to ${store.licenceStatus.licensed_to}`;
      licenceLabelEl.textContent = store.licenceStatus.tier === 'shop' ? 'Shop Key' : 'Studio Key';
    } else if (store.isFreeExportEligible()) {
      tierBadgeEl.textContent = 'Free';
      tierBadgeEl.className = 'tier-badge tier-badge--free';
      tierBadgeEl.title = 'Within free browser export limit (5,000 stitches, 100×100 mm). Click to export.';
      licenceLabelEl.textContent = 'Unlock Studio';
    } else {
      tierBadgeEl.textContent = 'Pro Export';
      tierBadgeEl.className = 'tier-badge tier-badge--over';
      tierBadgeEl.title = 'Exceeds free export limit (5,000 stitches or 100×100 mm). Click to unlock Studio (£149 once).';
      licenceLabelEl.textContent = 'Unlock Studio';
    }

    btnUndo.disabled = store.undoStack.length === 0;
    btnRedo.disabled = store.redoStack.length === 0;

    // Crash recovery banner
    const rec = store.autosaveRecovery;
    const recKey = rec ? `${rec.savedAt}:${rec.title}` : '';
    if (recKey !== lastRecoveryKey) {
      lastRecoveryKey = recKey;
      if (!rec) {
        recoveryEl.hidden = true;
        recoveryEl.innerHTML = '';
      } else {
        const savedLabel = (() => {
          const d = new Date(rec.savedAt);
          return Number.isNaN(d.getTime()) ? rec.savedAt : d.toLocaleString();
        })();
        recoveryEl.hidden = false;
        recoveryEl.innerHTML = `
          <div class="recovery-banner-text">
            <strong>Unsaved session found:</strong>
            <span>${escapeHtml(rec.title)}</span>
            <span style="color: var(--ink-muted)">(${escapeHtml(savedLabel)})</span>
          </div>
          <div class="recovery-banner-actions">
            <button type="button" class="btn btn-primary btn-xs" id="btn-restore-autosave">Restore Session</button>
            <button type="button" class="btn btn-xs" id="btn-dismiss-autosave">Dismiss</button>
          </div>
        `;
        recoveryEl.querySelector('#btn-restore-autosave')?.addEventListener('click', () => store.restoreAutosave());
        recoveryEl.querySelector('#btn-dismiss-autosave')?.addEventListener('click', () => store.dismissAutosave());
      }
    }
  }

  update();
  return { update };
}
